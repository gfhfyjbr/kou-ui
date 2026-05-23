//! `GifSource` — pre-decode an animated GIF into [`Frame`]s.
//!
//! Reads the entire GIF up front, composites every sub-image against
//! the logical canvas with proper GIF89a disposal semantics
//! (Background / Previous / Keep), and stores one fully-composed RGBA
//! frame per source frame. This makes [`next_frame`] essentially free
//! at playback time and lets the component loop without re-decoding.
//!
//! [`next_frame`]: crate::VideoSource::next_frame

use std::error::Error;
use std::fmt;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use gif::{ColorOutput, DecodeOptions, DisposalMethod};

use crate::frame::Frame;
use crate::source::VideoSource;

#[derive(Debug)]
pub enum GifLoadError {
    Io(std::io::Error),
    Decode(gif::DecodingError),
}

impl fmt::Display for GifLoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "I/O error while reading GIF: {e}"),
            Self::Decode(e) => write!(f, "GIF decode error: {e}"),
        }
    }
}

impl Error for GifLoadError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            Self::Decode(e) => Some(e),
        }
    }
}

impl From<std::io::Error> for GifLoadError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<gif::DecodingError> for GifLoadError {
    fn from(e: gif::DecodingError) -> Self {
        Self::Decode(e)
    }
}

pub struct GifSource {
    frames: Vec<Frame>,
    cursor: usize,
    canvas_w: u32,
    canvas_h: u32,
}

impl fmt::Debug for GifSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GifSource")
            .field("frames", &self.frames.len())
            .field("cursor", &self.cursor)
            .field("canvas_w", &self.canvas_w)
            .field("canvas_h", &self.canvas_h)
            .finish()
    }
}

impl GifSource {
    /// Load and fully decode the GIF at `path`.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, GifLoadError> {
        let file = File::open(path)?;
        Self::from_reader(BufReader::new(file))
    }

    /// Load a GIF from an in-memory byte slice — handy for
    /// `include_bytes!`-ed assets and unit tests.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, GifLoadError> {
        Self::from_reader(bytes)
    }

    /// Load a GIF from an arbitrary reader.
    pub fn from_reader<R: Read>(reader: R) -> Result<Self, GifLoadError> {
        let mut opts = DecodeOptions::new();
        opts.set_color_output(ColorOutput::RGBA);
        let mut decoder = opts.read_info(reader)?;

        let canvas_w = decoder.width() as u32;
        let canvas_h = decoder.height() as u32;
        let canvas_pixels = (canvas_w as usize) * (canvas_h as usize);
        let mut canvas = vec![0u8; canvas_pixels * 4];
        let mut previous: Option<Vec<u8>> = None;
        let mut frames: Vec<Frame> = Vec::new();

        while let Some(raw) = decoder.read_next_frame()? {
            let sub_w = raw.width as u32;
            let sub_h = raw.height as u32;
            let sub_left = raw.left as u32;
            let sub_top = raw.top as u32;

            // Snapshot the canvas *before* compositing this frame if the
            // disposal method is "restore to previous" — we'll need to
            // roll back to this state after the frame is shown.
            if matches!(raw.dispose, DisposalMethod::Previous) {
                previous = Some(canvas.clone());
            }

            // Composite the sub-image onto the canvas. Transparent
            // source pixels (`alpha == 0`) are passed through, opaque
            // ones overwrite — that's the GIF89a rule.
            for fy in 0..sub_h {
                let dst_y = sub_top + fy;
                if dst_y >= canvas_h {
                    break;
                }
                for fx in 0..sub_w {
                    let dst_x = sub_left + fx;
                    if dst_x >= canvas_w {
                        break;
                    }
                    let src_i = ((fy * sub_w + fx) * 4) as usize;
                    let pixel = &raw.buffer[src_i..src_i + 4];
                    if pixel[3] == 0 {
                        continue;
                    }
                    let dst_i = ((dst_y * canvas_w + dst_x) * 4) as usize;
                    canvas[dst_i..dst_i + 4].copy_from_slice(pixel);
                }
            }

            // GIF delay is in centiseconds; clamp to avoid 0-delay
            // sources spinning the playback loop.
            let delay_ms = (raw.delay as u32) * 10;
            let delay_ms = if delay_ms == 0 { 100 } else { delay_ms };

            frames.push(Frame {
                width: canvas_w,
                height: canvas_h,
                rgba: canvas.clone(),
                delay_ms,
            });

            // Apply disposal so the *next* frame starts from the right
            // base. `Any` / `Keep` leave the canvas alone (next frame
            // sees this one), `Background` wipes the sub-rect to
            // transparent black, `Previous` rolls back to the snapshot
            // taken above.
            match raw.dispose {
                DisposalMethod::Background => {
                    for fy in 0..sub_h {
                        let dst_y = sub_top + fy;
                        if dst_y >= canvas_h {
                            break;
                        }
                        for fx in 0..sub_w {
                            let dst_x = sub_left + fx;
                            if dst_x >= canvas_w {
                                break;
                            }
                            let dst_i = ((dst_y * canvas_w + dst_x) * 4) as usize;
                            canvas[dst_i..dst_i + 4].copy_from_slice(&[0, 0, 0, 0]);
                        }
                    }
                }
                DisposalMethod::Previous => {
                    if let Some(prev) = &previous {
                        canvas.copy_from_slice(prev);
                    }
                }
                DisposalMethod::Any | DisposalMethod::Keep => {}
            }
        }

        Ok(Self {
            frames,
            cursor: 0,
            canvas_w,
            canvas_h,
        })
    }

    /// Total number of pre-decoded frames.
    pub fn len(&self) -> usize {
        self.frames.len()
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }
}

impl VideoSource for GifSource {
    fn dimensions(&self) -> (u32, u32) {
        (self.canvas_w, self.canvas_h)
    }

    fn next_frame(&mut self) -> Option<Frame> {
        let frame = self.frames.get(self.cursor)?.clone();
        self.cursor += 1;
        // EOF is signalled by the next call returning `None` —
        // we leave `cursor` past the end so the player can decide
        // whether to `reset` and loop.
        Some(frame)
    }

    fn reset(&mut self) {
        self.cursor = 0;
    }
}
