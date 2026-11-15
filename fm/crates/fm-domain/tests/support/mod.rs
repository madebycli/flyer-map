//! A bench that runs commands the way the server will: it loads the sheet a command needs and asks again. People, places and commands are
//! `fm_testkit`.
#![allow(dead_code)]
use fm_domain::{clock::ClockState, handle, Body, Caller, Frame, GebietId, Handled, Limits, Reason, Sheet, Verdict, World};
pub use fm_testkit::*;
use std::collections::BTreeMap;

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

    /// With the furniture of `fm_testkit::furniture`.
    pub fn furnished() -> Bench {
        let mut b = Bench::new();
        for body in furniture() {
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
