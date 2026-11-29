//! The map: MapLibre (the one foreign part) through a thin bridge, our layers, and the gestures of the tools.
pub mod bridge;
mod ink;
pub mod layers;
mod paint;
mod strokes;
mod view;
mod watch;

pub use view::{view_scale, MapView};
