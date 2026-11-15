//! The keeping of one Aktion. Commands are judged as they come ([`Aktion::submit`]), against a state that already holds what the earlier ones of
//! the same beat did; nothing is answered until the beat is stored ([`Aktion::commit`]), as one row. If storing fails the server forgets what it
//! judged and reads its state again: what was not stored did not happen, and the devices, which got no answer, send it again.
use crate::{
    journal::{log_key, Fault, Journal},
    record::{fingerprint, Ack, Beat},
    state::{OpenError, State},
    Config,
};
use fm_domain::{handle, judge::validate, Answer, Caller, Command, Ctx, Entry, Event, Frame, GebietId, Reason, Verdict, World};
use std::collections::BTreeMap;

pub(crate) fn reason_of(fault: &Fault) -> Reason {
    match fault {
        Fault::Quota => Reason::Quota,
        Fault::Failed(_) => Reason::Storage,
    }
}

/// The beat that is being gathered.
#[derive(Default)]
struct Open {
    entries: Vec<Entry>,
    acks: Vec<Ack>,
    /// `(who asked, the answer)`; `from` is the host's name for the connection or request.
    answers: Vec<(u64, Answer)>,
    /// The answers that are only true once the beat is stored.
    stored: Vec<usize>,
    rights_moved: bool,
}

/// What a beat did, once it is stored (or was not).
#[derive(Debug, Default, PartialEq)]
pub struct Committed {
    pub answers: Vec<(u64, Answer)>,
    /// The new entries, for every device that is connected: show each one only what it may see.
    pub entries: Vec<Entry>,
    pub head: u64,
    /// A command changed who may read a Gebiet: a device that lost sight of one must start over from a snapshot.
    pub rights_moved: bool,
    /// Storing failed: nothing of this beat happened, and the answers say so.
    pub fault: Option<Fault>,
}

pub struct Aktion<J: Journal> {
    pub(crate) journal: J,
    pub(crate) frame: Frame,
    pub(crate) config: Config,
    pub(crate) state: State,
    open: Open,
    /// Stored beats since the state was last saved.
    since_save: u32,
    /// The state in memory is not what is stored and could not be read again: nothing is done until it can.
    pub(crate) broken: bool,
}

impl<J: Journal> Aktion<J> {
    /// Take over a storage: empty, or this Aktion's.
    pub fn open(mut journal: J, frame: Frame, config: Config) -> Result<Aktion<J>, OpenError> {
        let state = State::load(&mut journal, &frame, &config)?;
        let since_save = (state.beat - state.saved.0) as u32;
        Ok(Aktion { journal, frame, config, state, open: Open::default(), since_save, broken: false })
    }

    /// The position of the newest stored entry.
    pub fn head(&self) -> u64 {
        self.state.head
    }
    /// Entries up to and including this position are no longer kept.
    pub fn floor(&self) -> u64 {
        self.state.floor
    }
    /// The world, including what the open beat has done to it.
    pub fn world(&self) -> &World {
        &self.state.world
    }
    pub fn frame(&self) -> &Frame {
        &self.frame
    }
    /// Is a beat open (something judged and not yet stored)?
    pub fn has_open(&self) -> bool {
        !self.open.answers.is_empty()
    }
    /// The storage, for the host to measure, or to break on purpose in a test.
    pub fn journal_mut(&mut self) -> &mut J {
        &mut self.journal
    }
    pub fn into_journal(self) -> J {
        self.journal
    }

    /// What `caller` is judged with now: for asking who may be told of an entry ([`Ctx::sees`]).
    pub fn ctx<'a>(&'a self, caller: &'a Caller, now: u64) -> Ctx<'a> {
        Ctx::new(&self.frame.org, &self.frame.aktion, caller, &self.state.world, now, &self.frame.limits)
    }

    /// The live Gebiete a caller may know of, and whether it may read them. A caller whose sight lost something after a beat that moved rights
    /// holds data it may no longer have.
    pub fn sight(&self, caller: &Caller, now: u64) -> BTreeMap<GebietId, bool> {
        let cx = self.ctx(caller, now);
        let live = self.state.world.gebiete.values().filter(|h| !h.deleted).map(|h| &h.value);
        live.filter(|g| cx.may(fm_rights::Action::Outline, g)).map(|g| (g.id.clone(), cx.may(fm_rights::Action::Read, g))).collect()
    }

    /// How far a Gebiet is (live marks by status).
    pub fn tally(&self, gebiet: &GebietId) -> fm_domain::Tally {
        self.state.tally(gebiet)
    }

    fn reload(&mut self) {
        match State::load(&mut self.journal, &self.frame, &self.config) {
            Ok(state) => {
                self.since_save = (state.beat - state.saved.0) as u32;
                (self.state, self.broken) = (state, false);
            }
            Err(_) => self.broken = true,
        }
    }

    /// Is the state in memory the stored one, with no beat open? Reads need that.
    pub(crate) fn settled(&mut self) -> Result<(), Reason> {
        if self.broken {
            self.reload();
        }
        if self.broken || !self.open.entries.is_empty() {
            return Err(Reason::Storage);
        }
        Ok(())
    }

    /// Judge one command of `caller` at server time `now` (ms) into the open beat. `from` is the host's name for whoever is to get the answer.
    pub fn submit(&mut self, from: u64, caller: &Caller, command: Command, now: u64) {
        let (verdict, stored) = self.judge(caller, &command, now);
        if stored {
            self.open.stored.push(self.open.answers.len());
        }
        self.open.answers.push((from, Answer { cid: command.cid, verdict }));
    }

    /// The verdict, and whether it is only true once the beat is stored.
    fn judge(&mut self, caller: &Caller, command: &Command, now: u64) -> (Verdict, bool) {
        if self.broken {
            self.reload();
            if self.broken {
                return (Verdict::rejected(Reason::Storage), false);
            }
        }
        if !validate::is_id(command.cid.as_str()) {
            return (Verdict::rejected(Reason::BadId), false);
        }
        // the same command again: the answer it got, and nothing happens twice
        let print = fingerprint(&command.body);
        let again = |fp: u64, verdict: &Verdict| if fp == print { verdict.clone() } else { Verdict::rejected(Reason::CidReused) };
        if let Some(ack) = self.open.acks.iter().find(|a| a.by == caller.principal && a.cid == command.cid) {
            return (again(ack.fp, &ack.verdict), true);
        }
        if let Some((fp, verdict)) = self.state.recent.get(&(caller.principal.clone(), command.cid.0.clone())) {
            return (again(*fp, verdict), false);
        }
        let handled = loop {
            match handle(&mut self.state.world, &mut self.state.sheets, &self.frame, caller, &mut self.state.clock, now, &command.body) {
                Ok(handled) => break handled,
                Err(gebiet) => {
                    if let Err(fault) = self.state.need(&mut self.journal, &gebiet) {
                        return (Verdict::rejected(reason_of(&fault)), false);
                    }
                }
            }
        };
        if handled.events.is_empty() {
            return (handled.verdict, false);
        }
        let first = self.state.head + self.open.entries.len() as u64 + 1;
        let entry = |(i, event): (usize, Event)| Entry { seq: first + i as u64, at: now, by: caller.principal.clone(), event };
        self.open.entries.extend(handled.events.into_iter().enumerate().map(entry));
        self.open.acks.push(Ack { by: caller.principal.clone(), cid: command.cid.clone(), fp: print, verdict: handled.verdict.clone() });
        self.open.rights_moved |= handled.rights_moved;
        (handled.verdict, true)
    }

    /// Store the open beat, as one row (with the saved state, when it is time for that), and hand out its answers.
    pub fn commit(&mut self) -> Committed {
        let open = std::mem::take(&mut self.open);
        if open.entries.is_empty() {
            return Committed { answers: open.answers, head: self.state.head, ..Committed::default() };
        }
        let beat = Beat { no: self.state.beat + 1, entries: open.entries, acks: open.acks };
        let mut puts = vec![(log_key(beat.no % self.config.ring), serde_json::to_vec(&beat).unwrap_or_default())];
        let entries = beat.entries.clone();
        self.state.take_stored(beat, &self.config, false);
        let save = self.since_save + 1 >= self.config.save_every;
        if save {
            puts.extend(self.state.save_puts(&self.frame, &self.config));
        }
        match self.journal.write(puts) {
            Ok(()) => {
                self.since_save = if save { 0 } else { self.since_save + 1 };
                if save {
                    self.state.saved();
                }
                Committed { answers: open.answers, entries, head: self.state.head, rights_moved: open.rights_moved, fault: None }
            }
            Err(fault) => {
                // what was judged did not happen: forget it and read the stored state again
                self.reload();
                let mut answers = open.answers;
                for i in open.stored {
                    answers[i].1.verdict = Verdict::rejected(reason_of(&fault));
                }
                Committed { answers, head: if self.broken { 0 } else { self.state.head }, fault: Some(fault), ..Committed::default() }
            }
        }
    }

    /// Save the state now, so that the next waking reads the world and nothing else. For the host to call before a long quiet. A beat that is
    /// open is not stored by this: commit first.
    pub fn rest(&mut self) -> Result<(), Fault> {
        if self.settled().is_err() {
            return Err(Fault::Failed("the state is not settled".into()));
        }
        if self.since_save == 0 && self.state.sheets.0.values().all(|l| l.dirty.is_empty()) {
            return Ok(());
        }
        let puts = self.state.save_puts(&self.frame, &self.config);
        self.journal.write(puts)?;
        self.state.saved();
        self.since_save = 0;
        Ok(())
    }
}
