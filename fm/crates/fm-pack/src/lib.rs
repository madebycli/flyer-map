//! The raw map data of a cell, as the map source gives it: the box to ask for, the Overpass query, and the answer cleaned up into what the
//! street engine reads (`normalize`). No I/O: the device asks the source (Plan 062 §5). Same results as the TypeScript of v5 did (golden
//! vectors in `tests/vectors/pack.json`, recorded from it).
mod js;
mod normalize;
mod plan;

pub use normalize::{normalize, Address, Building, NormalizeError, PackStats, RawOsm, Way};
pub use plan::{overpass_query, padded_bbox, Bbox, LngLat};
