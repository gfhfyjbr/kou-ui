//! Media element events (HTMLMediaElement).

use crate::meta::EventMeta;

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum MediaKind {
    Play,
    Pause,
    Ended,
    Playing,
    Waiting,
    Stalled,
    Suspend,
    Seeking,
    Seeked,
    RateChange,
    VolumeChange,
    DurationChange,
    TimeUpdate,
    LoadStart,
    LoadedMetadata,
    LoadedData,
    CanPlay,
    CanPlayThrough,
    Progress,
    Emptied,
    Abort,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MediaEvent<Id> {
    pub kind: MediaKind,
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub current_time: f64,
    pub duration: f64,
    pub volume: f64,
    pub muted: bool,
    pub paused: bool,
    pub playback_rate: f64,
}
