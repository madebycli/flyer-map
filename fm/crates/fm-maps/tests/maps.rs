//! Pieces of map from raw data: valid, the same bytes for the same data whatever its order, no house in two pieces, linked across the
//! edge of a cell, refused when the bytes are not what the name says, and pinned the way the rules of an Aktion accept.
use fm_domain::{
    handle,
    map::{CellId, MapPins},
    Art, Body, Caller, Frame, Limits, Verdict, World,
};
use fm_maps::made_up;
use fm_maps::{assemble, derive, looks_like_piece, name_of, pins, MapError, Piece, FORMAT, HEAD};
use std::collections::BTreeMap;

/// A box across the edge between two cells: lat 51.205 to 51.209, lng 13.046 to 13.054 (the edge is at 13.05).
const BOX: [f64; 4] = [51.205, 13.046, 51.209, 13.054];
const WEST: CellId = CellId { x: 434, y: 2560 };
const EAST: CellId = CellId { x: 435, y: 2560 };

fn answer() -> serde_json::Value {
    made_up::overpass(BOX)
}

fn box_ring() -> Vec<[f64; 2]> {
    let [s, w, n, e] = BOX;
    vec![[w, s], [e, s], [e, n], [w, n], [w, s]]
}

#[test]
fn a_piece_holds_valid_houses_of_its_own_cell() {
    let piece = derive(&answer(), WEST).unwrap();
    assert!(piece.houses.len() > 30, "{}", piece.houses.len());
    assert!(!piece.streets.is_empty());
    assert!(piece.houses.iter().all(|h| WEST.holds(h.at) && h.key.is_wire_valid()));
    assert!(piece.streets.iter().all(|s| s.key.is_wire_valid()));
    let mut keys: Vec<_> = piece.houses.iter().map(|h| h.key.clone()).collect();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), piece.houses.len());
    assert!(piece.houses.iter().filter(|h| !h.number.is_empty()).count() > piece.houses.len() / 2, "the addresses came through");
}

#[test]
fn a_piece_holds_the_street_of_each_of_its_houses() {
    // the edge between the rows of cells is at 51.2 exactly, on a street: its houses to the south belong to a street piece of the north
    let south = CellId { x: 433, y: 2559 };
    let piece = derive(&made_up::for_cell(south), south).unwrap();
    let keys: std::collections::HashSet<_> = piece.streets.iter().map(|s| &s.key).collect();
    assert!(piece.houses.iter().all(|h| h.street.as_ref().is_some_and(|k| keys.contains(k))));
    assert!(piece.streets.iter().any(|s| !south.holds(s.line[0])), "some street piece it holds starts in the cell to the north");
}

#[test]
fn the_same_data_in_any_order_gives_the_same_bytes() {
    let (a, name) = derive(&answer(), WEST).unwrap().seal();
    let (b, again) = derive(&answer(), WEST).unwrap().seal();
    assert_eq!((a.clone(), name.clone()), (b, again));
    let mut shuffled = answer();
    let elements = shuffled["elements"].as_array_mut().unwrap();
    elements.reverse();
    let n = elements.len();
    elements.swap(0, n / 2);
    assert_eq!(derive(&shuffled, WEST).unwrap().seal().1, name, "the order of the source does not show");
    // nor the order of a piece made some other way
    let mut turned = derive(&answer(), WEST).unwrap();
    turned.houses.reverse();
    turned.streets.reverse();
    assert_eq!(turned.seal().1, name);
    // the last digits of a coordinate do not show either
    let mut piece = derive(&answer(), WEST).unwrap();
    piece.houses[0].at[0] += 1e-12;
    assert_eq!(piece.seal().1, name);
    piece.houses[0].at[0] += 1e-6;
    assert_ne!(piece.seal().1, name, "a real change does");
}

#[test]
fn neighbouring_pieces_share_nothing_and_together_are_the_whole() {
    let (west, east) = (derive(&answer(), WEST).unwrap(), derive(&answer(), EAST).unwrap());
    let w: std::collections::HashSet<_> = west.houses.iter().map(|h| h.key.clone()).collect();
    assert!(east.houses.iter().all(|h| !w.contains(&h.key)), "no house in both");
    // a street piece is in both only when a house of the other cell belongs to it
    let ws: std::collections::HashSet<_> = west.streets.iter().map(|s| s.key.clone()).collect();
    for s in east.streets.iter().filter(|s| ws.contains(&s.key)) {
        assert!(east.houses.iter().any(|h| h.street.as_ref() == Some(&s.key)) || west.houses.iter().any(|h| h.street.as_ref() == Some(&s.key)), "{}", s.key);
        assert_eq!(Some(s), west.streets.iter().find(|w| w.key == s.key), "and then the same in both");
    }
    // the whole box derived at once holds the same houses
    let raw = flyermap_engine::parse_raw(&serde_json::to_vec(&flyermap_pack::normalize(&answer()).unwrap().0).unwrap()).unwrap();
    let whole = flyermap_engine::derive_restricted(&raw, &box_ring(), None);
    let together = assemble(&[west.clone(), east.clone()], &box_ring());
    assert_eq!(together.houses.len(), whole.houses.len());
    assert!(together.houses.iter().all(|h| h.street.is_some()), "every house has its street (pieces of ten metres: nearly always in its own cell)");
}

#[test]
fn bytes_that_are_not_what_their_name_says_are_refused() {
    let (bytes, name) = derive(&answer(), WEST).unwrap().seal();
    assert_eq!(Piece::read(&bytes, &name).unwrap(), Piece::read(&bytes, &name_of(&bytes)).unwrap());
    let mut bad = bytes.clone();
    bad[10] ^= 1;
    assert_eq!(Piece::read(&bad, &name), Err(MapError::NotItsName));
    let mut other = derive(&answer(), WEST).unwrap();
    other.v = 9;
    let (b, n) = other.seal();
    assert_eq!(Piece::read(&b, &n), Err(MapError::Format(9)));
    assert_eq!(Piece::read(b"[]", &name_of(b"[]")), Err(MapError::Unreadable));
}

#[test]
fn the_pins_of_a_gebiet_are_taken_by_the_rules_of_the_aktion() {
    let named: Vec<(String, Piece)> = [WEST, EAST].into_iter().map(|c| derive(&answer(), c).unwrap()).map(|p| (p.seal().1, p)).collect();
    let ring = box_ring();
    let map: MapPins = pins(&ring, &named).unwrap();
    assert_eq!(map.pins.iter().map(|p| p.cell).collect::<Vec<_>>(), vec![WEST, EAST]);
    assert!(map.houses > 60);
    assert!(pins(&ring, &named[..1]).is_none(), "a piece is missing");
    // the server's rules, as they run on every side
    let frame = Frame { org: fm_testkit::org(), aktion: fm_testkit::aktion(), limits: Limits::default() };
    let admin: Caller = fm_testkit::admin();
    let (mut world, mut sheets) = (World::default(), BTreeMap::new());
    let mut clock = fm_domain::clock::ClockState { wall: 0, counter: 0, node: "srv".into() };
    let mut run = |world: &mut World, body: Body| handle(world, &mut sheets, &frame, &admin, &mut clock, fm_testkit::NOW, &body).unwrap().verdict;
    assert!(run(&mut world, fm_testkit::area("g", Art::Austeilen, None, None, ring.clone(), 0)).is_accepted());
    let verdict = run(&mut world, Body::MapPin { gebiet: fm_testkit::gebiet("g"), base_rev: 1, map: map.clone() });
    assert!(matches!(verdict, Verdict::Accepted { applied: 1, .. }), "{verdict:?}");
    assert_eq!(world.gebiet(&fm_testkit::gebiet("g")).unwrap().map.as_ref(), Some(&map));
}

#[test]
fn the_made_up_source_names_a_place_the_same_from_every_box() {
    // the piece of the west cell from its own answer, and from the answer for the east cell (whose margin reaches 160 m into the west)
    let own = derive(&made_up::for_cell(WEST), WEST).unwrap();
    let seen_from_east = derive(&made_up::for_cell(EAST), WEST).unwrap();
    assert!(!seen_from_east.houses.is_empty());
    for h in &seen_from_east.houses {
        let same = own.houses.iter().find(|o| o.key == h.key).unwrap_or_else(|| panic!("{} only in one answer", h.key));
        assert_eq!((same.at, &same.number, &same.addr), (h.at, &h.number, &h.addr));
    }
}

/// The edge takes a piece by its head alone (`{"v":1,`): every piece the engine makes must begin so, and what does not is not taken.
#[test]
fn every_piece_begins_with_its_head() {
    assert_eq!(HEAD, format!("{{\"v\":{FORMAT},").as_bytes(), "the head says the format");
    let south = CellId { x: 433, y: 2560 };
    for piece in [derive(&answer(), WEST).unwrap(), derive(&answer(), EAST).unwrap(), derive(&made_up::for_cell(south), south).unwrap()] {
        assert!(looks_like_piece(&piece.bytes()));
    }
    let empty = Piece { v: FORMAT, cell: WEST, engine: "e2e".into(), streets: Vec::new(), houses: Vec::new() };
    assert!(looks_like_piece(&empty.bytes()));
    for not in [&b""[..], b"{", b"{\"v\":2,", b"{\"v\":10,", b"{\"cell\":{},\"v\":1}", b" {\"v\":1,", b"[{\"v\":1,"] {
        assert!(!looks_like_piece(not), "{}", String::from_utf8_lossy(not));
    }
}
