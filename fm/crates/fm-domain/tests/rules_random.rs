//! Random people sending random commands (fixed seeds). After every command the state must still make sense, a refused command must have changed
//! nothing, and in the end the events alone, applied to an empty state, must give the same state: the log is the state.
mod support;

use fm_domain::{
    apply_event, note::Flag, Art, Body, Caller, Counts, GebietId, GruppeIn, Join, Key, LaufId, LaufStatus, NoteId, NoteIn, Sheet, Status, Verdict, World,
};
use std::collections::{BTreeMap, BTreeSet};
use support::*;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
}

const AUSTEILEN: [&str; 4] = ["a1", "a2", "a3", "a4"];
const SUBS: [&str; 3] = ["h1", "h2", "h3"];
const GRUPPEN: [&str; 3] = ["nord", "sued", "ost"];

/// Ids are never used again, so a place whose Gebiet (or Gruppe) was deleted gets the next id: `a1`, `a1.1`, `a1.2`, …
fn current(taken: impl Fn(&str) -> bool, place: &str) -> String {
    (0..).map(|n| if n == 0 { place.to_string() } else { format!("{place}.{n}") }).find(|id| !taken(id)).unwrap_or_default()
}
fn place(b: &Bench, place: &str) -> String {
    current(|id| b.world.gebiete.get(&gebiet(id)).is_some_and(|h| h.deleted), place)
}
fn team(b: &Bench, name: &str) -> String {
    current(|id| b.world.gruppen.get(&gruppe(id)).is_some_and(|h| h.deleted), name)
}
fn any_gebiet(rng: &mut Rng, b: &Bench) -> String {
    place(b, rng.pick(&["a1", "a2", "a3", "a4", "h", "h1", "h2", "h3"]))
}
/// A Lauf that is there (mostly), or the id the next one gets.
fn any_lauf(rng: &mut Rng, b: &Bench, fresh: bool) -> LaufId {
    let n = b.world.laeufe.len();
    LaufId::new(format!("l{}", if fresh || n == 0 { n } else { rng.below(n) }))
}

/// The revision a device would send: mostly the one that is current, sometimes one that is not.
fn base_rev(rng: &mut Rng, current: Option<u64>) -> u64 {
    match current {
        Some(rev) if rng.chance(85) => rev,
        Some(rev) => rev.saturating_sub(1),
        None => 0,
    }
}

fn gebiet_body(rng: &mut Rng, b: &Bench) -> Body {
    let rev_of = |id: &str| b.world.gebiete.get(&gebiet(id)).map(|h| h.value.rev);
    if rng.chance(55) {
        let i = rng.below(4);
        let id = place(b, AUSTEILEN[i]);
        // sometimes drawn over the neighbour's place
        let ring = square(if rng.chance(12) { (i as u32 + 1) % 4 } else { i as u32 }, 0);
        let gruppe = rng.chance(85).then(|| team(b, rng.pick(&GRUPPEN)));
        area(&id, Art::Austeilen, gruppe.as_deref(), None, ring, base_rev(rng, rev_of(&id)))
    } else if rng.chance(25) {
        let id = place(b, "h");
        area(&id, Art::Abholen, None, None, square(0, 2), base_rev(rng, rev_of(&id)))
    } else {
        let i = rng.below(3);
        let id = place(b, SUBS[i]);
        let ring = if rng.chance(10) { inner(1, 2, 0) } else { inner(0, 2, if rng.chance(12) { (i as u32 + 1) % 3 } else { i as u32 }) };
        area(&id, Art::Abholen, None, Some(&place(b, "h")), ring, base_rev(rng, rev_of(&id)))
    }
}

fn body(rng: &mut Rng, b: &Bench, who: &Caller) -> Body {
    let wall = |rng: &mut Rng| b.now + rng.below(6_000) as u64 - 3_000;
    let counts = |g: &str, keys: Option<&[Key]>| {
        let empty = Sheet::default();
        let sheet = b.sheets.get(&gebiet(g)).unwrap_or(&empty);
        let on = |key: &Key| keys.is_none_or(|k| k.contains(key));
        Counts {
            marks: sheet.live_marks().filter(|(k, _)| on(k)).count() as u32,
            notes: sheet.notes.values().filter(|n| !n.deleted && on(&n.key)).count() as u32,
        }
    };
    match rng.below(100) {
        0..=39 => {
            let batch = (0..1 + rng.below(4)).map(|_| mark(house(rng.below(9)), *rng.pick(&Status::ALL), stamp(wall(rng), &who.principal))).collect();
            marks(&any_gebiet(rng, b), batch)
        }
        40..=47 => {
            let g = any_gebiet(rng, b);
            let note = NoteIn {
                id: NoteId::new(format!("n{}", rng.below(5))),
                key: house(rng.below(3)),
                gebiet: gebiet(&g),
                flag: rng.chance(50).then_some(Flag::Info),
                text: if rng.chance(80) { "Hinweis".into() } else { String::new() },
                rev: stamp(wall(rng), &who.principal),
                deleted: rng.chance(15),
            };
            Body::Note { note }
        }
        48..=52 => {
            let id = team(b, rng.pick(&GRUPPEN));
            let rev = base_rev(rng, b.world.gruppen.get(&gruppe(&id)).map(|h| h.value.rev));
            Body::Gruppe { gruppe: GruppeIn { id: gruppe(&id), name: format!("{id} {}", rng.below(3)), color: rng.below(32) as u8, base_rev: rev } }
        }
        53..=54 => {
            let id = team(b, rng.pick(&GRUPPEN));
            Body::GruppeRemove { id: gruppe(&id), base_rev: base_rev(rng, b.world.gruppen.get(&gruppe(&id)).map(|h| h.value.rev)) }
        }
        55..=66 => gebiet_body(rng, b),
        67..=69 => {
            let id = any_gebiet(rng, b);
            Body::GebietRemove { id: gebiet(&id), base_rev: base_rev(rng, b.world.gebiete.get(&gebiet(&id)).map(|h| h.value.rev)) }
        }
        70..=74 => Body::Collect { gebiet: gebiet(&any_gebiet(rng, b)) },
        75..=78 => Body::Release { gebiet: gebiet(&any_gebiet(rng, b)) },
        79..=83 => Body::RunStart {
            run: fm_domain::LaufIn { id: any_lauf(rng, b, true), gebiet: gebiet(&any_gebiet(rng, b)), persons: rng.below(9) as u16, join: Join::Team },
        },
        84..=85 => Body::RunUpdate { id: any_lauf(rng, b, false), persons: Some(rng.below(9) as u16), join: None },
        86..=89 => Body::RunEnd { id: any_lauf(rng, b, false) },
        90..=95 => {
            // also the orphans of a Gebiet that was deleted
            let g = if rng.chance(30) { rng.pick(&["a1", "a2", "h1"]).to_string() } else { any_gebiet(rng, b) };
            let keys: Option<Vec<Key>> = rng.chance(70).then(|| (0..1 + rng.below(3)).map(|_| house(rng.below(9))).collect());
            let mut expect = counts(&g, keys.as_deref());
            expect.marks += u32::from(rng.chance(10));
            Body::Cleanup { gebiet: gebiet(&g), keys, expect }
        }
        _ => Body::Move {
            from: gebiet(&any_gebiet(rng, b)),
            to: gebiet(&any_gebiet(rng, b)),
            keys: (0..1 + rng.below(4)).map(|_| house(rng.below(9))).collect(),
        },
    }
}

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
    let people = [admin(), admin(), admin(), lead(), anna(), anna(), ben(), helper("hugo"), helper("heidi"), viewer(), stranger()];
    let mut accepted = 0;
    for _ in 0..steps {
        b.now += rng.below(2_000) as u64;
        let who = rng.pick(&people).clone();
        let body = body(&mut rng, &b, &who);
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
