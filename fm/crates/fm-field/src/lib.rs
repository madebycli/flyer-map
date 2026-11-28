//! The field: the houses and street pieces of a place, as the map derivation gives them (Plan 062 §5), and what the marking tools ask of
//! them. Nothing here knows of statuses, rights or the screen: a tool asks "which houses", the device decides what happens to them.
pub mod geo;
mod index;

pub use geo::{LngLat, Metres};
pub use index::Index;

use fm_domain::Key;
use serde::{Deserialize, Serialize};

/// A piece of a street between two crossings (or a path houses stand on).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Street {
    pub key: Key,
    pub name: String,
    pub line: Vec<LngLat>,
    /// A footway or track: drawn dashed.
    #[serde(default)]
    pub path: bool,
}

/// A house with an address.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct House {
    pub key: Key,
    /// Where it is counted and tapped.
    pub at: LngLat,
    /// Its outline, closed (the first point again at the end).
    pub ring: Vec<LngLat>,
    /// The street piece it belongs to: an index into [`Field::streets`]. Real map data has houses no street is near enough to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub street: Option<u32>,
    pub number: String,
    /// The street its address names, when that is not the name of its piece (a house on a path, an address node).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub addr: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Field {
    pub streets: Vec<Street>,
    pub houses: Vec<House>,
}

impl Field {
    /// The part of the field that belongs to a Gebiet: the houses that stand inside `ring`, and the street pieces they stand on.
    pub fn within(&self, ring: &[LngLat]) -> Field {
        let mut kept = vec![u32::MAX; self.streets.len()];
        let mut out = Field::default();
        let bounds = geo::Bounds::of(ring);
        for house in self.houses.iter().filter(|h| bounds.has(h.at) && geo::contains(ring, h.at)) {
            let street = house.street.filter(|s| (*s as usize) < self.streets.len()).map(|s| {
                let slot = &mut kept[s as usize];
                if *slot == u32::MAX {
                    *slot = out.streets.len() as u32;
                    out.streets.push(self.streets[s as usize].clone());
                }
                *slot
            });
            out.houses.push(House { street, ..house.clone() });
        }
        out
    }

    /// The address of a house: street name and number (the street its address names, else its piece's).
    pub fn address(&self, house: &House) -> String {
        let street = house.addr.as_deref().or_else(|| house.street.and_then(|s| self.streets.get(s as usize)).map(|s| s.name.as_str())).unwrap_or("");
        match (street.is_empty(), house.number.is_empty()) {
            (false, false) => format!("{street} {}", house.number),
            (false, true) => street.to_string(),
            (true, false) => house.number.clone(),
            (true, true) => "Haus ohne Adresse".to_string(),
        }
    }
}
