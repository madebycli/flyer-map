//! The field: the houses and street pieces of a place, as the map derivation gives them (Plan 062 §5), and what the marking tools ask of
//! them. Nothing here knows of statuses, rights or the screen: a tool asks "which houses", the device decides what happens to them.
pub mod geo;
mod index;
mod route;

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

impl Street {
    /// The street between two crossings this piece is part of, and where in it: the street engine cuts each such street into pieces of
    /// about ten metres and names them `<street>~<n>` (a street short enough for one piece keeps its own name, `n` 0).
    pub fn group(&self) -> (&str, u32) {
        let key = self.key.as_str();
        match key.rsplit_once('~') {
            Some((street, n)) => n.parse().map_or((key, 0), |n| (street, n)),
            None => (key, 0),
        }
    }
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
    /// The part of the field that belongs to a Gebiet: the houses that stand inside `ring`, the street pieces they stand on, and the
    /// pieces whose middle lies inside it (a crossing has no houses, and a Strecke runs over it: without them the way breaks at every
    /// corner; v5 kept them too).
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
        for (s, street) in self.streets.iter().enumerate() {
            if kept[s] != u32::MAX {
                continue;
            }
            let (Some(a), Some(b)) = (street.line.first(), street.line.last()) else { continue };
            let middle = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
            if bounds.has(middle) && geo::contains(ring, middle) {
                kept[s] = out.streets.len() as u32;
                out.streets.push(street.clone());
            }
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
