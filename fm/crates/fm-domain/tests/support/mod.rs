//! A small Aktion to ask the rules about: people of every role, a bench that runs commands the way the server will (loading the sheet a command
//! needs and asking again), and short ways to say common commands.
#![allow(dead_code)]
use fm_domain::{
    clock::{encode_clock, ClockState},
    handle, AktionId, Art, Body, Caller, Frame, GebietId, GebietIn, GruppeId, GruppeIn, Handled, Join, Key, LaufId, LaufIn, Limits, MarkIn, OpId, OrgId,
    Reason, Sheet, Status, Verdict, World,
};
use fm_rights::{AccessSet, Grant, Role, Scope};
use std::collections::BTreeMap;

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

pub struct Bench {
    pub world: World,
    pub sheets: BTreeMap<GebietId, Sheet>,
    pub clock: ClockState,
    pub frame: Frame,
    pub now: u64,
    /// Every event that happened, with who caused it.
    pub log: Vec<(String, fm_domain::Event)>,
}

impl Bench {
    pub fn new() -> Bench {
        Bench {
            world: World::default(),
            sheets: BTreeMap::new(),
            clock: ClockState { wall: 0, counter: 0, node: "srv".into() },
            frame: Frame { org: org(), aktion: aktion(), limits: Limits::default() },
            now: NOW,
            log: Vec::new(),
        }
    }

    /// Two Gruppen, `a1` (Austeilen, nord), `a2` (Austeilen, sued), `h` (Abholen, a main area) with the sub-areas `h1` and `h2`.
    pub fn furnished() -> Bench {
        let mut b = Bench::new();
        for body in [
            new_gruppe("nord"),
            new_gruppe("sued"),
            area("a1", Art::Austeilen, Some("nord"), None, square(0, 0), 0),
            area("a2", Art::Austeilen, Some("sued"), None, square(1, 0), 0),
            area("h", Art::Abholen, None, None, square(0, 2), 0),
            area("h1", Art::Abholen, None, Some("h"), inner(0, 2, 0), 0),
            area("h2", Art::Abholen, None, Some("h"), inner(0, 2, 1), 0),
        ] {
            b.ok(&admin(), body);
        }
        b
    }

    /// Run a command as the server does: when a sheet is needed and not held, "load" it (a Gebiet nobody wrote to has an empty one) and ask again.
    pub fn run(&mut self, caller: &Caller, body: Body) -> Handled {
        loop {
            match handle(&mut self.world, &mut self.sheets, &self.frame, caller, &mut self.clock, self.now, &body) {
                Ok(handled) => {
                    self.log.extend(handled.events.iter().map(|e| (caller.principal.clone(), e.clone())));
                    return handled;
                }
                Err(needed) => {
                    assert!(self.sheets.insert(needed, Sheet::default()).is_none(), "asked twice for a sheet that is held");
                }
            }
        }
    }

    /// Run a command that must be accepted; returns `(applied, stale)`.
    pub fn ok(&mut self, caller: &Caller, body: Body) -> (u32, u32) {
        match self.run(caller, body.clone()).verdict {
            Verdict::Accepted { applied, stale, .. } => (applied, stale),
            Verdict::Rejected { reason } => panic!("refused with {reason:?}: {body:?}"),
        }
    }

    /// Run a command that must be refused, and nothing may have changed; returns the reason.
    pub fn no(&mut self, caller: &Caller, body: Body) -> Reason {
        let before = (self.world.clone(), self.sheets.clone(), self.log.len());
        match self.run(caller, body.clone()).verdict {
            Verdict::Rejected { reason } => {
                let held = |sheets: &BTreeMap<GebietId, Sheet>| {
                    sheets.iter().filter(|(_, s)| **s != Sheet::default()).map(|(g, s)| (g.clone(), s.clone())).collect::<Vec<_>>()
                };
                assert!(self.world == before.0 && held(&self.sheets) == held(&before.1) && self.log.len() == before.2, "a refused command changed something");
                reason
            }
            accepted => panic!("accepted ({accepted:?}): {body:?}"),
        }
    }

    pub fn rev(&self, g: &str) -> u64 {
        self.world.gebiete[&gebiet(g)].value.rev
    }
    pub fn sheet(&self, g: &str) -> &Sheet {
        &self.sheets[&gebiet(g)]
    }
}
