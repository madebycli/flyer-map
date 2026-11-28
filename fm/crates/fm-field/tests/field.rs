//! The field and the questions of the tools, on the made-up town.
mod support;

use fm_field::{geo::Frame, Field, Index};
use support::town;

fn block_field() -> Field {
    town::within(&town::blocks(0, 0, 2, 2))
}

#[test]
fn a_gebiet_holds_the_houses_inside_it_and_only_their_streets() {
    let field = block_field();
    // 2 x 2 blocks, pulled in: per block 3 houses north of the lower street, 3 south of the upper one, 1 east of the left, 1 west of the right
    assert_eq!(field.houses.len(), 4 * 8);
    assert!(field.houses.iter().all(|h| h.street.is_some_and(|s| (s as usize) < field.streets.len())));
    let used: std::collections::BTreeSet<u32> = field.houses.iter().filter_map(|h| h.street).collect();
    assert_eq!(used.len(), field.streets.len(), "no street piece without a house of this Gebiet");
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
