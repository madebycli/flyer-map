//! A Gebiet while it is drawn: an open path of corners, one tap at a time. A corner that would make the path cross itself is refused at
//! the tap, so the drawing never shows a torn outline and never ends in one (Plan 064 B3).
use crate::{frame::Frame, ring::crosses, LngLat};

/// Would the segment from the last corner of `path` to `next` cross the path drawn so far? The segment just before it shares a corner and
/// does not count, unless `next` turns straight back onto it.
pub fn next_crosses(path: &[LngLat], next: LngLat) -> bool {
    let n = path.len();
    if n < 2 {
        return false;
    }
    let frame = Frame::around(path.iter().chain([&next]));
    let last = path[n - 1];
    // turning straight back along the previous edge
    if crosses(&frame, path[n - 2], last, last, next) || crosses(&frame, last, next, path[n - 2], last) {
        return true;
    }
    (0..n - 2).any(|i| crosses(&frame, path[i], path[i + 1], last, next))
}

/// Would closing the path (last corner back to the first) cross it?
pub fn closing_crosses(path: &[LngLat]) -> bool {
    let n = path.len();
    if n < 4 {
        return false;
    }
    let frame = Frame::around(path);
    let (last, first) = (path[n - 1], path[0]);
    (1..n - 2).any(|i| crosses(&frame, path[i], path[i + 1], last, first))
}
