//! A Gebiet from its pieces: put together, linked across the cell edges, cut to the outline.
use crate::piece::Piece;
use fm_domain::{
    map::{cells_of, MapPins, Pin},
    Key,
};
use fm_field::{Field, House, Street};
use std::collections::HashMap;

/// The houses and streets inside `ring` from the pieces of its cells. A house whose street lies in a piece not given keeps its own address.
pub fn assemble(pieces: &[Piece], ring: &[[f64; 2]]) -> Field {
    let mut field = Field::default();
    let mut at: HashMap<Key, u32> = HashMap::new();
    for piece in pieces {
        for s in &piece.streets {
            if !at.contains_key(&s.key) {
                at.insert(s.key.clone(), field.streets.len() as u32);
                field.streets.push(Street { key: s.key.clone(), name: s.name.clone(), line: s.line.clone(), path: s.path });
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    for piece in pieces {
        for h in piece.houses.iter().filter(|h| seen.insert(h.key.clone())) {
            let street = h.street.as_ref().and_then(|k| at.get(k).copied());
            // the address the house names, unless it is the name of its piece anyway
            let addr = h.addr.clone().filter(|a| street.is_none_or(|s| field.streets[s as usize].name != *a));
            field.houses.push(House { key: h.key.clone(), at: h.at, ring: h.ring.clone(), street, number: h.number.clone(), addr });
        }
    }
    field.within(ring)
}

/// The houses and streets of a Gebiet from the bytes of its pieces as they were loaded by name: each must be what its name says. With the
/// derivation that made them (for the pins). The heavy part of opening a Gebiet, done once on the background thread.
pub fn ground(named: &[(&str, &[u8])], ring: &[[f64; 2]]) -> Result<(Field, String), crate::MapError> {
    let pieces = named.iter().map(|(name, bytes)| Piece::read(bytes, name)).collect::<Result<Vec<_>, _>>()?;
    let engine = pieces.first().map(|p| p.engine.clone()).unwrap_or_else(|| crate::ENGINE.into());
    Ok((assemble(&pieces, ring), engine))
}

/// The pins of a Gebiet: its pieces in the order of its cells, and how many houses lie inside it. `None` when a piece is missing.
pub fn pins(ring: &[[f64; 2]], named: &[(String, Piece)]) -> Option<MapPins> {
    let cells = cells_of(ring)?;
    let mut pins = Vec::with_capacity(cells.len());
    let mut used = Vec::with_capacity(cells.len());
    for cell in cells {
        let (name, piece) = named.iter().find(|(_, p)| p.cell == cell)?;
        pins.push(Pin { cell, name: name.clone() });
        used.push(piece.clone());
    }
    let engine = used.first().map(|p| p.engine.clone()).unwrap_or_else(|| crate::ENGINE.into());
    Some(MapPins { pins, engine, houses: assemble(&used, ring).houses.len() as u32 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::piece::{PieceHouse, PieceStreet, FORMAT};
    use fm_domain::map::CellId;

    fn piece(x: i32, streets: Vec<PieceStreet>, houses: Vec<PieceHouse>) -> Piece {
        Piece { v: FORMAT, cell: CellId { x, y: 2560 }, engine: "t".into(), streets, houses }
    }
    fn street(key: &str, name: &str, from: [f64; 2], to: [f64; 2]) -> PieceStreet {
        PieceStreet { key: Key::segment(key), name: name.into(), line: vec![from, to], path: false }
    }
    fn house(key: &str, at: [f64; 2], street: Option<&str>, addr: Option<&str>) -> PieceHouse {
        let d = 0.00005;
        let ring = vec![[at[0] - d, at[1] - d], [at[0] + d, at[1] - d], [at[0] + d, at[1] + d], [at[0] - d, at[1] + d], [at[0] - d, at[1] - d]];
        PieceHouse { key: Key::house(key), at, ring, street: street.map(Key::segment), number: "1".into(), addr: addr.map(String::from) }
    }

    #[test]
    fn a_house_finds_its_street_in_the_neighbouring_piece_and_keeps_its_address_without_it() {
        // the edge between x = 434 and 435 is at 13.05
        let west = piece(
            434,
            vec![street("w", "Weststraße", [13.0490, 51.207], [13.0499, 51.207])],
            vec![house("a", [13.0495, 51.2071], Some("e"), Some("Oststraße"))],
        );
        let east = piece(
            435,
            vec![street("e", "Oststraße", [13.0500, 51.207], [13.0510, 51.207])],
            vec![house("b", [13.0505, 51.2071], Some("e"), Some("Oststraße"))],
        );
        let ring = vec![[13.048, 51.206], [13.052, 51.206], [13.052, 51.208], [13.048, 51.208], [13.048, 51.206]];
        let both = assemble(&[west.clone(), east.clone()], &ring);
        let a = both.houses.iter().find(|h| h.key == Key::house("a")).unwrap();
        assert_eq!(a.street.map(|s| both.streets[s as usize].name.as_str()), Some("Oststraße"), "linked across the edge");
        assert_eq!(a.addr, None, "the address is the name of its piece: not kept twice");
        let alone = assemble(&[west], &ring);
        let a = &alone.houses[0];
        assert_eq!((a.street, alone.address(a)), (None, "Oststraße 1".to_string()), "without the other piece it keeps its own address");
        // the same piece given twice holds each house once
        assert_eq!(assemble(&[east.clone(), east], &ring).houses.len(), 1);
    }
}
