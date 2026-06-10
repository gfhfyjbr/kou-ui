//! `FfmpegSource` — decode any container/codec FFmpeg understands.
//!
//! Enable the `ffmpeg` Cargo feature to pull this in. The source is a
//! thin wrapper around `ffmpeg-the-third` (the maintained fork of
//! `ffmpeg-next`): open a file, find the best video stream, configure
//! an RGBA scaler at the source resolution, then produce one [`Frame`]
//! per `next_frame()` call by pulling packets and pumping the decoder
//! until it yields a picture.
//!
//! Unlike [`GifSource`](crate::gif_source::GifSource), this one
//! **streams** — no `Vec<Frame>` cache. `reset()` re-opens the file
//! from scratch (FFmpeg seek-to-start is reliable for local files but
//! fragile for live streams, so we use the heaviest hammer).

use std::error::Error;
use std::fmt;
use std::path::{Path, PathBuf};

use ffmpeg::format::{Pixel, input};
use ffmpeg::media::Type;
use ffmpeg::software::scaling::{Context as Scaler, Flags};
use ffmpeg::util::frame::video::Video as FfVideo;
use ffmpeg_the_third as ffmpeg;

use crate::frame::Frame;
use crate::source::VideoSource;

#[derive(Debug)]
pub struct FfmpegError(pub ffmpeg::Error);

impl fmt::Display for FfmpegError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ffmpeg error: {}", self.0)
    }
}

impl Error for FfmpegError {}

impl From<ffmpeg::Error> for FfmpegError {
    fn from(e: ffmpeg::Error) -> Self {
        Self(e)
    }
}

struct DecoderState {
    ictx: ffmpeg::format::context::Input,
    decoder: ffmpeg::decoder::Video,
    scaler: Scaler,
    stream_index: usize,
    eof: bool,
}

pub struct FfmpegSource {
    path: PathBuf,
    width: u32,
    height: u32,
    delay_ms: u32,
    state: DecoderState,
}

impl fmt::Debug for FfmpegSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FfmpegSource")
            .field("path", &self.path)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("delay_ms", &self.delay_ms)
            .finish_non_exhaustive()
    }
}

impl FfmpegSource {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, FfmpegError> {
        // `ffmpeg::init()` is idempotent and the docs explicitly
        // recommend calling it at every entry point.
        ffmpeg::init()?;
        // Silence FFmpeg's stderr logger. The library writes things
        // like "Error parsing Opus packet header" and "No accelerated
        // colorspace conversion found from yuv420p to rgba" straight
        // to stderr, which trashes any TUI rendering on top of it
        // (and ours is the primary consumer). This is a *global*
        // FFmpeg setting — if a caller needs to see the logs they
        // can raise it again with
        // `ffmpeg_the_third::util::log::set_level(...)`.
        ffmpeg::util::log::set_level(ffmpeg::util::log::Level::Quiet);

        let path: PathBuf = path.as_ref().to_path_buf();
        let state = Self::build_state(&path)?;
        let width = state.decoder.width();
        let height = state.decoder.height();
        // Derive a per-frame delay from the average frame rate. This is
        // a hint only — the player honours `Fps::Native` by reading
        // each frame's delay_ms.
        let avg_fps = state
            .ictx
            .stream(state.stream_index)
            .map(|s| s.avg_frame_rate())
            .filter(|r| r.numerator() > 0 && r.denominator() > 0)
            .map(|r| r.numerator() as f64 / r.denominator() as f64)
            .unwrap_or(30.0);
        let delay_ms = (1000.0 / avg_fps.max(1.0)).round() as u32;

        Ok(Self {
            path,
            width,
            height,
            delay_ms,
            state,
        })
    }

    fn build_state(path: &Path) -> Result<DecoderState, FfmpegError> {
        let ictx = input(path).map_err(FfmpegError)?;
        let stream = ictx
            .streams()
            .best(Type::Video)
            .ok_or(FfmpegError(ffmpeg::Error::StreamNotFound))?;
        let stream_index = stream.index();

        let decoder_ctx = ffmpeg::codec::context::Context::from_parameters(stream.parameters())?;
        let decoder = decoder_ctx.decoder().video()?;

        let scaler = Scaler::get(
            decoder.format(),
            decoder.width(),
            decoder.height(),
            Pixel::RGBA,
            decoder.width(),
            decoder.height(),
            Flags::BILINEAR,
        )?;

        Ok(DecoderState {
            ictx,
            decoder,
            scaler,
            stream_index,
            eof: false,
        })
    }
}

impl VideoSource for FfmpegSource {
    fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    fn next_frame(&mut self) -> Option<Frame> {
        let st = &mut self.state;
        let width = self.width;
        let height = self.height;
        let delay_ms = self.delay_ms;

        // Pump the decoder until it yields a picture or the stream
        // genuinely ends. The "send packet → drain frames" cadence
        // mirrors the canonical `dump-frames` example.
        loop {
            let mut decoded = FfVideo::empty();
            if st.decoder.receive_frame(&mut decoded).is_ok() {
                let mut rgba = FfVideo::empty();
                if st.scaler.run(&decoded, &mut rgba).is_err() {
                    return None;
                }
                let stride = rgba.stride(0);
                let data = rgba.data(0);
                let row_bytes = (width as usize) * 4;
                // A malformed decode can hand back a buffer smaller than
                // `height` rows of `width` RGBA pixels — bail out instead
                // of panicking on the slice below.
                let rows = height as usize;
                if stride < row_bytes
                    || rows
                        .checked_sub(1)
                        .and_then(|last| last.checked_mul(stride))
                        .map(|last_off| last_off + row_bytes > data.len())
                        .unwrap_or(true)
                {
                    return None;
                }
                let mut buf = Vec::with_capacity(row_bytes * rows);
                for y in 0..rows {
                    let off = y * stride;
                    buf.extend_from_slice(&data[off..off + row_bytes]);
                }
                return Some(Frame {
                    width,
                    height,
                    rgba: buf,
                    delay_ms,
                });
            }
            if st.eof {
                return None;
            }
            // Need more bytes — pull the next packet, or flush at EOF.
            // `ffmpeg-the-third` yields `Result<(Stream, Packet), Error>`
            // from `packets()`; we treat a hard error the same as EOF
            // so the player can loop or stop rather than panicking.
            let mut sent_any = false;
            for item in st.ictx.packets().by_ref() {
                let (stream, packet) = match item {
                    Ok(pair) => pair,
                    Err(_) => {
                        // Flush the decoder like the clean-EOF path
                        // below does, so reorder-buffered (B-)frames
                        // still drain before the stream ends.
                        let _ = st.decoder.send_eof();
                        st.eof = true;
                        break;
                    }
                };
                if stream.index() == st.stream_index {
                    if st.decoder.send_packet(&packet).is_err() {
                        return None;
                    }
                    sent_any = true;
                    break;
                }
            }
            if !sent_any && !st.eof {
                let _ = st.decoder.send_eof();
                st.eof = true;
            }
        }
    }

    fn reset(&mut self) {
        // Cheapest reliable rewind: re-open the input. Seeking to PTS 0
        // works for local files but not network streams, and the
        // cost is amortised across the loop length so simplicity wins.
        if let Ok(fresh) = Self::build_state(&self.path) {
            self.state = fresh;
        }
    }
}
