//! `open` — pick the right [`VideoSource`] implementation for a file
//! by sniffing its magic bytes instead of trusting the extension.
//!
//! Renaming `clip.mp4` to `clip.gif` doesn't fool the dispatcher: it
//! reads the first dozen bytes of the file, classifies the container,
//! and instantiates a matching decoder. This keeps the calling code as
//! tight as `kou_video::open(path)?` without giving up the speed of
//! [`GifSource`](crate::GifSource)'s pre-decode path for actual GIFs.

use std::error::Error;
use std::fmt;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use crate::VideoSource;

/// What the magic bytes at the start of a media file say it is.
///
/// Only `Gif` is matched explicitly — every other container (`mp4`,
/// `webm`, `mkv`, `mov`, `avi`, raw streams, …) collapses into
/// [`Other`](Self::Other) because FFmpeg probes the container itself
/// at open time and there's no value duplicating that table here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKind {
    Gif,
    Other,
}

impl MediaKind {
    /// Best-guess MIME type for diagnostics.
    pub fn mime(self) -> &'static str {
        match self {
            Self::Gif => "image/gif",
            Self::Other => "video/*",
        }
    }
}

/// Read the first few bytes of `path` and classify the format.
///
/// Reads at most 12 bytes — enough for every signature we look at,
/// cheap even on cold-cache disks.
pub fn detect_kind(path: impl AsRef<Path>) -> io::Result<MediaKind> {
    let mut head = [0u8; 12];
    let mut file = File::open(path)?;
    let read = file.read(&mut head)?;
    Ok(kind_from_bytes(&head[..read]))
}

fn kind_from_bytes(bytes: &[u8]) -> MediaKind {
    // `GIF87a` / `GIF89a` are 6-byte ASCII signatures at offset 0 —
    // every animated GIF in the wild starts with one of them.
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return MediaKind::Gif;
    }
    MediaKind::Other
}

#[derive(Debug)]
pub enum OpenError {
    Io(io::Error),
    #[cfg(feature = "gif")]
    Gif(crate::gif_source::GifLoadError),
    #[cfg(feature = "ffmpeg")]
    Ffmpeg(crate::ffmpeg_source::FfmpegError),
    /// The file's format is recognised but no decoder is compiled in
    /// for it. Hit this with a non-GIF file when the `ffmpeg` feature
    /// is off.
    Unsupported {
        path: PathBuf,
        kind: MediaKind,
    },
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "I/O error: {error}"),
            #[cfg(feature = "gif")]
            Self::Gif(error) => write!(f, "{error}"),
            #[cfg(feature = "ffmpeg")]
            Self::Ffmpeg(error) => write!(f, "{error}"),
            Self::Unsupported { path, kind } => write!(
                f,
                "no decoder available for {} ({}) — enable the `ffmpeg` feature on kou-video",
                path.display(),
                kind.mime(),
            ),
        }
    }
}

impl Error for OpenError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            #[cfg(feature = "gif")]
            Self::Gif(error) => Some(error),
            #[cfg(feature = "ffmpeg")]
            Self::Ffmpeg(error) => Some(error),
            Self::Unsupported { .. } => None,
        }
    }
}

impl From<io::Error> for OpenError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

#[cfg(feature = "gif")]
impl From<crate::gif_source::GifLoadError> for OpenError {
    fn from(error: crate::gif_source::GifLoadError) -> Self {
        Self::Gif(error)
    }
}

#[cfg(feature = "ffmpeg")]
impl From<crate::ffmpeg_source::FfmpegError> for OpenError {
    fn from(error: crate::ffmpeg_source::FfmpegError) -> Self {
        Self::Ffmpeg(error)
    }
}

/// Open `path` with the best available decoder.
///
/// Dispatch table (`X` = feature enabled, `·` = disabled):
///
/// | gif | ffmpeg | GIF file              | other video           |
/// |-----|--------|-----------------------|-----------------------|
/// | X   | X      | [`GifSource`]         | [`FfmpegSource`]      |
/// | X   | ·      | [`GifSource`]         | [`OpenError::Unsupported`] |
/// | ·   | X      | [`FfmpegSource`]      | [`FfmpegSource`]      |
///
/// `GifSource` is preferred for GIFs because it pre-decodes the whole
/// file once and `next_frame` is then a cheap `Vec` lookup — at the
/// cost of holding every frame in memory. FFmpeg is the streaming
/// fallback (and the only path for non-GIF containers).
///
/// [`GifSource`]: crate::GifSource
/// [`FfmpegSource`]: crate::FfmpegSource
pub fn open(path: impl AsRef<Path>) -> Result<Box<dyn VideoSource>, OpenError> {
    let path = path.as_ref();
    let kind = detect_kind(path)?;
    match kind {
        MediaKind::Gif => open_gif(path),
        MediaKind::Other => open_other(path),
    }
}

// The `cfg` arms in each helper below are mutually exclusive after
// preprocessing — exactly one block survives per build, so the function
// body cleanly evaluates to a single expression and no `return` is
// needed. The `_path` shadow keeps an `unused variable` warning away in
// the rare "no decoder built in" arm.

fn open_gif(_path: &Path) -> Result<Box<dyn VideoSource>, OpenError> {
    #[cfg(feature = "gif")]
    {
        Ok(Box::new(crate::gif_source::GifSource::open(_path)?))
    }
    #[cfg(all(not(feature = "gif"), feature = "ffmpeg"))]
    {
        Ok(Box::new(crate::ffmpeg_source::FfmpegSource::open(_path)?))
    }
    // Module-level `cfg(any(gif, ffmpeg))` makes this arm unreachable
    // in practice; keep it so the function type-checks for every
    // hypothetical feature combination.
    #[cfg(all(not(feature = "gif"), not(feature = "ffmpeg")))]
    {
        Err(OpenError::Unsupported {
            path: _path.to_path_buf(),
            kind: MediaKind::Gif,
        })
    }
}

fn open_other(_path: &Path) -> Result<Box<dyn VideoSource>, OpenError> {
    #[cfg(feature = "ffmpeg")]
    {
        Ok(Box::new(crate::ffmpeg_source::FfmpegSource::open(_path)?))
    }
    #[cfg(not(feature = "ffmpeg"))]
    {
        Err(OpenError::Unsupported {
            path: _path.to_path_buf(),
            kind: MediaKind::Other,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gif87a_signature_is_gif() {
        assert_eq!(kind_from_bytes(b"GIF87a\x00\x00"), MediaKind::Gif);
    }

    #[test]
    fn gif89a_signature_is_gif() {
        assert_eq!(kind_from_bytes(b"GIF89a\x00\x00"), MediaKind::Gif);
    }

    #[test]
    fn mp4_ftyp_box_is_other() {
        // `....ftypisom` — standard ISO Base Media File Format start.
        assert_eq!(kind_from_bytes(b"\x00\x00\x00 ftypisom"), MediaKind::Other);
    }

    #[test]
    fn webm_ebml_header_is_other() {
        // Matroska/WebM EBML magic.
        assert_eq!(
            kind_from_bytes(b"\x1A\x45\xDF\xA3\x9F\x42\x86"),
            MediaKind::Other,
        );
    }

    #[test]
    fn empty_input_falls_back_to_other() {
        assert_eq!(kind_from_bytes(b""), MediaKind::Other);
    }

    #[test]
    fn truncated_gif_signature_is_other() {
        assert_eq!(kind_from_bytes(b"GIF89"), MediaKind::Other);
    }
}
