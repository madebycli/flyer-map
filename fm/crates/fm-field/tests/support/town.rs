//! A made-up town for the tests of fm-field: a lattice of streets with houses on both sides, the same everywhere (it depends only on the
//! place asked for). The app and the try-out mode take theirs through the real derivation (fm_maps::made_up).
#![allow(dead_code)]
use fm_domain::Key;
use fm_field::{
    geo::{Bounds, Frame},
    Field, House, LngLat, Street,
};

/// The lattice is anchored here; nothing of it is real.
pub const ORIGIN: LngLat = [13.0, 51.2];
/// The distance between two streets, in metres.
pub const BLOCK: f64 = 96.0;
const EAST_WEST: [&str; 8] = ["Lindenweg", "Hauptstraße", "Kirchgasse", "Schulstraße", "Rosenweg", "Gartenstraße", "Bergstraße", "Uferweg"];
const NORTH_SOUTH: [&str; 8] = ["Am Markt", "Birkenallee", "Mühlenweg", "Eichenweg", "Wiesenpfad", "Tulpenstraße", "Sonnenhang", "Akazienweg"];
/// Houses on each side of a street piece.
const PER_SIDE: i64 = 3;

fn name(list: &[&str; 8], lane: i64) -> String {
    list[lane.rem_euclid(8) as usize].to_string()
}

/// A point of the lattice in metres: crossing (`i`, `j`).
fn crossing(i: i64, j: i64) -> [f64; 2] {
    [i as f64 * BLOCK, j as f64 * BLOCK]
}

fn house(frame: &Frame, field: &mut Field, key: String, at: [f64; 2], number: i64) {
    let (w, h) = (6.5, 5.0);
    let ring = [[at[0] - w, at[1] - h], [at[0] + w, at[1] - h], [at[0] + w, at[1] + h], [at[0] - w, at[1] + h], [at[0] - w, at[1] - h]];
    field.houses.push(House {
        key: Key::house(&key),
        at: frame.lnglat(at),
        ring: ring.iter().map(|p| frame.lnglat(*p)).collect(),
        street: Some(field.streets.len() as u32 - 1),
        number: number.to_string(),
        addr: None,
    });
}

/// The street pieces that touch the box, with their houses. The same piece asked for from two overlapping boxes is the same piece: same key,
/// same houses, same numbers.
pub fn around(west: f64, south: f64, east: f64, north: f64) -> Field {
    let frame = Frame::at(ORIGIN);
    let (lo, hi) = (frame.xy([west, south]), frame.xy([east, north]));
    let lane = |m: f64| (m / BLOCK).floor() as i64;
    let mut field = Field::default();
    for i in lane(lo[0]) - 1..=lane(hi[0]) + 1 {
        for j in lane(lo[1]) - 1..=lane(hi[1]) + 1 {
            // east-west piece from (i, j) to (i + 1, j): houses north (odd) and south (even) of it
            let (a, b) = (crossing(i, j), crossing(i + 1, j));
            field.streets.push(Street {
                key: Key::segment(&format!("t{i}.{j}e")),
                name: name(&EAST_WEST, j),
                line: vec![frame.lnglat(a), frame.lnglat(b)],
                path: false,
            });
            for n in 0..PER_SIDE {
                let x = a[0] + BLOCK * (n as f64 + 0.5) / PER_SIDE as f64;
                let number = (i * PER_SIDE + n) * 2;
                house(&frame, &mut field, format!("t{i}.{j}e{n}n"), [x, a[1] + 15.0], number.rem_euclid(400) + 1);
                house(&frame, &mut field, format!("t{i}.{j}e{n}s"), [x, a[1] - 15.0], number.rem_euclid(400) + 2);
            }
            // north-south piece from (i, j) to (i, j + 1): one house on each side, in the middle of the block
            let b2 = crossing(i, j + 1);
            field.streets.push(Street {
                key: Key::segment(&format!("t{i}.{j}n")),
                name: name(&NORTH_SOUTH, i),
                line: vec![frame.lnglat(a), frame.lnglat(b2)],
                path: false,
            });
            let y = a[1] + BLOCK * 0.5;
            house(&frame, &mut field, format!("t{i}.{j}n0e"), [a[0] + 15.0, y], (j * 2).rem_euclid(400) + 1);
            house(&frame, &mut field, format!("t{i}.{j}n0w"), [a[0] - 15.0, y], (j * 2).rem_euclid(400) + 2);
            let _ = b;
        }
    }
    field
}

/// What of the town belongs to a Gebiet with this outline.
pub fn within(ring: &[LngLat]) -> Field {
    let b = Bounds::of(ring);
    if b.is_empty() {
        return Field::default();
    }
    around(b.min[0], b.min[1], b.max[0], b.max[1]).within(ring)
}

/// A rectangle of whole blocks: from crossing (`i`, `j`), `w` blocks east and `h` blocks north, pulled in a little so that the houses of the
/// streets on its border are inside on one side only. For furnishing a try-out Aktion.
pub fn blocks(i: i64, j: i64, w: i64, h: i64) -> Vec<LngLat> {
    let frame = Frame::at(ORIGIN);
    let (a, b) = (crossing(i, j), crossing(i + w, j + h));
    let pull = 2.0;
    [[a[0] + pull, a[1] + pull], [b[0] - pull, a[1] + pull], [b[0] - pull, b[1] - pull], [a[0] + pull, b[1] - pull], [a[0] + pull, a[1] + pull]]
        .iter()
        .map(|p| frame.lnglat(*p))
        .collect()
}
