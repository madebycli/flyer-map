//! What is read is cut to who reads: the world, a sheet, the entries missed. And the keeping adds nothing to the rules and loses nothing: random
//! beats against the server and against the bare rules end in the same state, through waking and through failed writes.
use fm_aktion::{Aktion, Config, Fault, MemJournal};
use fm_domain::{clock::ClockState, handle, judge::SERVER, Art, Body, Caller, Counts, Event, Frame, GebietId, Key, Limits, Reason, Sheet, Status, World};
use fm_protocol::{Catchup, SheetPage};
use fm_testkit::*;
use std::collections::BTreeMap;

fn frame() -> Frame {
    Frame { org: org(), aktion: aktion(), limits: Limits::default() }
}

fn furnished(config: Config) -> Aktion<MemJournal> {
    let mut aktion = Aktion::open(MemJournal::default(), frame(), config).expect("open");
    for (i, body) in furniture().into_iter().enumerate() {
        aktion.submit(0, &admin(), command(&format!("f{i}"), body), NOW);
    }
    assert!(aktion.commit().answers.iter().all(|(_, a)| a.verdict.is_accepted()));
    aktion
}

fn beat(aktion: &mut Aktion<MemJournal>, cid: &str, who: &Caller, body: Body) -> fm_aktion::Committed {
    aktion.submit(0, who, command(cid, body), NOW);
    aktion.commit()
}

fn one(g: &str, n: usize, wall: u64) -> Body {
    marks(g, vec![mark(house(n), Status::Completed, stamp(wall, "x"))])
}

#[test]
fn the_snapshot_shows_each_caller_the_world_it_may_see() {
    let mut a = furnished(Config::default());
    beat(&mut a, "m1", &anna(), one("a1", 1, NOW));
    beat(&mut a, "m2", &ben(), one("a2", 1, NOW));
    beat(&mut a, "l1", &lead(), run_start("l1", "a1"));
    beat(&mut a, "g", &admin(), area("a3", Art::Austeilen, None, None, square(2, 0), 0));
    beat(&mut a, "gx", &admin(), Body::GebietRemove { id: gebiet("a3"), base_rev: 1 });
    let seen = |a: &mut Aktion<MemJournal>, who: &Caller| {
        let s = a.snapshot(who, NOW).expect("snapshot");
        let ids = |keys: Vec<&GebietId>| keys.into_iter().map(|g| g.to_string()).collect::<Vec<_>>().join(" ");
        (ids(s.world.gebiete.keys().collect()), ids(s.tallies.keys().collect()), s.world.gruppen.len(), s.world.laeufe.len())
    };
    assert_eq!(seen(&mut a, &admin()), ("a1 a2 h h1 h2".into(), "a1 a2 h h1 h2".into(), 2, 1), "nothing deleted");
    assert_eq!(seen(&mut a, &anna()), ("a1 a2".into(), "a1".into(), 2, 1), "the outlines of her world, the progress of her Gruppe");
    assert_eq!(seen(&mut a, &ben()), ("a1 a2".into(), "a2".into(), 2, 0), "a Lauf is of those who may read its Gebiet");
    assert_eq!(seen(&mut a, &helper("hugo")), ("h h1 h2".into(), "h h1 h2".into(), 2, 0));
    assert!(matches!(a.snapshot(&stranger(), NOW), Err(Reason::Forbidden { .. })));
    let snapshot = a.snapshot(&anna(), NOW).expect("snapshot");
    assert_eq!((snapshot.head, snapshot.tallies[&gebiet("a1")].houses), (a.head(), [0, 1, 0, 0]));
    assert!(snapshot.world.gebiete.values().all(|h| !h.deleted));
}

#[test]
fn a_sheet_goes_out_as_it_is_stored_plus_what_came_after() {
    let mut a = furnished(Config::default());
    beat(&mut a, "m1", &anna(), one("a1", 1, NOW));
    let read = |a: &mut Aktion<MemJournal>| a.sheet(&anna(), &gebiet("a1"), NOW).expect("sheet");
    let fresh = read(&mut a);
    assert_eq!((fresh.parts.len(), fresh.tail.len()), (0, 1), "nothing saved yet: the one entry");
    a.rest().expect("rest");
    beat(&mut a, "m2", &anna(), one("a1", 2, NOW));
    beat(&mut a, "m3", &ben(), one("a2", 9, NOW));
    beat(&mut a, "w", &lead(), area("a1", Art::Austeilen, Some("nord"), None, square(0, 0), 1));
    let page = read(&mut a);
    assert_eq!((page.parts.len(), page.tail.len(), page.head), (1, 1, a.head()), "the saved part and the mark after it; nothing of other Gebiete or the world");
    let typed: SheetPage = serde_json::from_slice(&page.to_json()).expect("the bytes are the JSON of a page");
    assert_eq!(Some(&typed), page.page().as_ref());
    let mut sheet = Sheet::default();
    assert!(typed.lay_over(&mut sheet));
    assert_eq!(sheet.live_marks().map(|(k, _)| k.to_string()).collect::<Vec<_>>(), ["h:w1", "h:w2"]);
    assert!(matches!(a.sheet(&anna(), &gebiet("a2"), NOW), Err(Reason::Forbidden { .. })), "the outline is not the marks");
    assert_eq!(a.sheet(&anna(), &gebiet("h1"), NOW), Err(Reason::NotFound));
    a.submit(0, &anna(), command("open", one("a1", 3, NOW)), NOW);
    assert_eq!(a.sheet(&anna(), &gebiet("a1"), NOW), Err(Reason::Storage), "while a beat is open nothing is read");
}

#[test]
fn catching_up_shows_what_the_caller_may_see_and_says_when_it_is_too_late() {
    let mut a = furnished(Config { ring: 6, save_every: 2, ..Config::default() });
    let kinds = |c: &Catchup| match c {
        Catchup::Entries { entries, .. } => entries.iter().map(|e| e.event.kind()).collect::<Vec<_>>().join(" "),
        Catchup::Resync { .. } => "resync".into(),
    };
    let all = a.catchup(&anna(), 0, 100, NOW).expect("catch up");
    assert_eq!(kinds(&all), "gruppe-set gruppe-set gebiet-set gebiet-set", "the Gruppen and the outlines of her world; nothing of Abholen");
    assert!(matches!(all, Catchup::Entries { next: 7, head: 7, more: false, .. }), "her position is the head, past what she may not see");
    let Catchup::Entries { entries, next, more, .. } = a.catchup(&anna(), 0, 3, NOW).expect("page") else { panic!("entries") };
    assert_eq!((entries.len(), next, more), (3, 3, true));
    assert_eq!(kinds(&a.catchup(&anna(), next, 3, NOW).expect("page")), "gebiet-set");
    beat(&mut a, "m1", &anna(), one("a1", 1, NOW));
    beat(&mut a, "m2", &ben(), one("a2", 1, NOW));
    beat(&mut a, "m3", &anna(), one("a1", 2, NOW));
    assert_eq!(kinds(&a.catchup(&anna(), 7, 100, NOW).expect("catch up")), "mark-set mark-set", "read back from the log: two of three are hers to see");
    assert_eq!(kinds(&a.catchup(&ben(), 9, 100, NOW).expect("catch up")), "");
    assert_eq!(kinds(&a.catchup(&anna(), 11, 100, NOW).expect("ahead")), "resync", "ahead of everything that ever was");
    assert!(matches!(a.catchup(&stranger(), 0, 100, NOW), Err(Reason::Forbidden { .. })));
    for n in 0..8 {
        beat(&mut a, &format!("x{n}"), &anna(), one("a1", 10 + n, NOW));
    }
    assert!(a.floor() >= 7, "the ring of six beats has overwritten the start: floor {}", a.floor());
    assert_eq!(kinds(&a.catchup(&anna(), a.floor() - 1, 100, NOW).expect("behind")), "resync");
    assert_eq!(kinds(&a.catchup(&anna(), a.floor(), 100, NOW).expect("just kept")).split(' ').count() as u64, a.head() - a.floor());
    let mut woken = Aktion::open(a.journal_mut().clone(), frame(), Config { ring: 6, save_every: 2, ..Config::default() }).expect("wake");
    assert_eq!(woken.catchup(&anna(), a.floor(), 100, NOW), a.catchup(&anna(), a.floor(), 100, NOW), "a woken server keeps the same log");
}

#[test]
fn giving_a_gebiet_to_another_gruppe_is_said_and_changes_what_people_may_see() {
    let mut a = furnished(Config::default());
    let before = a.sight(&anna(), NOW);
    assert_eq!(before.get(&gebiet("a1")), Some(&true));
    let done = beat(&mut a, "give", &admin(), area("a1", Art::Austeilen, Some("sued"), None, square(0, 0), 1));
    assert!(done.rights_moved);
    assert_eq!(a.sight(&anna(), NOW).get(&gebiet("a1")), Some(&false), "she still sees the outline and no longer the marks");
    assert!(!a.ctx(&anna(), NOW).sees(a.world(), &Event::MarkSet { gebiet: gebiet("a1"), key: house(1), status: Status::Open, op: stamp(NOW, "x"), by: None }));
    assert!(!beat(&mut a, "rename", &admin(), area("a1", Art::Austeilen, Some("sued"), None, square(0, 0), 2)).rights_moved);
}

/// The bare rules, run next to the server with the same commands.
struct Rules {
    world: World,
    sheets: BTreeMap<GebietId, Sheet>,
    clock: ClockState,
}

impl Rules {
    fn run(&mut self, who: &Caller, body: &Body, now: u64) {
        while let Err(needed) = handle(&mut self.world, &mut self.sheets, &frame(), who, &mut self.clock, now, body) {
            self.sheets.insert(needed, Sheet::default());
        }
    }
    fn written(&self) -> BTreeMap<GebietId, Sheet> {
        self.sheets.iter().filter(|(_, s)| **s != Sheet::default()).map(|(g, s)| (g.clone(), s.clone())).collect()
    }
}

/// Every sheet the server holds or has stored, read the way a device reads it (an admin may read them all, also those of deleted Gebiete).
fn sheets_of(aktion: &mut Aktion<MemJournal>) -> BTreeMap<GebietId, Sheet> {
    let ids: Vec<GebietId> = aktion.world().gebiete.keys().cloned().collect();
    let mut out = BTreeMap::new();
    for id in ids {
        let mut sheet = Sheet::default();
        assert!(aktion.sheet(&admin(), &id, NOW).expect("sheet").page().expect("readable").lay_over(&mut sheet));
        if sheet != Sheet::default() {
            out.insert(id, sheet);
        }
    }
    out
}

#[test]
fn the_keeping_adds_nothing_to_the_rules_and_loses_nothing() {
    for seed in [3, 0xFEED, 99_991] {
        let config = Config { ring: 64, save_every: 5, part_bytes: 400, ..Config::default() };
        let mut rng = Rng(seed);
        let mut server = furnished(config.clone());
        let mut rules = Rules { world: World::default(), sheets: BTreeMap::new(), clock: ClockState { wall: 0, counter: 0, node: SERVER.into() } };
        for body in furniture() {
            rules.run(&admin(), &body, NOW);
        }
        let (people, mut now, mut cid, mut failed) = (crowd(), NOW, 0u64, 0);
        for round in 0..260 {
            now += 1 + rng.below(1_500) as u64;
            let counts = |g: &str, keys: Option<&[Key]>| {
                let on = |key: &Key| keys.is_none_or(|k| k.contains(key));
                rules.sheets.get(&gebiet(g)).map_or(Counts::default(), |s| Counts {
                    marks: s.live_marks().filter(|(k, _)| on(k)).count() as u32,
                    notes: s.notes.values().filter(|n| !n.deleted && on(&n.key)).count() as u32,
                })
            };
            let commands: Vec<(Caller, Body)> = (0..1 + rng.below(4))
                .map(|_| {
                    let who = rng.pick(&people).clone();
                    let body = random_body(&mut rng, &rules.world, now, &who, &counts);
                    (who, body)
                })
                .collect();
            if rng.chance(20) {
                server.journal_mut().fail_in = Some((1 + rng.below(2) as u64, Fault::Failed("injected".into())));
            }
            for (who, body) in &commands {
                cid += 1;
                server.submit(cid, who, command(&format!("c{cid}"), body.clone()), now);
            }
            let done = server.commit();
            server.journal_mut().fail_in = None;
            if done.fault.is_some() {
                failed += 1;
            } else {
                // what a reload in the middle of the beat (a failed read of a sheet) threw away did not happen for the rules either
                for ((who, body), (_, answer)) in commands.iter().zip(&done.answers) {
                    if matches!(answer.verdict, fm_domain::Verdict::Rejected { reason: Reason::Storage }) {
                        failed += 1;
                    } else {
                        rules.run(who, body, now);
                    }
                }
            }
            if rng.chance(10) {
                server.rest().expect("rest");
            }
            if rng.chance(15) {
                server = Aktion::open(server.into_journal(), frame(), config.clone()).expect("wake");
            }
            assert_eq!(server.world(), &rules.world, "seed {seed}, round {round}");
            assert_eq!(sheets_of(&mut server), rules.written(), "seed {seed}, round {round}");
        }
        assert!(failed > 10 && server.head() > 150, "seed {seed}: {failed} failed beats or reads, head {}", server.head());
    }
}
