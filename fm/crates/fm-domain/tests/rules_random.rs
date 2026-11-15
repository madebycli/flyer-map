//! Random people sending random commands (fixed seeds). After every command the state must still make sense, a refused command must have changed
//! nothing, and in the end the events alone, applied to an empty state, must give the same state: the log is the state.
mod support;

use fm_domain::{apply_event, Art, Counts, GebietId, Key, LaufStatus, Sheet, Status, Verdict, World};
use std::collections::{BTreeMap, BTreeSet};
use support::*;

/// What must hold of every state the rules can produce.
fn check(b: &Bench) {
    let live = |id: &GebietId| b.world.gebiet(id);
    let children = |id: &GebietId| b.world.gebiete.values().filter(|h| !h.deleted && h.value.parent.as_ref() == Some(id)).count();
    for held in b.world.gebiete.values().filter(|h| !h.deleted) {
        let g = &held.value;
        if let Some(group) = &g.gruppe {
            assert!(g.art == Art::Austeilen && b.world.gruppe(group).is_some(), "{} belongs to a Gruppe that is there", g.id);
        }
        if let Some(parent) = &g.parent {
            assert!(g.art == Art::Abholen && live(parent).is_some_and(|p| p.art == Art::Abholen && p.parent.is_none()), "{} lies in a live main area", g.id);
        }
        assert!(g.collected.is_none() || (g.art == Art::Abholen && children(&g.id) == 0), "only a Gebiet without sub-areas is taken over");
    }
    assert!(b.world.gebiete.values().filter(|h| h.deleted).all(|h| h.value.collected.is_none() || h.value.art == Art::Abholen));
    let mut busy = BTreeSet::new();
    for lauf in b.world.laeufe.values() {
        let counted = b.sheets.get(&lauf.gebiet).map_or(0, |s| s.done_between(lauf.started_at, lauf.ended_at));
        assert_eq!(lauf.houses, counted, "{} says what the marks say", lauf.id);
        if lauf.status == LaufStatus::Active {
            assert!(live(&lauf.gebiet).is_some() && busy.insert(&lauf.gebiet), "one running Lauf per live Gebiet");
        }
    }
    for sheet in b.sheets.values() {
        assert!(sheet.marks.iter().all(|(key, m)| key.is_wire_valid() && (!m.removed || m.status == Status::Open)));
    }
    assert!(b.log.iter().all(|(by, _)| by != "fremd" && by != "vera"), "who may not write caused nothing");
}

fn run(seed: u64, steps: usize) -> (usize, BTreeSet<&'static str>) {
    let mut rng = Rng(seed);
    let mut b = Bench::furnished();
    let people = crowd();
    let mut accepted = 0;
    for _ in 0..steps {
        b.now += rng.below(2_000) as u64;
        let who = rng.pick(&people).clone();
        let counts = |g: &str, keys: Option<&[Key]>| {
            let on = |key: &Key| keys.is_none_or(|k| k.contains(key));
            b.sheets.get(&gebiet(g)).map_or(Counts::default(), |sheet| Counts {
                marks: sheet.live_marks().filter(|(k, _)| on(k)).count() as u32,
                notes: sheet.notes.values().filter(|n| !n.deleted && on(&n.key)).count() as u32,
            })
        };
        let body = random_body(&mut rng, &b.world, b.now, &who, &counts);
        let before = (b.world.clone(), b.sheets.clone(), b.log.len());
        let handled = b.run(&who, body.clone());
        match handled.verdict {
            Verdict::Accepted { .. } => accepted += 1,
            Verdict::Rejected { .. } => {
                let written = |sheets: &BTreeMap<GebietId, Sheet>| {
                    sheets.iter().filter(|(_, s)| **s != Sheet::default()).map(|(g, s)| (g.clone(), s.clone())).collect::<Vec<_>>()
                };
                assert!(
                    handled.events.is_empty() && b.world == before.0 && written(&b.sheets) == written(&before.1) && b.log.len() == before.2,
                    "refused, yet changed: {body:?}"
                );
            }
        }
        check(&b);
    }
    // the log is the state
    let mut world = World::default();
    let mut sheets: BTreeMap<GebietId, Sheet> = b.world.gebiete.keys().map(|id| (id.clone(), Sheet::default())).collect();
    for (by, event) in &b.log {
        apply_event(&mut world, &mut sheets, by, event);
    }
    sheets.retain(|_, s| *s != Sheet::default());
    let mut held = b.sheets.clone();
    held.retain(|_, s| *s != Sheet::default());
    assert!(world == b.world && sheets == held, "the events alone give the same state (seed {seed})");
    (accepted, b.log.iter().map(|(_, e)| e.kind()).collect())
}

#[test]
fn whatever_people_send_the_state_makes_sense_and_the_log_is_the_state() {
    let (mut accepted, mut kinds) = (0, BTreeSet::new());
    for seed in [1, 0xBEEF, 0x1234_5678, 42, 7_777_777] {
        let (n, seen) = run(seed, 600);
        accepted += n;
        kinds.extend(seen);
    }
    assert!(accepted > 600, "the run is not all refusals: {accepted} of 3000 accepted");
    let all = [
        "mark-set",
        "marks-removed",
        "note-set",
        "notes-removed",
        "handed-over",
        "gruppe-set",
        "gruppe-removed",
        "gebiet-set",
        "gebiet-removed",
        "collected",
        "released",
        "lauf-set",
        "lauf-ended",
    ];
    assert_eq!(kinds, all.into_iter().collect(), "every kind of event happened");
}
