use std::{num::NonZeroUsize, ops::Range};

#[derive(Debug, Eq, PartialEq, Clone, Copy)]
pub struct LineColumn {
    pub(super) line: NonZeroUsize,
    pub(super) column: NonZeroUsize,
}

#[derive(Debug, Eq, PartialEq, Clone)]
pub struct Span {
    pub(super) file: String,
    pub(super) start: LineColumn,
    pub(super) end: LineColumn,
    pub(super) byte_range: Range<usize>,
}
