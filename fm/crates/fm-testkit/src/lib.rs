//! For tests only: the people of a small Aktion (one of every role), places to draw Gebiete at, short ways to say common commands, and a random
//! source with a fixed sequence, so that a failure can be repeated.
use fm_domain::{
    clock::{encode_clock, ClockState},
    note::Flag,
    AktionId, Art, Body, Caller, Command, CommandId, Counts, GebietId, GebietIn, GruppeId, GruppeIn, Join, Key, LaufId, LaufIn, MarkIn, NoteId, NoteIn, OpId,
    OrgId, Status, World,
};
use fm_rights::{AccessSet, Grant, Role, Scope};

pub const NOW: u64 = 1_800_000_000_000;

pub fn org() -> OrgId {
    OrgId::new("org")
}
pub fn aktion() -> AktionId {
    AktionId::new("wahl")
}
pub fn gruppe(id: &str) -> GruppeId {
    GruppeId::new(id)
}
pub fn gebiet(id: &str) -> GebietId {
    GebietId::new(id)
}
pub fn house(n: usize) -> Key {
    Key::house(&format!("w{n}"))
}
pub fn stamp(wall: u64, node: &str) -> OpId {
    encode_clock(&ClockState { wall, counter: 0, node: node.to_string() })
}

fn person(name: &str, role: Role, scope: Scope) -> Caller {
    Caller::new(name, AccessSet::new(vec![Grant::new(role, scope)]))
}
fn in_aktion() -> Scope {
    Scope::Aktion { org: org(), aktion: aktion() }
}
fn in_gruppe(id: &str) -> Scope {
    Scope::Gruppe { org: org(), aktion: aktion(), gruppe: gruppe(id) }
}
pub fn admin() -> Caller {
    person("admin", Role::Admin, in_aktion())
}
/// Leads the Gruppe `nord`.
pub fn lead() -> Caller {
    person("lea", Role::Lead, in_gruppe("nord"))
}
/// Member of the Gruppe `nord`.
pub fn anna() -> Caller {
    person("anna", Role::Member, in_gruppe("nord"))
}
/// Member of the Gruppe `sued`.
pub fn ben() -> Caller {
    person("ben", Role::Member, in_gruppe("sued"))
}
pub fn helper(name: &str) -> Caller {
    person(name, Role::Helper, in_aktion())
}
pub fn viewer() -> Caller {
    person("vera", Role::Viewer, in_aktion())
}
/// Runs another Aktion of the same Organisation.
pub fn stranger() -> Caller {
    person("fremd", Role::Admin, Scope::Aktion { org: org(), aktion: AktionId::new("andere") })
}

/// A square of about 0.7 km by 1.1 km at a place on a grid with gaps, so that squares at different places never touch.
pub fn square(col: u32, row: u32) -> Vec<[f64; 2]> {
    let (x, y) = (13.0 + 0.02 * f64::from(col), 51.0 + 0.02 * f64::from(row));
    vec![[x, y], [x + 0.01, y], [x + 0.01, y + 0.01], [x, y + 0.01], [x, y]]
}
/// A small square well inside `square(col, row)`; `part` 0 to 3 are four that do not touch each other.
pub fn inner(col: u32, row: u32, part: u32) -> Vec<[f64; 2]> {
    let (x, y) = (13.0 + 0.02 * f64::from(col) + 0.001 + 0.005 * f64::from(part % 2), 51.0 + 0.02 * f64::from(row) + 0.001 + 0.005 * f64::from(part / 2));
    vec![[x, y], [x + 0.003, y], [x + 0.003, y + 0.003], [x, y + 0.003], [x, y]]
}

pub fn new_gruppe(id: &str) -> Body {
    Body::Gruppe { gruppe: GruppeIn { id: gruppe(id), name: id.to_uppercase(), color: 1, base_rev: 0 } }
}
pub fn area(id: &str, art: Art, group: Option<&str>, parent: Option<&str>, ring: Vec<[f64; 2]>, base_rev: u64) -> Body {
    Body::Gebiet {
        gebiet: GebietIn { id: gebiet(id), art, gruppe: group.map(gruppe), parent: parent.map(gebiet), name: format!("Gebiet {id}"), ring, base_rev },
    }
}
pub fn mark(key: Key, status: Status, op: OpId) -> MarkIn {
    MarkIn { key, status, op }
}
pub fn marks(g: &str, marks: Vec<MarkIn>) -> Body {
    Body::Marks { gebiet: gebiet(g), marks }
}
pub fn run_start(id: &str, g: &str) -> Body {
    Body::RunStart { run: LaufIn { id: LaufId::new(id), gebiet: gebiet(g), persons: 3, join: Join::Team } }
}

/// A command with the given id.
pub fn command(cid: &str, body: Body) -> Command {
    Command { cid: CommandId::new(cid), body }
}

/// The commands that furnish the small Aktion most tests start from: two Gruppen, `a1` (Austeilen, nord), `a2` (Austeilen, sued), `h` (Abholen, a
/// main area) with the sub-areas `h1` and `h2`. To be sent by the admin.
pub fn furniture() -> Vec<Body> {
    vec![
        new_gruppe("nord"),
        new_gruppe("sued"),
        area("a1", Art::Austeilen, Some("nord"), None, square(0, 0), 0),
        area("a2", Art::Austeilen, Some("sued"), None, square(1, 0), 0),
        area("h", Art::Abholen, None, None, square(0, 2), 0),
        area("h1", Art::Abholen, None, Some("h"), inner(0, 2, 0), 0),
        area("h2", Art::Abholen, None, Some("h"), inner(0, 2, 1), 0),
    ]
}

/// xorshift64*: small, fixed, good enough to shuffle and to choose.
pub struct Rng(pub u64);

impl Rng {
    pub fn draw(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.draw() % n as u64) as usize
    }
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
    pub fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            items.swap(i, self.below(i + 1));
        }
    }
}

const AUSTEILEN: [&str; 4] = ["a1", "a2", "a3", "a4"];
const SUBS: [&str; 3] = ["h1", "h2", "h3"];
const GRUPPEN: [&str; 3] = ["nord", "sued", "ost"];

/// Ids are never used again, so a place whose Gebiet (or Gruppe) was deleted gets the next id: `a1`, `a1.1`, `a1.2`, …
fn current(taken: impl Fn(&str) -> bool, place: &str) -> String {
    (0..).map(|n| if n == 0 { place.to_string() } else { format!("{place}.{n}") }).find(|id| !taken(id)).unwrap_or_default()
}
fn place(world: &World, place: &str) -> String {
    current(|id| world.gebiete.get(&gebiet(id)).is_some_and(|h| h.deleted), place)
}
fn team(world: &World, name: &str) -> String {
    current(|id| world.gruppen.get(&gruppe(id)).is_some_and(|h| h.deleted), name)
}
fn any_gebiet(rng: &mut Rng, world: &World) -> String {
    place(world, rng.pick(&["a1", "a2", "a3", "a4", "h", "h1", "h2", "h3"]))
}
/// A Lauf that is there (mostly), or the id the next one gets.
fn any_lauf(rng: &mut Rng, world: &World, fresh: bool) -> LaufId {
    let n = world.laeufe.len();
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

fn gebiet_body(rng: &mut Rng, world: &World) -> Body {
    let rev_of = |id: &str| world.gebiete.get(&gebiet(id)).map(|h| h.value.rev);
    if rng.chance(55) {
        let i = rng.below(4);
        let id = place(world, AUSTEILEN[i]);
        // sometimes drawn over the neighbour's place
        let ring = square(if rng.chance(12) { (i as u32 + 1) % 4 } else { i as u32 }, 0);
        let gruppe = rng.chance(85).then(|| team(world, rng.pick(&GRUPPEN)));
        area(&id, Art::Austeilen, gruppe.as_deref(), None, ring, base_rev(rng, rev_of(&id)))
    } else if rng.chance(25) {
        let id = place(world, "h");
        area(&id, Art::Abholen, None, None, square(0, 2), base_rev(rng, rev_of(&id)))
    } else {
        let i = rng.below(3);
        let id = place(world, SUBS[i]);
        let ring = if rng.chance(10) { inner(1, 2, 0) } else { inner(0, 2, if rng.chance(12) { (i as u32 + 1) % 3 } else { i as u32 }) };
        area(&id, Art::Abholen, None, Some(&place(world, "h")), ring, base_rev(rng, rev_of(&id)))
    }
}

/// What the people of the small Aktion might send next, sensible or not. `counts` says how many live marks and notes a Gebiet holds on some keys
/// (on all, for `None`): what a device shows before a clean-up, and so what it sends as agreed.
pub fn random_body(rng: &mut Rng, world: &World, now: u64, who: &Caller, counts: &dyn Fn(&str, Option<&[Key]>) -> Counts) -> Body {
    let wall = |rng: &mut Rng| now + rng.below(6_000) as u64 - 3_000;
    match rng.below(100) {
        0..=39 => {
            let batch = (0..1 + rng.below(4)).map(|_| mark(house(rng.below(9)), *rng.pick(&Status::ALL), stamp(wall(rng), &who.principal))).collect();
            marks(&any_gebiet(rng, world), batch)
        }
        40..=47 => {
            let g = any_gebiet(rng, world);
            let n = rng.below(5);
            // notes n3 and n4 are Sonder-Marker (by their id, so that an edit of one stays one; no draw of its own keeps the runs as they were)
            let pin = (n >= 3).then(|| fm_domain::note::Pin { title: "Kiste".into(), status: fm_domain::note::PinStatus::ALL[n % 4] });
            let note = NoteIn {
                id: NoteId::new(format!("n{n}")),
                key: house(rng.below(3)),
                gebiet: gebiet(&g),
                flag: rng.chance(50).then_some(Flag::Info),
                text: if rng.chance(80) { "Hinweis".into() } else { String::new() },
                rev: stamp(wall(rng), &who.principal),
                deleted: rng.chance(15),
                pin,
            };
            Body::Note { note }
        }
        48..=52 => {
            let id = team(world, rng.pick(&GRUPPEN));
            let rev = base_rev(rng, world.gruppen.get(&gruppe(&id)).map(|h| h.value.rev));
            Body::Gruppe { gruppe: GruppeIn { id: gruppe(&id), name: format!("{id} {}", rng.below(3)), color: rng.below(32) as u8, base_rev: rev } }
        }
        53..=54 => {
            let id = team(world, rng.pick(&GRUPPEN));
            Body::GruppeRemove { id: gruppe(&id), base_rev: base_rev(rng, world.gruppen.get(&gruppe(&id)).map(|h| h.value.rev)) }
        }
        55..=66 => gebiet_body(rng, world),
        67..=69 => {
            let id = any_gebiet(rng, world);
            Body::GebietRemove { id: gebiet(&id), base_rev: base_rev(rng, world.gebiete.get(&gebiet(&id)).map(|h| h.value.rev)) }
        }
        70..=74 => Body::Collect { gebiet: gebiet(&any_gebiet(rng, world)) },
        75..=78 => Body::Release { gebiet: gebiet(&any_gebiet(rng, world)) },
        79..=83 => Body::RunStart {
            run: LaufIn { id: any_lauf(rng, world, true), gebiet: gebiet(&any_gebiet(rng, world)), persons: rng.below(9) as u16, join: Join::Team },
        },
        84..=85 => Body::RunUpdate { id: any_lauf(rng, world, false), persons: Some(rng.below(9) as u16), join: None },
        86..=89 => Body::RunEnd { id: any_lauf(rng, world, false) },
        90..=95 => {
            // also the orphans of a Gebiet that was deleted
            let g = if rng.chance(30) { rng.pick(&["a1", "a2", "h1"]).to_string() } else { any_gebiet(rng, world) };
            let keys: Option<Vec<Key>> = rng.chance(70).then(|| (0..1 + rng.below(3)).map(|_| house(rng.below(9))).collect());
            let mut expect = counts(&g, keys.as_deref());
            expect.marks += u32::from(rng.chance(10));
            Body::Cleanup { gebiet: gebiet(&g), keys, expect }
        }
        _ => Body::Move {
            from: gebiet(&any_gebiet(rng, world)),
            to: gebiet(&any_gebiet(rng, world)),
            keys: (0..1 + rng.below(4)).map(|_| house(rng.below(9))).collect(),
        },
    }
}

/// The people who send in a random run: more of those who may do something.
pub fn crowd() -> Vec<Caller> {
    vec![admin(), admin(), admin(), lead(), anna(), anna(), ben(), helper("hugo"), helper("heidi"), viewer(), stranger()]
}
