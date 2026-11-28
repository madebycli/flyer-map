//! The field: the houses and street pieces of a place, as the map derivation gives them (Plan 062 §5), and what the marking tools ask of
//! them. Nothing here knows of statuses, rights or the screen: a tool asks "which houses", the device decides what happens to them.
pub mod geo;
mod index;
pub mod town;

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
    /// The street piece it belongs to: an index into [`Field::streets`].
    pub street: u32,
    pub number: String,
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
            let slot = &mut kept[house.street as usize];
            if *slot == u32::MAX {
                *slot = out.streets.len() as u32;
                out.streets.push(self.streets[house.street as usize].clone());
            }
            out.houses.push(House { street: *slot, ..house.clone() });
        }
        out
    }

    /// The address of a house: street name and number.
    pub fn address(&self, house: &House) -> String {
        match self.streets.get(house.street as usize) {
            Some(street) if !street.name.is_empty() => format!("{} {}", street.name, house.number),
            _ => house.number.clone(),
        }
    }
}
