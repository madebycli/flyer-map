//! Pinning the map of a Gebiet: who may, which pieces, and that a new outline lets go of the old map.
mod support;

use fm_domain::{
    map::{cells_of, CellId, MapPins, Pin},
    Art, Body, Reason, Why,
};
use support::*;

fn name(n: u8) -> String {
    format!("{:02x}", n).repeat(32)
}

/// The pins `g` needs, each named after its position.
fn pins_for(b: &Bench, g: &str) -> MapPins {
    let ring = b.world.gebiet(&gebiet(g)).unwrap().ring.clone();
    let pins = cells_of(&ring).unwrap().into_iter().enumerate().map(|(i, cell)| Pin { cell, name: name(i as u8) }).collect();
    MapPins { pins, engine: "v5.6".into(), houses: 120 }
}

fn pin(b: &Bench, g: &str, map: MapPins) -> Body {
    Body::MapPin { gebiet: gebiet(g), base_rev: b.rev(g), map }
}

#[test]
fn who_may_draw_a_gebiet_pins_its_map_and_nobody_else() {
    let mut b = Bench::furnished();
    let map = pins_for(&b, "a1");
    assert!(!map.pins.is_empty());
    assert_eq!(b.no(&anna(), pin(&b, "a1", map.clone())), Reason::Forbidden { why: Why::MissingCapability }, "a Member marks, it does not draw");
    assert_eq!(b.no(&viewer(), pin(&b, "a1", map.clone())), Reason::Forbidden { why: Why::MissingCapability });
    assert_eq!(b.no(&lead(), pin(&b, "a2", pins_for(&b, "a2"))), Reason::Forbidden { why: Why::OutOfScope }, "the Lead of another Gruppe");
    let before = b.rev("a1");
    assert_eq!(b.ok(&lead(), pin(&b, "a1", map.clone())), (1, 0));
    assert_eq!(b.rev("a1"), before + 1);
    assert_eq!(b.world.gebiet(&gebiet("a1")).unwrap().map.as_ref(), Some(&map));
    assert_eq!(b.ok(&lead(), pin(&b, "a1", map)), (0, 1), "the same map again changes nothing (counted as stale)");
}

#[test]
fn exactly_the_cells_the_outline_needs_with_real_names() {
    let mut b = Bench::furnished();
    let good = pins_for(&b, "a1");
    let mut missing = good.clone();
    missing.pins.pop();
    let mut foreign = good.clone();
    foreign.pins[0].cell = CellId { x: 0, y: 0 };
    let mut twice = good.clone();
    twice.pins.push(good.pins[0].clone());
    let mut badname = good.clone();
    badname.pins[0].name = "nicht-hex".into();
    let mut noengine = good.clone();
    noengine.engine.clear();
    for (what, map) in [("missing", missing), ("foreign", foreign), ("twice", twice), ("bad name", badname), ("no engine", noengine)] {
        assert_eq!(b.no(&admin(), pin(&b, "a1", map)), Reason::BadValue, "{what}");
    }
    let stale = Body::MapPin { gebiet: gebiet("a1"), base_rev: b.rev("a1") + 7, map: good.clone() };
    assert_eq!(b.no(&admin(), stale), Reason::RevMismatch { current: b.rev("a1") });
    assert_eq!(b.no(&admin(), Body::MapPin { gebiet: gebiet("nope"), base_rev: 1, map: good }), Reason::NotFound);
}

#[test]
fn a_new_outline_lets_go_of_the_map_and_a_new_name_keeps_it() {
    let mut b = Bench::furnished();
    let map = pins_for(&b, "a1");
    b.ok(&admin(), pin(&b, "a1", map.clone()));
    let g = b.world.gebiet(&gebiet("a1")).unwrap().clone();
    let renamed = area("a1", Art::Austeilen, Some("nord"), None, g.ring.clone(), g.rev);
    let renamed = match renamed {
        Body::Gebiet { mut gebiet } => {
            gebiet.name = "Neu".into();
            Body::Gebiet { gebiet }
        }
        other => other,
    };
    b.ok(&admin(), renamed);
    assert_eq!(b.world.gebiet(&gebiet("a1")).unwrap().map.as_ref(), Some(&map), "same outline, same houses");
    let smaller = inner(0, 0, 0);
    b.ok(&admin(), area("a1", Art::Austeilen, Some("nord"), None, smaller, b.rev("a1")));
    assert_eq!(b.world.gebiet(&gebiet("a1")).unwrap().map, None, "another outline holds other houses");
}
