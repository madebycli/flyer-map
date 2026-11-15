//! The rules of the world, one scenario per kind of command: Gruppen and Gebiete, who may shape them, and what geometry allows.
mod support;

use fm_domain::{Art, Body, GruppeIn, Reason, RingFault, Verdict, Why};
use support::*;

fn forbidden(why: Why) -> Reason {
    Reason::Forbidden { why }
}
fn group(id: &str, name: &str, color: u8, base_rev: u64) -> Body {
    Body::Gruppe { gruppe: GruppeIn { id: gruppe(id), name: name.into(), color, base_rev } }
}

#[test]
fn gruppen_are_made_by_the_aktion_and_changed_by_their_lead() {
    let mut b = Bench::furnished();
    assert_eq!(b.no(&lead(), group("ost", "Ost", 2, 0)), forbidden(Why::OutOfScope), "a Lead leads a Gruppe, not the Aktion");
    assert_eq!(b.ok(&admin(), group("ost", "Ost", 2, 0)), (1, 0));
    assert_eq!(b.no(&admin(), group("ost", "Ost", 2, 0)), Reason::Exists);
    assert_eq!(b.ok(&lead(), group("nord", "Norden", 4, 1)), (1, 0));
    assert_eq!(b.no(&lead(), group("nord", "Hoher Norden", 4, 1)), Reason::RevMismatch { current: 2 });
    assert_eq!(b.ok(&lead(), group("nord", " Norden ", 4, 2)), (0, 1), "the same again is nothing");
    assert_eq!(b.no(&lead(), group("sued", "Meins", 4, 1)), forbidden(Why::OutOfScope));
    assert_eq!(b.no(&admin(), group("west", "West", 32, 0)), Reason::BadValue);
    assert_eq!(b.no(&admin(), group("west", "   ", 1, 0)), Reason::BadName);
    assert_eq!(b.no(&admin(), group("we st", "West", 1, 0)), Reason::BadId);
    assert_eq!(b.no(&admin(), Body::GruppeRemove { id: gruppe("nord"), base_rev: 2 }), Reason::HasChildren);
    assert_eq!(b.no(&lead(), Body::GruppeRemove { id: gruppe("ost"), base_rev: 1 }), forbidden(Why::OutOfScope));
    assert_eq!(b.ok(&admin(), Body::GruppeRemove { id: gruppe("ost"), base_rev: 1 }), (1, 0));
    assert_eq!(b.no(&admin(), group("ost", "Ost", 2, 0)), Reason::Exists, "the id of a deleted Gruppe is never used again");
    assert_eq!(b.no(&admin(), group("ost", "Ost", 2, 2)), Reason::Deleted);
    assert_eq!(b.no(&admin(), area("a9", Art::Austeilen, Some("ost"), None, square(5, 5), 0)), Reason::BadParent, "no Gebiet for a deleted Gruppe");
    b.frame.limits.max_gruppen = 2;
    assert_eq!(b.no(&admin(), group("west", "West", 1, 0)), Reason::LimitReached { limit: 2 });
}

#[test]
fn a_gebiet_is_drawn_where_one_may_draw_and_where_nothing_of_its_world_lies() {
    let mut b = Bench::furnished();
    let aust = |id: &str, group: Option<&str>, ring, rev| area(id, Art::Austeilen, group, None, ring, rev);
    assert_eq!(b.ok(&lead(), aust("a3", Some("nord"), square(2, 0), 0)), (1, 0));
    assert_eq!(b.no(&lead(), aust("a4", Some("sued"), square(3, 0), 0)), forbidden(Why::OutOfScope));
    assert_eq!(b.no(&lead(), aust("a4", None, square(3, 0), 0)), forbidden(Why::OutOfScope), "a Gebiet of no Gruppe is the Admin's");
    assert_eq!(b.no(&anna(), aust("a4", Some("nord"), square(3, 0), 0)), forbidden(Why::MissingCapability));
    assert_eq!(b.no(&admin(), aust("a3", Some("nord"), square(3, 0), 0)), Reason::Exists);
    let mut over = square(0, 0);
    over.iter_mut().for_each(|p| p[0] += 0.005);
    assert_eq!(b.no(&admin(), aust("a4", Some("sued"), over.clone(), 0)), Reason::Overlaps { with: Some(gebiet("a1")) });
    assert_eq!(b.ok(&admin(), area("hx", Art::Abholen, None, None, over, 0)), (1, 0), "Abholen is another world: it may lie over Austeilen");
    assert_eq!(b.no(&admin(), aust("a4", Some("nix"), square(3, 0), 0)), Reason::BadParent);
    assert_eq!(b.no(&admin(), area("a4", Art::Abholen, Some("nord"), None, square(3, 0), 0)), Reason::WrongArt, "only Austeilen has a Gruppe");
    assert_eq!(b.no(&admin(), area("a4", Art::Austeilen, None, Some("h"), inner(0, 2, 2), 0)), Reason::WrongArt, "only Abholen has a main area");
    let fault = |fault| Reason::BadRing { fault };
    assert_eq!(b.no(&admin(), aust("a4", None, vec![[13.5, 51.5], [13.6, 51.5]], 0)), fault(RingFault::TooFewPoints));
    assert_eq!(b.no(&admin(), aust("a4", None, vec![[13.5, 51.5], [13.51, 51.51], [13.51, 51.5], [13.5, 51.51]], 0)), fault(RingFault::SelfCrossing));
    assert_eq!(b.no(&admin(), aust("a4", None, vec![[13.5, 51.5], [13.50001, 51.5], [13.50001, 51.50001], [13.5, 51.50001]], 0)), fault(RingFault::TooSmall));
    b.frame.limits.max_gebiete = 7;
    assert_eq!(b.no(&admin(), aust("a4", None, square(3, 0), 0)), Reason::LimitReached { limit: 7 });
}

#[test]
fn sub_areas_lie_inside_their_main_area_and_stay_there() {
    let mut b = Bench::furnished();
    let sub = |id: &str, parent: &str, ring, rev| area(id, Art::Abholen, None, Some(parent), ring, rev);
    assert_eq!(b.ok(&admin(), sub("h3", "h", inner(0, 2, 2), 0)), (1, 0));
    assert_eq!(b.no(&admin(), sub("h4", "h", inner(1, 2, 0), 0)), Reason::OutsideParent);
    assert_eq!(b.no(&admin(), sub("h4", "h", inner(0, 2, 0), 0)), Reason::Overlaps { with: Some(gebiet("h1")) }, "siblings do not overlap");
    assert_eq!(b.no(&admin(), sub("h4", "h1", inner(0, 2, 0), 0)), Reason::BadParent, "a sub-area has no sub-areas");
    assert_eq!(b.no(&admin(), sub("h4", "a1", inner(0, 0, 0), 0)), Reason::BadParent);
    assert_eq!(b.no(&admin(), area("h", Art::Abholen, None, None, inner(0, 2, 3), 1)), Reason::OutsideParent, "the main area must keep its sub-areas");
    assert_eq!(b.no(&admin(), Body::GebietRemove { id: gebiet("h"), base_rev: 1 }), Reason::HasChildren);
    assert_eq!(b.no(&admin(), area("h1", Art::Abholen, None, None, inner(0, 2, 0), 1)), Reason::BadParent, "the main area of a Gebiet never changes");
    assert_eq!(b.no(&admin(), area("h1", Art::Austeilen, None, Some("h"), inner(0, 2, 0), 1)), Reason::WrongArt, "nor its world");
    assert_eq!(b.ok(&admin(), sub("h1", "h", inner(0, 2, 3), 1)), (1, 0), "moved to a free corner");
    b.ok(&helper("hugo"), Body::Collect { gebiet: gebiet("h2") });
    assert_eq!(b.ok(&admin(), sub("h4", "h", inner(0, 2, 0), 0)), (1, 0), "a sibling was taken over, the main area was not");
}

#[test]
fn changing_a_gebiet_needs_its_revision_and_giving_it_away_the_right_in_both_gruppen() {
    let mut b = Bench::furnished();
    let edit = |group: &str, name: &str, rev| Body::Gebiet {
        gebiet: fm_domain::GebietIn {
            id: gebiet("a1"),
            art: Art::Austeilen,
            gruppe: Some(gruppe(group)),
            parent: None,
            name: name.into(),
            ring: square(0, 0),
            base_rev: rev,
        },
    };
    assert_eq!(b.ok(&lead(), edit("nord", "Altstadt", 1)), (1, 0));
    assert_eq!(b.no(&lead(), edit("nord", "Neustadt", 1)), Reason::RevMismatch { current: 2 });
    assert_eq!(b.ok(&lead(), edit("nord", "Altstadt", 2)), (0, 1));
    assert_eq!(b.no(&lead(), edit("sued", "Altstadt", 2)), forbidden(Why::OutOfScope), "to give a Gebiet away one must be able to draw in both");
    let moved = b.run(&admin(), edit("sued", "Altstadt", 2));
    assert!(moved.rights_moved && matches!(moved.verdict, Verdict::Accepted { applied: 1, .. }));
    assert!(!b.run(&admin(), edit("sued", "Altstadt Süd", 3)).rights_moved);
    assert_eq!(b.no(&lead(), edit("nord", "zurück", 4)), forbidden(Why::OutOfScope), "it is no longer the Lead's to change");
    assert_eq!(b.ok(&admin(), Body::GebietRemove { id: gebiet("a1"), base_rev: 4 }), (1, 0));
    assert_eq!(b.no(&admin(), edit("sued", "x", 5)), Reason::Deleted);
    assert_eq!(b.no(&admin(), area("a1", Art::Austeilen, None, None, square(7, 7), 0)), Reason::Exists);
    assert_eq!(b.ok(&admin(), area("a1b", Art::Austeilen, Some("nord"), None, square(0, 0), 0)), (1, 0), "the place of a deleted Gebiet is free");
}
