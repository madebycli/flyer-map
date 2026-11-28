//! An Aktion on the device itself (the try-out mode). Nothing here is a copy of the server: it *is* the server of an Aktion (`fm_aktion`)
//! with its live channel, kept in memory, furnished with a made-up town, a few people and their work. The person tries the app as one of
//! four roles; the others go on working while they watch, so that what is live looks live.
mod furnish;
mod map;
mod others;
mod people;

pub use people::Persona;

use fm_aktion::{Aktion, Channel, Config, MemJournal, Out};
use fm_domain::{AktionId, Caller, Frame, GebietId, Limits, OrgId, Reason};
use fm_protocol::{ClientFrame, ClientMsg, Invite, Person, ServerMsg, SheetPage, Snapshot};

/// The beat of the try-out server. Shorter than a real one: nobody pays for it, and waiting teaches nothing.
pub const PACE_MS: u32 = 1_500;
/// The connection of the person; the others have theirs from 2 on.
const ME: u64 = 1;

pub fn org() -> OrgId {
    OrgId::new("probe")
}
pub fn aktion() -> AktionId {
    AktionId::new("probe")
}
pub fn frame() -> Frame {
    Frame { org: org(), aktion: aktion(), limits: Limits::default() }
}

pub struct Local {
    pub(crate) server: Aktion<MemJournal>,
    pub(crate) channel: Channel,
    me: Caller,
    connected: bool,
    pub(crate) people: Vec<Person>,
    pub(crate) invites: Vec<Invite>,
    pub(crate) others: Vec<others::Other>,
    pub(crate) dice: u64,
    pub(crate) cids: u64,
    /// The pieces of map, by name: what R2 holds for the real edge.
    pub(crate) pieces: std::collections::BTreeMap<String, Vec<u8>>,
}

impl Local {
    /// A furnished Aktion at time `now` (ms), tried as `persona`.
    pub fn new(persona: Persona, now: u64) -> Local {
        let server = Aktion::open(MemJournal::default(), frame(), Config::default()).expect("an empty journal opens");
        let people = people::cast();
        let me = people::caller_of(&people, persona.principal());
        let mut local = Local {
            server,
            channel: Channel::new(PACE_MS),
            me,
            connected: false,
            people,
            invites: Vec::new(),
            others: Vec::new(),
            dice: now | 1,
            cids: 0,
            pieces: Default::default(),
        };
        furnish::furnish(&mut local, now);
        local
    }

    pub fn me(&self) -> &Caller {
        &self.me
    }

    fn mine(&mut self, outs: Vec<Out>) -> Vec<ServerMsg> {
        let mut down = Vec::new();
        for out in outs {
            match out {
                Out::Send(ME, msg) => down.push(msg),
                Out::Close(ME) => self.connected = false,
                _ => {}
            }
        }
        down
    }

    pub fn is_connected(&self) -> bool {
        self.connected
    }

    /// The device opens the channel.
    pub fn connect(&mut self, now: u64) -> Vec<ServerMsg> {
        self.channel.disconnect(ME);
        self.connected = true;
        let outs = self.channel.connect(&self.server, ME, self.me.clone(), now);
        self.mine(outs)
    }

    pub fn disconnect(&mut self) {
        self.channel.disconnect(ME);
        self.connected = false;
    }

    /// A frame of the device.
    pub fn send(&mut self, msg: ClientMsg, now: u64) -> Vec<ServerMsg> {
        if !self.connected {
            return Vec::new();
        }
        let outs = self.channel.frame(&mut self.server, ME, ClientFrame::new(msg), now);
        self.mine(outs)
    }

    /// A beat: the others do a little work, then everything gathered is stored and told.
    pub fn beat(&mut self, now: u64) -> Vec<ServerMsg> {
        others::work(self, now);
        let outs = self.channel.commit(&mut self.server, now);
        self.mine(outs)
    }

    pub fn snapshot(&mut self, now: u64) -> Result<Snapshot, Reason> {
        let outs = self.channel.commit(&mut self.server, now);
        let _ = self.mine(outs);
        self.server.snapshot(&self.me, now)
    }

    pub fn sheet(&mut self, gebiet: &GebietId, now: u64) -> Result<SheetPage, Reason> {
        let outs = self.channel.commit(&mut self.server, now);
        let _ = self.mine(outs);
        self.server.sheet(&self.me, gebiet, now)?.page().ok_or(Reason::Storage)
    }

    pub(crate) fn roll(&mut self, below: u64) -> u64 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 7;
        self.dice ^= self.dice << 17;
        self.dice % below.max(1)
    }

    pub(crate) fn next_cid(&mut self, who: &str) -> fm_domain::CommandId {
        self.cids += 1;
        fm_domain::CommandId::new(format!("{who}-{}", self.cids))
    }
}
