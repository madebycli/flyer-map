//! The field and the questions of the tools, on the made-up town.
mod support;

use fm_field::{geo::Frame, Field, Index};
use support::town;

fn block_field() -> Field {
    town::within(&town::blocks(0, 0, 2, 2))
}

#[test]
fn a_gebiet_holds_the_houses_inside_it_and_the_streets_inside_it() {
    let field = block_field();
    // 2 x 2 blocks, pulled in: per block 3 houses north of the lower street, 3 south of the upper one, 1 east of the left, 1 west of the right
    assert_eq!(field.houses.len(), 4 * 8);
    assert!(field.houses.iter().all(|h| h.street.is_some_and(|s| (s as usize) < field.streets.len())));
    // every piece belongs: a house of the Gebiet stands on it, or it lies inside (a crossing, which a Strecke runs over)
    let used: std::collections::BTreeSet<u32> = field.houses.iter().filter_map(|h| h.street).collect();
    let ring = town::blocks(0, 0, 2, 2);
    assert!(field.streets.iter().enumerate().all(|(i, s)| {
        let (a, b) = (s.line[0], s.line[s.line.len() - 1]);
        used.contains(&(i as u32)) || fm_field::geo::contains(&ring, [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0])
    }));
    assert!(field.houses.iter().all(|h| h.key.is_wire_valid()));
    assert!(field.streets.iter().all(|s| s.key.is_wire_valid()));
}

#[test]
fn the_town_is_the_same_from_every_side() {
    let (a, b) = (town::within(&town::blocks(0, 0, 3, 2)), town::within(&town::blocks(1, 0, 3, 2)));
    let shared = |f: &Field| -> Vec<(String, String, [f64; 2])> {
        let mut v: Vec<_> = f
            .houses
            .iter()
            .filter(|h| h.key.as_str().starts_with("h:t1.") || h.key.as_str().starts_with("h:t2."))
            .map(|h| (h.key.to_string(), f.address(h), h.at))
            .collect();
        v.sort_by(|x, y| x.0.cmp(&y.0));
        v
    };
    let (sa, sb) = (shared(&a), shared(&b));
    assert!(!sa.is_empty());
    let both: Vec<_> = sa.iter().filter(|x| sb.contains(x)).collect();
    let keys_b: Vec<&String> = sb.iter().map(|x| &x.0).collect();
    assert_eq!(both.len(), sa.iter().filter(|x| keys_b.contains(&&x.0)).count(), "a house in both has the same address and place in both");
    assert!(both.len() >= 16);
    let mut keys: Vec<String> = a.houses.iter().map(|h| h.key.to_string()).collect();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), a.houses.len(), "no key twice");
}

#[test]
fn a_tap_finds_the_nearest_house_within_reach() {
    let field = block_field();
    let index = Index::new(&field);
    let frame = Frame::at(field.houses[5].at);
    assert_eq!(index.house_at(field.houses[5].at, 10.0), Some(5));
    assert_eq!(index.house_at(frame.lnglat([6.0, 0.0]), 10.0), Some(5));
    assert_eq!(index.house_at(frame.lnglat([0.0, 14.0]), 10.0), None, "out of reach");
    // far away from everything
    assert_eq!(index.house_at([14.0, 52.0], 30.0), None);
    let street = index.street_at(field.streets[0].line[0], 8.0).expect("a street at its own end");
    assert!(field.streets[street as usize].line.contains(&field.streets[0].line[0]));
}

#[test]
fn a_stroke_takes_the_houses_it_passes_in_order_and_once() {
    let field = block_field();
    let index = Index::new(&field);
    // along the north side of the lowest street, from west to east
    let row: Vec<u32> = (0..field.houses.len() as u32)
        .filter(|i| field.houses[*i as usize].key.as_str().ends_with("n") && field.houses[*i as usize].key.as_str().contains(".0e"))
        .collect();
    assert_eq!(row.len(), 6);
    let (first, last) = (field.houses[row[0] as usize].at, field.houses[row[5] as usize].at);
    let (west, east) = if first[0] < last[0] { (first, last) } else { (last, first) };
    let got = index.houses_along(&[west, east, west], 8.0);
    assert_eq!(got.len(), 6, "each house once although the stroke comes back");
    let xs: Vec<f64> = got.iter().map(|i| field.houses[*i as usize].at[0]).collect();
    assert!(xs.windows(2).all(|w| w[0] < w[1]), "in the order of the stroke");
    assert!(index.houses_along(&[], 8.0).is_empty());
    assert_eq!(index.houses_along(&[west], 8.0).len(), 1);
}

#[test]
fn a_loop_takes_what_is_inside() {
    let field = block_field();
    let index = Index::new(&field);
    assert_eq!(index.houses_in(&town::blocks(0, 0, 1, 1)).len(), 8);
    assert_eq!(index.houses_in(&town::blocks(0, 0, 2, 2)).len(), field.houses.len());
    assert!(index.houses_in(&town::blocks(5, 5, 1, 1)).is_empty());
    assert!(index.houses_in(&[[13.0, 51.2], [13.1, 51.2]]).is_empty(), "two points are no loop");
}

#[test]
fn a_walk_takes_the_houses_of_the_street_between_two_of_them() {
    let field = town::within(&town::blocks(0, 0, 3, 1));
    let index = Index::new(&field);
    let on_row: Vec<u32> = (0..field.houses.len() as u32)
        .filter(|i| field.houses[*i as usize].key.as_str().contains(".0e") && field.houses[*i as usize].key.as_str().ends_with('n'))
        .collect();
    assert_eq!(on_row.len(), 9);
    let mut by_x = on_row.clone();
    by_x.sort_by(|a, b| field.houses[*a as usize].at[0].partial_cmp(&field.houses[*b as usize].at[0]).unwrap());
    let walk = index.between(&field, by_x[1], by_x[6]);
    assert_eq!(walk, by_x[1..=6].to_vec());
    let back = index.between(&field, by_x[6], by_x[1]);
    assert_eq!(back, by_x[1..=6].iter().rev().copied().collect::<Vec<_>>());
    assert_eq!(index.between(&field, by_x[2], by_x[2]), vec![by_x[2]]);
    // houses on different streets: only the two
    let street_name = |i: u32| field.houses[i as usize].street.map(|s| field.streets[s as usize].name.clone()).unwrap_or_default();
    let other = (0..field.houses.len() as u32).find(|i| street_name(*i) != street_name(by_x[0])).unwrap();
    assert_eq!(index.between(&field, by_x[0], other), vec![by_x[0], other]);
}

#[test]
fn a_house_without_a_street_keeps_its_own_address_and_a_walk_from_it_takes_only_the_two() {
    let mut field = block_field();
    field.houses[0].street = None;
    field.houses[0].addr = Some("Am Wäldchen".into());
    field.houses[0].number = "3b".into();
    assert_eq!(field.address(&field.houses[0]), "Am Wäldchen 3b");
    field.houses[1].street = None;
    field.houses[1].number = String::new();
    assert_eq!(field.address(&field.houses[1]), "Haus ohne Adresse");
    let index = Index::new(&field);
    assert_eq!(index.between(&field, 0, 5), vec![0, 5]);
    let part = field.within(&town::blocks(0, 0, 2, 2));
    assert_eq!(part.houses.len(), field.houses.len(), "it stays in the Gebiet");
    assert_eq!(part.houses[0].street, None);
}

/// Strecke (Plan 064, as in v5): the pieces between tapped pieces along the streets, through every tapped piece in order, each piece once.
#[test]
fn a_strecke_runs_along_the_streets_through_the_tapped_pieces() {
    let field = town::around(13.0, 51.2, 13.008, 51.204);
    let index = Index::new(&field);
    let at = |key: &str| field.streets.iter().position(|s| s.key.as_str() == format!("s:{key}")).unwrap_or_else(|| panic!("no piece {key}")) as u32;
    let keys = |route: Vec<u32>| route.into_iter().map(|i| field.streets[i as usize].key.as_str().trim_start_matches("s:").to_string()).collect::<Vec<_>>();
    // along one street: the three pieces in a row
    assert_eq!(keys(index.route(&[at("t0.0e"), at("t2.0e")]).expect("connected")), ["t0.0e", "t1.0e", "t2.0e"]);
    // round a corner: east along j = 0, then north along i = 3
    let corner = keys(index.route(&[at("t0.0e"), at("t3.1n")]).expect("connected"));
    assert_eq!(corner.first().map(String::as_str), Some("t0.0e"));
    assert_eq!(corner.last().map(String::as_str), Some("t3.1n"));
    assert_eq!(corner.len(), 5, "the shortest way: three pieces east, two north ({corner:?})");
    // through a third tapped piece, and back: no piece twice
    let back = index.route(&[at("t0.0e"), at("t2.0e"), at("t0.0e")]).expect("connected");
    assert_eq!(back.len(), 3);
    // how long the way is: the three pieces of one street together, each as long as its line
    let three = index.route(&[at("t0.0e"), at("t2.0e")]).expect("connected");
    let one = index.length_m(&[at("t0.0e")]);
    assert!(one > 10.0, "a piece has a length ({one})");
    assert!((index.length_m(&three) - one - index.length_m(&[at("t1.0e")]) - index.length_m(&[at("t2.0e")])).abs() < 1e-6);
    // one tapped piece is just that piece; a piece that is not there is no way
    assert_eq!(keys(index.route(&[at("t1.1e")]).expect("one piece")), ["t1.1e"]);
    assert!(index.route(&[at("t0.0e"), 9999]).is_none());
}

/// Pieces that do not meet are not a way.
#[test]
fn pieces_that_do_not_meet_are_no_strecke() {
    let mut field = town::around(13.0, 51.2, 13.002, 51.201);
    let far = fm_field::Street { key: fm_domain::Key::segment("far"), name: "Weit".into(), line: vec![[13.1, 51.3], [13.101, 51.3]], path: false };
    field.streets.push(far);
    let index = Index::new(&field);
    assert!(index.route(&[0, (field.streets.len() - 1) as u32]).is_none());
}

/// A piece without houses (a crossing) that lies inside the Gebiet belongs to it, one outside does not: a Strecke runs over crossings
/// (found in the try-out: every Strecke round a corner was "not connected").
#[test]
fn a_crossing_inside_the_gebiet_belongs_to_it() {
    let street = |key: &str, line: Vec<[f64; 2]>| fm_field::Street { key: fm_domain::Key::segment(key), name: "Weg".into(), line, path: false };
    let all = Field {
        streets: vec![street("in", vec![[13.0005, 51.2005], [13.0006, 51.2005]]), street("out", vec![[13.01, 51.21], [13.0101, 51.21]])],
        houses: Vec::new(),
    };
    let ring = vec![[13.0, 51.2], [13.001, 51.2], [13.001, 51.201], [13.0, 51.201], [13.0, 51.2]];
    let part = all.within(&ring);
    assert_eq!(part.streets.iter().map(|s| s.key.as_str()).collect::<Vec<_>>(), ["s:in"]);
}

/// Two pieces whose ends are a hair apart, on either side of where 10 cm cells meet, still meet (found in the try-out: a Strecke
/// was "not connected" along one street).
#[test]
fn ends_a_hair_apart_still_meet() {
    let mut field = fm_field::Field { streets: Vec::new(), houses: Vec::new() };
    let street = |key: &str, line: Vec<[f64; 2]>| fm_field::Street { key: fm_domain::Key::segment(key), name: "Weg".into(), line, path: false };
    // 1e-7 degrees of longitude is under a centimetre; 13.0000007 lies close to a cell's edge in most frames: try a few
    for n in 0..20u32 {
        let x = 13.0 + 0.0000131 * f64::from(n);
        field.streets = vec![street("a", vec![[12.999, 51.2], [x, 51.2]]), street("b", vec![[x + 1e-8, 51.2], [13.001, 51.2]])];
        let index = Index::new(&field);
        assert_eq!(index.route(&[0, 1]), Some(vec![0, 1]), "ends at {x} and a hair beyond meet");
    }
}

/// The street between two crossings comes as pieces of ten metres (`<street>~<n>`); a tap takes all of them, in order (v5), and a street
/// without a house along it is "bare" (left out with "Nur Straßen mit Häusern").
#[test]
fn a_street_is_all_its_pieces_and_bare_without_houses() {
    let street =
        |key: &str, x: f64| fm_field::Street { key: fm_domain::Key::segment(key), name: "Weg".into(), line: vec![[x, 51.2], [x + 0.0001, 51.2]], path: false };
    let house =
        fm_field::House { key: fm_domain::Key::house("h1"), at: [13.00015, 51.20005], ring: Vec::new(), street: Some(2), number: "1".into(), addr: None };
    // out of order on purpose: the pieces come in the order of the field, the street is in the order of its pieces
    let field = Field { streets: vec![street("a~2", 13.0002), street("a~0", 13.0), street("a~1", 13.0001), street("b", 13.001)], houses: vec![house] };
    let index = Index::new(&field);
    let keys = |v: &[u32]| v.iter().map(|i| field.streets[*i as usize].key.as_str().to_string()).collect::<Vec<_>>();
    assert_eq!(keys(index.whole_street(0)), ["s:a~0", "s:a~1", "s:a~2"]);
    assert_eq!(keys(index.whole_street(1)), keys(index.whole_street(2)));
    assert_eq!(keys(index.whole_street(3)), ["s:b"]);
    assert!(!index.bare(0), "a house stands along a~1");
    assert!(index.bare(3));
    // a stroke along the first two pieces of a, not near b; a loop round b
    let along = index.streets_along(&[[13.00002, 51.20001], [13.00012, 51.20001]], 5.0);
    assert_eq!(keys(&along), ["s:a~0", "s:a~1"]);
    let ring = vec![[13.0009, 51.1999], [13.0012, 51.1999], [13.0012, 51.2001], [13.0009, 51.2001], [13.0009, 51.1999]];
    assert_eq!(keys(&index.streets_in(&ring)), ["s:b"]);
    // a triangle whose box holds the middle of b, but not the triangle itself
    let slant = vec![[13.0009, 51.1999], [13.0013, 51.2009], [13.0009, 51.2009], [13.0009, 51.1999]];
    assert!(index.streets_in(&slant).is_empty());
}
