//! Frame — a single RGBA bitmap with a presentation delay.
//!
//! Frames are the universal currency of [`crate::VideoSource`]. The
//! component never touches the codec layer directly: every source — GIF,
//! FFmpeg, procedural — emits [`Frame`]s, and the renderer turns them
//! into terminal cells.
//!
//! Pixels are stored row-major as `[R, G, B, A, R, G, B, A, …]`. Alpha is
//! pre-blended against an opaque source; transparent pixels (alpha < 255)
//! are still painted (renderer treats sub-1 alpha as "skip this pixel"
//! for half-block top/bottom slots, so transparent regions show whatever
//! is underneath in the terminal).

use std::fmt;

#[derive(Clone)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    /// Row-major RGBA bytes. Length must be `width * height * 4`.
    pub rgba: Vec<u8>,
    /// How long this frame should remain on screen before the next
    /// one is shown. The player respects this only when running in
    /// `Fps::Native` mode; otherwise the configured FPS wins.
    pub delay_ms: u32,
}

impl fmt::Debug for Frame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Frame")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("delay_ms", &self.delay_ms)
            .field("rgba_len", &self.rgba.len())
            .finish()
    }
}

impl Frame {
    /// Construct an all-black opaque frame of the given size.
    pub fn blank(width: u32, height: u32) -> Self {
        let mut rgba = vec![0u8; (width as usize) * (height as usize) * 4];
        for px in rgba.chunks_exact_mut(4) {
            px[3] = 255;
        }
        Self {
            width,
            height,
            rgba,
            delay_ms: 0,
        }
    }

    /// Sample one pixel. Returns black-transparent when out of bounds —
    /// callers downsampling near the edge shouldn't have to special-case.
    #[inline]
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        if x >= self.width || y >= self.height {
            return [0, 0, 0, 0];
        }
        let i = (y as usize * self.width as usize + x as usize) * 4;
        [
            self.rgba[i],
            self.rgba[i + 1],
            self.rgba[i + 2],
            self.rgba[i + 3],
        ]
    }

    /// Nearest-neighbour resample to `(target_w, target_h)`. Cheap and
    /// good enough for terminal rendering — the output pixels are big
    /// enough that bilinear blur would hurt more than it helps.
    pub fn resize_nearest(&self, target_w: u32, target_h: u32) -> Frame {
        if target_w == self.width && target_h == self.height {
            return self.clone();
        }
        // An empty source has no pixels to sample — and `width - 1` /
        // `height - 1` below would wrap. Return an opaque black frame.
        if self.width == 0 || self.height == 0 {
            let mut blank = Frame::blank(target_w, target_h);
            blank.delay_ms = self.delay_ms;
            return blank;
        }
        let mut out = vec![0u8; (target_w as usize) * (target_h as usize) * 4];
        let sx = self.width as f32 / target_w.max(1) as f32;
        let sy = self.height as f32 / target_h.max(1) as f32;
        for ty in 0..target_h {
            let src_y = (ty as f32 * sy) as u32;
            for tx in 0..target_w {
                let src_x = (tx as f32 * sx) as u32;
                let src_i = (src_y.min(self.height - 1) as usize * self.width as usize
                    + src_x.min(self.width - 1) as usize)
                    * 4;
                let dst_i = (ty as usize * target_w as usize + tx as usize) * 4;
                out[dst_i..dst_i + 4].copy_from_slice(&self.rgba[src_i..src_i + 4]);
            }
        }
        Frame {
            width: target_w,
            height: target_h,
            rgba: out,
            delay_ms: self.delay_ms,
        }
    }
}
