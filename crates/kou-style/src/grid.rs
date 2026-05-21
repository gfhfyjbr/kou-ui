//! CSS Grid placeholders. The current shapes are minimal; refine later.

use crate::dimension::Dimension;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct TrackList {
    pub tracks: Vec<TrackSize>,
}

impl TrackList {
    pub fn new(tracks: impl IntoIterator<Item = TrackSize>) -> Self {
        Self {
            tracks: tracks.into_iter().collect(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum TrackSize {
    Single(Dimension),
    MinMax(Dimension, Dimension),
    Repeat(u32, Vec<TrackSize>),
}

#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum GridLine {
    #[default]
    Auto,
    Line(i32),
    Span(u32),
    Name(String),
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum GridAutoFlow {
    #[default]
    Row,
    Column,
    RowDense,
    ColumnDense,
}
