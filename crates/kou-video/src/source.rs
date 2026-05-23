//! `VideoSource` — the pluggable frame producer trait.
//!
//! A source owns whatever it needs to decode (file handle, FFmpeg
//! contexts, a procedural counter), exposes its natural pixel dimensions
//! up-front, and emits one [`Frame`] per call to [`next_frame`]. Returning
//! `None` signals end-of-stream; the component then either stops (if
//! `looping=false`) or calls [`reset`] and tries again.
//!
//! [`next_frame`]: VideoSource::next_frame
//! [`reset`]: VideoSource::reset

use std::cell::RefCell;
use std::rc::Rc;

use crate::frame::Frame;

pub trait VideoSource: 'static {
    /// Natural source dimensions in pixels — used as the upper bound
    /// when the component auto-derives the terminal grid size.
    fn dimensions(&self) -> (u32, u32);

    /// Pull the next decoded frame, or `None` at end-of-stream.
    fn next_frame(&mut self) -> Option<Frame>;

    /// Seek back to the first frame. Sources that can't seek may
    /// re-open the underlying stream from scratch.
    fn reset(&mut self);
}

/// Forward through a boxed source so callers can return
/// `Box<dyn VideoSource>` from a [`use_video`](crate::use_video)
/// initialiser when the concrete type isn't known statically (e.g. a
/// runtime choice between a real file and a procedural fallback).
impl VideoSource for Box<dyn VideoSource> {
    fn dimensions(&self) -> (u32, u32) {
        (**self).dimensions()
    }

    fn next_frame(&mut self) -> Option<Frame> {
        (**self).next_frame()
    }

    fn reset(&mut self) {
        (**self).reset();
    }
}

/// Shared, mutable handle to a [`VideoSource`].
///
/// We hide the source behind `Rc<RefCell<Box<dyn …>>>` so the component
/// can stash it across renders (via `use_ref`) and the animation
/// callback can borrow it mutably without dragging generics into the
/// public surface.
pub type VideoHandle = Rc<RefCell<Box<dyn VideoSource>>>;

/// Box up any [`VideoSource`] into a [`VideoHandle`].
///
/// Prefer [`use_video`](crate::use_video) inside a component — it
/// memoises the handle across renders. `video_handle` is the lower-level
/// primitive for cases where you want to construct the source outside
/// any component (tests, prebuilt static handles, …).
pub fn video_handle<S>(source: S) -> VideoHandle
where
    S: VideoSource,
{
    Rc::new(RefCell::new(Box::new(source)))
}
