//! The street engine of Flyer Map 7 (Plan 062 §5): from the raw data of a cell to the street network and its houses (`derive_parsed`),
//! cut to a Gebiet (`derive_restricted`). A library only: `fm-maps` makes the pieces of map with it, on the device that draws a Gebiet.
mod area;
mod classify;
mod derive;
mod geo;
mod grid;
pub mod model;

use model::{LngLat, Network, RawOsm};

pub use derive::{CHUNK_METERS, ENGINE_VERSION};

/// Read the raw data of a cell (Overpass JSON).
pub fn parse_raw(raw: &[u8]) -> Result<RawOsm, String> {
    serde_json::from_slice(raw).map_err(|e| format!("pack_invalid: {e}"))
}
pub fn derive_parsed(raw: &RawOsm) -> model::Network {
    derive::derive_network(raw)
}

/// Derive and cut to a Gebiet (and to the cell, if given) in one step.
pub fn derive_restricted(raw: &RawOsm, ring: &[LngLat], cell: Option<[f64; 4]>) -> Network {
    area::restrict_to_area(derive::derive_network(raw), ring, cell)
}
