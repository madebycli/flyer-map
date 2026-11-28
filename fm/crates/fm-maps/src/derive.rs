//! From the raw data of a cell to its piece: the Overpass answer cleaned up (`flyermap_pack::normalize`), the network derived and cut to the
//! cell (`flyermap_engine`), and turned into houses and street pieces with keys the server accepts.
use crate::piece::{Piece, PieceHouse, PieceStreet, FORMAT};
use fm_domain::{map::CellId, Key};

/// The derivation, as named in a pin: the engine's own version and this crate's way of using it.
pub const ENGINE: &str = "engine-v5.6/maps-1";
/// Raw data is fetched this far around a cell, so that the streets of houses near its edge are there to be found.
const MARGIN_M: f64 = 160.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MapError {
    /// The answer of the source is not a list of elements.
    Source,
    /// The engine could not read what the clean-up made (a fault of ours).
    Engine(String),
    /// Loaded bytes are not what their name says.
    NotItsName,
    Unreadable,
    Format(u8),
}

/// `[south, west, north, east]`: what is asked of the source for a cell.
pub fn fetch_box(cell: CellId) -> [f64; 4] {
    let [w, s, e, n] = cell.bounds();
    flyermap_pack::padded_bbox(&[[w, s], [e, n]], MARGIN_M)
}

/// The Overpass query for a cell.
pub fn overpass_query(cell: CellId) -> String {
    flyermap_pack::overpass_query(&fetch_box(cell))
}

/// Derive the piece of `cell` from an Overpass answer for [`fetch_box`]. The engine takes the source in the order of its ids and breaks
/// every tie by an id, so the order of the source never shows. The piece holds the houses whose centre lies in the cell, the street pieces
/// that start in it, and every street piece one of its houses belongs to wherever it starts: a Gebiet that pins only this cell still knows
/// the street of each of its houses. Houses are never in two pieces; such a street piece may be, and counts once when they are put together.
pub fn derive(answer: &serde_json::Value, cell: CellId) -> Result<Piece, MapError> {
    let (raw, _stats) = flyermap_pack::normalize(answer).map_err(|_| MapError::Source)?;
    let json = serde_json::to_vec(&raw).map_err(|e| MapError::Engine(e.to_string()))?;
    let raw = flyermap_engine::parse_raw(&json).map_err(MapError::Engine)?;
    let network = flyermap_engine::derive_parsed(&raw);
    let houses: Vec<PieceHouse> = network
        .houses
        .iter()
        .filter(|h| cell.holds(h.center))
        .map(|h| {
            let street = h.parent.as_ref().or(h.street_parent.as_ref()).map(|id| Key::segment(id));
            PieceHouse {
                key: Key::house(&h.id),
                at: h.center,
                ring: h.ring.clone(),
                street: street.filter(Key::is_wire_valid),
                number: h.number.clone().unwrap_or_default(),
                addr: h.street.clone(),
            }
        })
        .filter(|h| h.key.is_wire_valid())
        .collect();
    let needed: std::collections::HashSet<&Key> = houses.iter().filter_map(|h| h.street.as_ref()).collect();
    let streets = network
        .segments
        .iter()
        .map(|seg| (seg, Key::segment(&seg.id)))
        .filter(|(seg, key)| key.is_wire_valid() && ((seg.visible && seg.coords.first().is_some_and(|p| cell.holds(*p))) || needed.contains(key)))
        .map(|(seg, key)| PieceStreet {
            key,
            name: seg.name.clone().unwrap_or_default(),
            line: seg.coords.clone(),
            path: seg.cls != flyermap_engine::model::RoadClass::Street,
        })
        .collect();
    Ok(Piece { v: FORMAT, cell, engine: ENGINE.into(), streets, houses })
}
