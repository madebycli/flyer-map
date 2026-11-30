//! The rules of the field work, one scenario per kind of command: who may, what is refused and why, what is counted.
mod support;

use fm_domain::{
    note::{Flag, Pin, PinStatus},
    Art, Body, Counts, Event, Key, LaufId, LaufStatus, NoteId, NoteIn, Reason, Refused, Status, Verdict, Why,
};
use support::*;

fn forbidden(why: Why) -> Reason {
    Reason::Forbidden { why }
}
fn one(g: &str, n: usize, status: Status, wall: u64, node: &str) -> Body {
    marks(g, vec![mark(house(n), status, stamp(wall, node))])
}

#[test]
fn marking_needs_the_right_in_that_gebiet_and_who_may_not_see_it_learns_nothing() {
    let mut b = Bench::furnished();
    assert_eq!(b.ok(&anna(), one("a1", 1, Status::Completed, NOW, "anna")), (1, 0));
    assert_eq!(b.no(&anna(), one("a2", 1, Status::Completed, NOW, "anna")), forbidden(Why::OutOfScope), "a member of another Gruppe");
    assert_eq!(b.no(&viewer(), one("a1", 1, Status::Later, NOW + 1, "vera")), forbidden(Why::MissingCapability));
    assert_eq!(b.no(&stranger(), one("a1", 1, Status::Later, NOW + 1, "x")), forbidden(Why::OutOfScope), "runs another Aktion");
    assert_eq!(b.no(&helper("hugo"), one("a1", 1, Status::Later, NOW + 1, "h")), Reason::NotFound, "a Helper does not see the world of Austeilen");
    assert_eq!(b.no(&anna(), one("h1", 1, Status::Later, NOW + 1, "anna")), Reason::NotFound, "nor a Member that of Abholen");
    assert_eq!(b.no(&anna(), one("nope", 1, Status::Later, NOW + 1, "anna")), Reason::NotFound);
    assert_eq!(b.no(&anna(), marks("a1", vec![])), Reason::BadValue);
    let many = (0..501).map(|n| mark(house(n), Status::Completed, stamp(NOW, "anna"))).collect();
    assert_eq!(b.no(&anna(), marks("a1", many)), Reason::TooLarge { limit: 500 });
    assert_eq!(b.ok(&admin(), one("a2", 1, Status::Completed, NOW, "adm")), (1, 0), "the same house key in another Gebiet is another mark");
}

#[test]
fn each_edit_of_a_batch_is_judged_on_its_own_and_sending_it_again_changes_nothing() {
    let mut b = Bench::furnished();
    let batch = || {
        marks(
            "a1",
            vec![
                mark(house(1), Status::Completed, stamp(NOW + 1, "anna")),
                mark(house(1), Status::Later, stamp(NOW + 2, "anna")),
                mark(Key::new("x:1"), Status::Completed, stamp(NOW, "anna")),
                mark(house(2), Status::Completed, stamp(NOW + 11 * 60 * 1000, "anna")),
                mark(house(3), Status::Completed, stamp(NOW, "anna")),
            ],
        )
    };
    let first = b.run(&anna(), batch());
    let refused = vec![Refused { index: 2, reason: Reason::BadKey }, Refused { index: 3, reason: Reason::ClockSkew }];
    assert_eq!(first.verdict, Verdict::Accepted { applied: 2, stale: 1, refused: refused.clone(), orphans: None });
    let keys: Vec<_> = first.events.iter().map(|e| matches!(e, Event::MarkSet { key, .. } if *key == house(3))).collect();
    assert_eq!(keys, [true, false], "oldest stamp first: the order in the log is the order of the race");
    assert_eq!(b.sheet("a1").marks[&house(1)].status, Status::Later);
    let again = b.run(&anna(), batch());
    assert_eq!(again.verdict, Verdict::Accepted { applied: 0, stale: 3, refused, orphans: None });
    assert!(again.events.is_empty());
    assert_eq!(b.ok(&anna(), one("a1", 1, Status::Open, NOW, "old")), (0, 1), "an older edit loses whoever sends it");
    b.frame.limits.max_marks_per_gebiet = 3;
    assert_eq!(b.ok(&anna(), one("a1", 4, Status::Completed, NOW, "anna")), (1, 0));
    assert_eq!(b.no(&anna(), one("a1", 5, Status::Completed, NOW, "anna")), Reason::LimitReached { limit: 3 });
    assert_eq!(b.ok(&anna(), one("a1", 4, Status::Open, NOW + 5, "anna")), (1, 0), "a key that is held does not grow the Gebiet");
}

fn note(id: &str, key: Key, g: &str, text: &str, flag: Option<Flag>, wall: u64, deleted: bool) -> Body {
    Body::Note { note: NoteIn { id: NoteId::new(id), key, gebiet: gebiet(g), flag, text: text.into(), rev: stamp(wall, "anna"), deleted, pin: None } }
}

fn pin(id: &str, key: Key, title: &str, status: PinStatus, wall: u64) -> Body {
    let pin = Some(Pin { title: title.into(), status });
    Body::Note {
        note: NoteIn { id: NoteId::new(id), key, gebiet: gebiet("a1"), flag: None, text: " Hinterhof ".into(), rev: stamp(wall, "anna"), deleted: false, pin },
    }
}

#[test]
fn a_sonder_marker_sits_at_a_house_or_a_street_has_a_title_and_stays_one() {
    let mut b = Bench::furnished();
    assert_eq!(b.ok(&anna(), pin("p1", house(1), " Altpapier ", PinStatus::Open, NOW)), (1, 0));
    let held = &b.sheet("a1").notes[&NoteId::new("p1")];
    assert_eq!((held.pin.clone(), held.text.as_str()), (Some(Pin { title: "Altpapier".into(), status: PinStatus::Open }), "Hinterhof"));
    assert_eq!(b.ok(&anna(), pin("p1", house(1), "Altpapier", PinStatus::Collected, NOW + 1)), (1, 0), "its status is an edit");
    assert_eq!(b.sheet("a1").notes[&NoteId::new("p1")].pin.as_ref().map(|p| p.status), Some(PinStatus::Collected));
    assert_eq!(b.ok(&anna(), pin("p2", Key::segment("1"), "Kiste", PinStatus::Open, NOW)), (1, 0), "on a street piece too");
    assert_eq!(b.no(&anna(), pin("p3", Key::new("a:a1"), "Kiste", PinStatus::Open, NOW)), Reason::BadKey, "not on the whole Gebiet");
    assert_eq!(b.no(&anna(), pin("p3", house(1), " \t ", PinStatus::Open, NOW)), Reason::BadText, "a title is needed");
    assert_eq!(b.no(&anna(), note("p1", house(1), "a1", "nur Text", None, NOW + 2, false)), Reason::Exists, "a Sonder-Marker stays one");
    assert_eq!(b.no(&viewer(), pin("p4", house(1), "x", PinStatus::Open, NOW)), forbidden(Why::MissingCapability), "who only looks sets none");
    let mut gone = pin("p1", house(1), "Altpapier", PinStatus::Open, NOW + 3);
    if let Body::Note { note } = &mut gone {
        note.deleted = true;
    }
    assert_eq!(b.ok(&anna(), gone), (1, 0), "deleted as any note");
    assert!(b.sheet("a1").notes[&NoteId::new("p1")].pin.is_none());
}

#[test]
fn a_note_is_won_by_the_newest_stamp_and_deleting_is_an_edit() {
    let mut b = Bench::furnished();
    assert_eq!(b.ok(&anna(), note("n1", house(1), "a1", "  Hund im Hof ", None, NOW, false)), (1, 0));
    assert_eq!(b.sheet("a1").notes[&NoteId::new("n1")].text, "Hund im Hof");
    assert_eq!(b.ok(&anna(), note("n1", house(1), "a1", "Hund im Hof", None, NOW, false)), (0, 1));
    assert_eq!(b.ok(&anna(), note("n1", house(1), "a1", "older", None, NOW - 5, false)), (0, 1));
    assert_eq!(b.ok(&anna(), note("n1", house(1), "a1", "", Some(Flag::Locked), NOW + 5, false)), (1, 0), "a flag alone is a note");
    assert_eq!(b.no(&anna(), note("n1", house(2), "a1", "x", None, NOW + 9, false)), Reason::Exists, "the id belongs to a note on another key");
    assert_eq!(b.no(&anna(), note("n2", house(1), "a1", " \n ", None, NOW, false)), Reason::BadText);
    assert_eq!(b.no(&anna(), note("n2", Key::new("a:a2"), "a1", "x", None, NOW, false)), Reason::BadKey, "a note on a Gebiet is in that Gebiet");
    assert_eq!(b.ok(&anna(), note("n2", Key::new("a:a1"), "a1", "Schlüssel bei Nr. 3", None, NOW, false)), (1, 0));
    assert_eq!(b.no(&viewer(), note("n3", house(1), "a1", "x", None, NOW, false)), forbidden(Why::MissingCapability));
    assert_eq!(b.ok(&anna(), note("n1", house(1), "a1", "ignored", Some(Flag::Info), NOW + 9, true)), (1, 0));
    let gone = &b.sheet("a1").notes[&NoteId::new("n1")];
    assert!(gone.deleted && gone.text.is_empty() && gone.flag.is_none());
    assert_eq!(b.sheet("a1").counts(), Counts { marks: 0, notes: 1 });
}

#[test]
fn whoever_took_a_gebiet_over_works_in_it_until_it_is_given_back() {
    let mut b = Bench::furnished();
    let (hugo, heidi) = (helper("hugo"), helper("heidi"));
    let work = |who: &str, wall: u64| one("h1", 1, Status::Completed, wall, who);
    assert_eq!(b.no(&hugo, work("hugo", NOW)), forbidden(Why::MissingCapability), "looking is not working");
    assert_eq!(b.no(&hugo, Body::Collect { gebiet: gebiet("h") }), Reason::NotLeaf);
    assert_eq!(b.no(&hugo, Body::Collect { gebiet: gebiet("a1") }), Reason::NotFound);
    assert_eq!(b.no(&anna(), Body::Collect { gebiet: gebiet("h1") }), Reason::NotFound);
    assert_eq!(b.ok(&hugo, Body::Collect { gebiet: gebiet("h1") }), (1, 0));
    assert_eq!(b.no(&heidi, Body::Collect { gebiet: gebiet("h1") }), Reason::NotFree);
    assert_eq!(b.ok(&hugo, work("hugo", NOW)), (1, 0), "the right follows from holding the Gebiet; nothing was granted");
    assert_eq!(b.no(&heidi, work("heidi", NOW + 1)), forbidden(Why::MissingCapability));
    assert_eq!(b.no(&hugo, one("h2", 1, Status::Completed, NOW, "hugo")), forbidden(Why::MissingCapability), "only in the Gebiet taken");
    assert_eq!(b.no(&admin(), Body::GebietRemove { id: gebiet("h1"), base_rev: 1 }), Reason::InUse);
    assert_eq!(b.no(&heidi, Body::Release { gebiet: gebiet("h1") }), forbidden(Why::MissingCapability), "not hers to give back");
    assert_eq!(b.ok(&admin(), Body::Release { gebiet: gebiet("h1") }), (1, 0));
    assert_eq!(b.no(&hugo, work("hugo", NOW + 2)), forbidden(Why::MissingCapability), "given back: the right is gone with it");
    assert_eq!(b.no(&hugo, Body::Release { gebiet: gebiet("h1") }), Reason::NotCollected);
    assert_eq!(b.ok(&heidi, Body::Collect { gebiet: gebiet("h1") }), (1, 0));
    assert_eq!(b.ok(&heidi, Body::Release { gebiet: gebiet("h1") }), (1, 0));
}

#[test]
fn a_lauf_counts_the_houses_done_in_its_window_from_the_marks() {
    let mut b = Bench::furnished();
    let lauf = |b: &Bench| b.world.laeufe[&LaufId::new("l1")].clone();
    assert_eq!(b.no(&viewer(), run_start("l1", "a1")), forbidden(Why::MissingCapability));
    assert_eq!(b.ok(&lead(), run_start("l1", "a1")), (1, 0));
    assert_eq!(b.no(&lead(), run_start("l2", "a1")), Reason::RunActive);
    assert_eq!(b.no(&admin(), run_start("l1", "a2")), Reason::Exists);
    assert_eq!(b.no(&admin(), Body::GebietRemove { id: gebiet("a1"), base_rev: 1 }), Reason::InUse);
    b.now = NOW + 1_000;
    let done = b.run(&anna(), one("a1", 1, Status::Completed, NOW + 500, "anna"));
    assert!(matches!(done.events.as_slice(), [Event::MarkSet { .. }, Event::LaufSet { lauf }] if lauf.houses == 1 && lauf.rev == 2));
    b.ok(&anna(), one("a1", 2, Status::Completed, NOW - 10_000, "anna"));
    assert_eq!(lauf(&b).houses, 1, "done before the Lauf began");
    b.ok(&anna(), one("a1", 1, Status::Open, NOW + 800, "anna"));
    assert_eq!((lauf(&b).houses, lauf(&b).rev), (0, 3), "undone: counted again, not subtracted");
    b.ok(&anna(), one("a1", 1, Status::Completed, NOW + 900, "anna"));
    assert_eq!(b.ok(&lead(), Body::RunUpdate { id: LaufId::new("l1"), persons: Some(5), join: None }), (1, 0));
    assert_eq!(b.ok(&lead(), Body::RunUpdate { id: LaufId::new("l1"), persons: Some(5), join: None }), (0, 1));
    assert_eq!(b.no(&lead(), Body::RunUpdate { id: LaufId::new("l1"), persons: Some(1000), join: None }), Reason::BadValue);
    b.now = NOW + 5_000;
    assert_eq!(b.ok(&lead(), Body::RunEnd { id: LaufId::new("l1") }), (1, 0));
    assert_eq!((lauf(&b).status, lauf(&b).ended_at, lauf(&b).houses, lauf(&b).persons), (LaufStatus::Ended, Some(NOW + 5_000), 1, 5));
    assert_eq!(b.no(&lead(), Body::RunEnd { id: LaufId::new("l1") }), Reason::RunEnded);
    b.now = NOW + 60_000;
    b.ok(&anna(), one("a1", 3, Status::Completed, NOW + 2_000, "late"));
    assert_eq!((lauf(&b).houses, lauf(&b).status), (2, LaufStatus::Ended), "a phone that was offline: the edit was made within the window");
    b.ok(&anna(), one("a1", 4, Status::Completed, NOW + 30_000, "anna"));
    assert_eq!(lauf(&b).houses, 2, "made after the Lauf ended");
    assert_eq!(b.ok(&lead(), run_start("l2", "a1")), (1, 0), "the Gebiet is free for the next Lauf");
}

/// Going on with an ended Lauf (Plan 064 D1, "nachtragen"): within a day of its end, while no other runs in its Gebiet, by who may start one;
/// what was marked since its end counts with it.
#[test]
fn an_ended_lauf_is_gone_on_with_and_what_was_marked_since_counts() {
    let mut b = Bench::furnished();
    let lauf = |b: &Bench| b.world.laeufe[&LaufId::new("l1")].clone();
    let resume = || Body::RunResume { id: LaufId::new("l1") };
    b.ok(&lead(), run_start("l1", "a1"));
    assert_eq!(b.no(&lead(), resume()), Reason::RunActive, "it runs");
    b.now = NOW + 1_000;
    b.ok(&lead(), Body::RunEnd { id: LaufId::new("l1") });
    b.ok(&anna(), one("a1", 1, Status::Completed, NOW + 2_000, "anna"));
    assert_eq!(lauf(&b).houses, 0, "after its end: not counted");
    assert_eq!(b.no(&viewer(), resume()), forbidden(Why::MissingCapability));
    b.now = NOW + 3_000;
    assert_eq!(b.ok(&anna(), resume()), (1, 0), "a member may, as for starting");
    assert_eq!((lauf(&b).status, lauf(&b).ended_at, lauf(&b).houses), (LaufStatus::Active, None, 1), "runs again; what was marked counts");
    // another one in the Gebiet: the ended one waits
    b.ok(&lead(), Body::RunEnd { id: LaufId::new("l1") });
    b.ok(&lead(), run_start("l2", "a1"));
    assert_eq!(b.no(&lead(), resume()), Reason::RunActive, "another Lauf runs in the Gebiet");
    b.ok(&lead(), Body::RunEnd { id: LaufId::new("l2") });
    // too late: a day after its end
    b.now += fm_domain::judge::RESUME_WITHIN_MS + 1;
    assert_eq!(b.no(&lead(), resume()), Reason::RunEnded, "more than a day ago");
}

#[test]
fn a_clean_up_removes_what_was_agreed_to_and_it_stays_removed() {
    let mut b = Bench::furnished();
    for n in 1..=3 {
        b.ok(&anna(), one("a1", n, Status::Completed, NOW, "anna"));
    }
    // the clock of anna's phone runs five minutes ahead
    b.ok(&anna(), one("a1", 5, Status::Completed, NOW + 5 * 60 * 1000, "anna"));
    let clean = |keys: Option<Vec<Key>>, marks: u32| Body::Cleanup { gebiet: gebiet("a1"), keys, expect: Counts { marks, notes: 0 } };
    assert_eq!(b.no(&anna(), clean(Some(vec![house(1)]), 1)), forbidden(Why::MissingCapability));
    assert_eq!(b.no(&admin(), clean(None, 4)), Reason::NotDeleted);
    assert_eq!(b.no(&admin(), clean(Some(vec![house(1), house(5), house(9)]), 3)), Reason::ConfirmMismatch { marks: 2, notes: 0 });
    assert_eq!(b.ok(&admin(), clean(Some(vec![house(1), house(5), house(9)]), 2)), (2, 0));
    assert!(b.sheet("a1").marks[&house(5)].removed);
    assert_eq!(
        b.ok(&anna(), one("a1", 5, Status::Completed, NOW + 5 * 60 * 1000, "anna")),
        (0, 1),
        "the removal is later than what it removed, whatever the clocks say"
    );
    assert_eq!(b.ok(&anna(), one("a1", 1, Status::Later, NOW + 1, "anna")), (1, 0), "an edit made after the clean-up counts again");
    assert_eq!(b.ok(&admin(), clean(Some(vec![house(9)]), 0)), (0, 1), "nothing there, nothing to do");
    let rev = b.rev("a1");
    let removed = b.run(&admin(), Body::GebietRemove { id: gebiet("a1"), base_rev: rev });
    assert_eq!(removed.verdict, Verdict::Accepted { applied: 1, stale: 0, refused: vec![], orphans: Some(Counts { marks: 3, notes: 0 }) });
    assert_eq!(b.no(&anna(), one("a1", 7, Status::Completed, NOW, "anna")), Reason::Deleted);
    assert_eq!(b.ok(&admin(), clean(None, 3)), (3, 0));
    assert_eq!(b.sheet("a1").counts(), Counts::default());
}

#[test]
fn marks_handed_to_another_gebiet_keep_their_stamp_and_author() {
    let mut b = Bench::furnished();
    b.ok(&admin(), area("a3", Art::Austeilen, Some("nord"), None, square(2, 0), 0));
    b.ok(&anna(), one("a1", 3, Status::Completed, NOW + 100, "anna"));
    b.ok(
        &anna(),
        Body::Note {
            note: NoteIn {
                id: NoteId::new("n1"),
                key: house(3),
                gebiet: gebiet("a1"),
                flag: None,
                text: "Klingel".into(),
                rev: stamp(NOW, "anna"),
                deleted: false,
                pin: None,
            },
        },
    );
    b.ok(&lead(), run_start("l1", "a3"));
    let hand = |from: &str, to: &str| Body::Move { from: gebiet(from), to: gebiet(to), keys: vec![house(3), house(9)] };
    assert_eq!(b.no(&anna(), hand("a1", "a3")), forbidden(Why::MissingCapability));
    assert_eq!(b.no(&admin(), hand("a1", "h1")), Reason::WrongArt);
    assert_eq!(b.no(&admin(), hand("a1", "a1")), Reason::BadValue);
    assert_eq!(b.ok(&admin(), hand("a1", "a3")), (2, 1), "the mark and the note on it; nothing was on the other key");
    let arrived = &b.sheet("a3").marks[&house(3)];
    assert_eq!((arrived.by.as_str(), &arrived.op, arrived.status), ("anna", &stamp(NOW + 100, "anna"), Status::Completed));
    assert_eq!(b.sheet("a3").notes[&NoteId::new("n1")].gebiet, gebiet("a3"));
    assert_eq!(b.sheet("a1").counts(), Counts::default());
    assert_eq!(b.world.laeufe[&LaufId::new("l1")].houses, 1, "the Lauf of the new Gebiet counts what arrived (it was done within its window)");
    assert_eq!(b.ok(&admin(), hand("a1", "a3")), (0, 2), "again: nothing left to hand over");
}

/// Who may be in a Lauf (and tell the others so while marking): whoever may mark in its Gebiet, while it is under way; a closed one is its
/// opener's alone (Plan 064 N5). The server asks before it tells the others, a device before it offers "Mitmachen".
#[test]
fn who_may_be_in_a_lauf() {
    use fm_domain::{judge::may_join, Ctx, Join};
    let mut b = Bench::furnished();
    b.ok(&lead(), run_start("l1", "a1"));
    let may = |b: &Bench, who: &fm_domain::Caller, id: &str| {
        may_join(&b.world, &Ctx::new(&b.frame.org, &b.frame.aktion, who, &b.world, b.now, &b.frame.limits), &LaufId::new(id))
    };
    assert_eq!(may(&b, &anna(), "l1"), Ok(()), "a member of the Gruppe");
    assert_eq!(may(&b, &lead(), "l1"), Ok(()));
    assert_eq!(may(&b, &ben(), "l1"), Err(forbidden(Why::OutOfScope)), "a member of another Gruppe");
    assert_eq!(may(&b, &viewer(), "l1"), Err(forbidden(Why::MissingCapability)), "who only looks is not out");
    assert_eq!(may(&b, &anna(), "l9"), Err(Reason::NotFound));
    // closed: the opener's alone
    b.ok(&lead(), Body::RunUpdate { id: LaufId::new("l1"), persons: None, join: Some(Join::Closed) });
    assert_eq!(may(&b, &anna(), "l1"), Err(forbidden(Why::NoGrant)));
    assert_eq!(may(&b, &lead(), "l1"), Ok(()));
    // ended: nobody
    b.ok(&lead(), Body::RunEnd { id: LaufId::new("l1") });
    assert_eq!(may(&b, &lead(), "l1"), Err(Reason::RunEnded));
}

/// A Lauf is the work of the group: its members start one in their own Gebiet, not in another Gruppe's (owner, 2026-11-29).
#[test]
fn a_member_starts_a_lauf_in_the_own_gruppe_only() {
    let mut b = Bench::furnished();
    assert_eq!(b.ok(&anna(), run_start("l1", "a1")), (1, 0));
    assert_eq!(b.no(&anna(), run_start("l2", "a2")), forbidden(Why::OutOfScope));
    assert_eq!(b.ok(&ben(), run_start("l2", "a2")), (1, 0));
}
