//! What a tool does with what the finger hit: which keys change to which status, and what to remember for taking it back. Pure.
use crate::app::{marking::Marking, state::Undo};
use fm_domain::{GebietId, Key, Status};
use fm_field::{Field, Index, LngLat};

/// How far (in screen pixels) a tap may miss a house or a street.
pub const TAP_REACH_PX: f64 = 22.0;
/// How near (screen px) a corner being drawn must come to the border of another Gebiet to snap onto it, and to one of its corners.
pub const SNAP_REACH_PX: f64 = 16.0;
pub const SNAP_CORNER_PX: f64 = 22.0;
/// How close to a street (px) a tap with Strecke takes the street before a house (v5: 14).
pub const STREET_FIRST_PX: f64 = 14.0;

/// Metres per screen pixel at a latitude and zoom (MapLibre: 512 px tiles).
pub fn metres_per_px(lat: f64, zoom: f64) -> f64 {
    40_075_016.686 * lat.to_radians().cos() / (512.0 * 2f64.powf(zoom))
}

/// What a tap hit in a Gebiet.
#[derive(Clone, Debug, PartialEq)]
pub enum Hit {
    House(u32),
    /// A street piece (its place in the field).
    Street(u32),
    Nothing,
}

pub fn hit(index: &Index, at: LngLat, reach_m: f64) -> Hit {
    if let Some(h) = index.house_at(at, reach_m) {
        return Hit::House(h);
    }
    match index.street_at(at, reach_m * 0.7) {
        Some(s) => Hit::Street(s),
        None => Hit::Nothing,
    }
}

/// What marking these street pieces sets, as v5 did: each piece, and with "Häuser mitmarkieren" its houses; with "Nur Straßen mit
/// Häusern" a street without houses is left out. Each key once, in order.
pub fn street_keys(index: &Index, field: &Field, pieces: impl IntoIterator<Item = u32>, m: Marking) -> Vec<Key> {
    let mut out: Vec<Key> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for piece in pieces {
        if m.houses_only && index.bare(piece) {
            continue;
        }
        let houses = if m.with_houses { index.houses_of(piece) } else { &[] };
        let keys = std::iter::once(field.streets[piece as usize].key.clone()).chain(houses.iter().map(|h| field.houses[*h as usize].key.clone()));
        for k in keys {
            if seen.insert(k.clone()) {
                out.push(k);
            }
        }
    }
    out
}

/// A change to make: these keys to that status, and what they were.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub status: Status,
    pub keys: Vec<Key>,
    pub undo: Undo,
}

/// Set `keys` to `paint`. With `toggle` (a tap) keys that all have `paint` already go back to open. Keys that would not change are left out;
/// nothing to change is `None`.
pub fn change(gebiet: &GebietId, keys: &[Key], paint: Status, toggle: bool, now: impl Fn(&Key) -> Status) -> Option<Change> {
    let status = if toggle && !keys.is_empty() && keys.iter().all(|k| now(k) == paint) { Status::Open } else { paint };
    let mut seen = std::collections::BTreeSet::new();
    let before: Vec<(Key, Status)> = keys.iter().filter(|k| seen.insert((*k).clone())).map(|k| (k.clone(), now(k))).filter(|(_, s)| *s != status).collect();
    if before.is_empty() {
        return None;
    }
    Some(Change { status, keys: before.iter().map(|(k, _)| k.clone()).collect(), undo: Undo { gebiet: gebiet.clone(), before } })
}

/// Taking a step back: per status the keys to set.
pub fn undo_groups(undo: &Undo) -> Vec<(Status, Vec<Key>)> {
    Status::ALL
        .into_iter()
        .map(|s| (s, undo.before.iter().filter(|(_, b)| *b == s).map(|(k, _)| k.clone()).collect::<Vec<_>>()))
        .filter(|(_, keys)| !keys.is_empty())
        .collect()
}

/// A loop drawn by a finger is a loop only when it is long enough to hold something.
pub fn is_loop(points: &[LngLat]) -> bool {
    points.len() >= 3
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn g() -> GebietId {
        GebietId::new("g")
    }

    #[test]
    fn a_tap_toggles_and_a_stroke_does_not() {
        let k = Key::house("1");
        let done = |_: &Key| Status::Completed;
        let open = |_: &Key| Status::Open;
        assert_eq!(change(&g(), std::slice::from_ref(&k), Status::Completed, true, done).unwrap().status, Status::Open, "a second tap takes it back");
        assert!(change(&g(), std::slice::from_ref(&k), Status::Completed, false, done).is_none(), "a stroke over done houses changes nothing");
        let c = change(&g(), &[k.clone(), k.clone()], Status::Later, true, open).unwrap();
        assert_eq!((c.status, c.keys.len()), (Status::Later, 1), "each key once");
        assert_eq!(c.undo.before, vec![(k, Status::Open)]);
        assert!(change(&g(), &[], Status::Later, true, open).is_none());
    }

    #[test]
    fn a_tap_on_a_partly_done_street_finishes_it() {
        let (a, b) = (Key::house("a"), Key::house("b"));
        let now: HashMap<Key, Status> = [(a.clone(), Status::Completed), (b.clone(), Status::Open)].into();
        let c = change(&g(), &[a.clone(), b.clone()], Status::Completed, true, |k| now[k]).unwrap();
        assert_eq!((c.status, c.keys.clone()), (Status::Completed, vec![b]));
    }

    #[test]
    fn undo_puts_back_what_was_there_grouped_by_status() {
        let undo = Undo { gebiet: g(), before: vec![(Key::house("1"), Status::Open), (Key::house("2"), Status::Later), (Key::house("3"), Status::Open)] };
        let groups = undo_groups(&undo);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0], (Status::Open, vec![Key::house("1"), Key::house("3")]));
        assert_eq!(groups[1], (Status::Later, vec![Key::house("2")]));
    }

    #[test]
    fn a_tap_hits_a_house_before_a_street_and_a_street_before_nothing() {
        let ring = fm_maps::made_up::blocks(0, 0, 2, 2, 2.0);
        let cell = fm_domain::map::CellId::of(ring[0]);
        let piece = fm_maps::derive(&fm_maps::made_up::for_cell(cell), cell).unwrap();
        let field = fm_maps::assemble(&[piece], &ring);
        let index = Index::new(&field);
        assert_eq!(hit(&index, field.houses[3].at, 8.0), Hit::House(3));
        let street = &field.streets[0];
        let mid = [(street.line[0][0] + street.line[1][0]) / 2.0, (street.line[0][1] + street.line[1][1]) / 2.0];
        match hit(&index, mid, 8.0) {
            Hit::Street(s) => assert!(!index.houses_of(s).is_empty()),
            other => panic!("{other:?}"),
        }
        assert_eq!(hit(&index, [14.0, 52.0], 8.0), Hit::Nothing);
    }

    #[test]
    fn a_pixel_is_about_half_a_metre_at_zoom_sixteen_and_a_half() {
        // MapLibre: 512 px tiles; at 51° north the earth is narrower by cos(51°)
        let m = metres_per_px(51.2, 16.5);
        assert!((0.52..0.54).contains(&m), "{m}");
        assert!((metres_per_px(51.2, 15.5) / m - 2.0).abs() < 1e-9);
    }
}
#[cfg(test)]
mod streets {
    use super::street_keys;
    use crate::app::marking::Marking;
    use fm_domain::Key;
    use fm_field::{Field, House, Index, Street};

    /// Street a in three pieces with a house on a~1; street b in one piece without a house.
    fn field() -> Field {
        let street = |key: &str, x: f64| Street { key: Key::segment(key), name: "Weg".into(), line: vec![[x, 51.2], [x + 0.0001, 51.2]], path: false };
        let house = House { key: Key::house("h"), at: [13.00015, 51.20005], ring: Vec::new(), street: Some(1), number: "1".into(), addr: None };
        Field { streets: vec![street("a~0", 13.0), street("a~1", 13.0001), street("a~2", 13.0002), street("b", 13.001)], houses: vec![house] }
    }

    fn keys(v: Vec<Key>) -> Vec<String> {
        v.into_iter().map(|k| k.as_str().to_string()).collect()
    }

    #[test]
    fn a_street_takes_its_houses_unless_asked_not_to_and_bare_streets_are_left_out_on_request() {
        let f = field();
        let index = Index::new(&f);
        let all = [0, 1, 2, 3];
        let m = Marking::default();
        assert_eq!(keys(street_keys(&index, &f, all, m)), ["s:a~0", "s:a~1", "h:h", "s:a~2", "s:b"]);
        assert_eq!(keys(street_keys(&index, &f, all, Marking { with_houses: false, ..m })), ["s:a~0", "s:a~1", "s:a~2", "s:b"]);
        assert_eq!(keys(street_keys(&index, &f, all, Marking { houses_only: true, ..m })), ["s:a~0", "s:a~1", "h:h", "s:a~2"]);
        // each key once, however often a piece comes
        assert_eq!(street_keys(&index, &f, [1, 1, 1], m).len(), 2);
    }

    #[test]
    fn the_map_leaves_out_what_it_is_told() {
        let f = field();
        let index = Index::new(&f);
        let json = crate::map::layers::streets(&f, |i| index.bare(i as u32));
        assert!(json.contains("a~2") && !json.contains("\"s:b\""), "{json}");
        assert!(crate::map::layers::streets(&f, |_| false).contains("\"s:b\""));
    }
}
