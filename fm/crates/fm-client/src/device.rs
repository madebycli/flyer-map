//! The device's side of one Aktion: its state, and what a person does to it.
use crate::{
    pending::{of_world, Overlay},
    stored::{StoredBase, StoredOutbox},
    Config,
};
use fm_domain::{
    clock::{decode_clock, encode_clock, tick, ClockState},
    handle,
    judge::{validate, SERVER},
    note::{clean_pin, clean_text, is_note_key, Flag, Pin},
    Body, Caller, Command, CommandId, Ctx, Entry, Frame, GebietId, Key, MarkIn, NoteId, NoteIn, Reason, Sheet, Sheets, Status, World,
};
use fm_protocol::{ClientMsg, Online};
use fm_rights::Action;
use std::collections::{BTreeMap, BTreeSet};

/// What the host is to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    /// Open the channel; say [`Device::connected`] when it is open and [`Device::disconnected`] when it fails or closes.
    Connect,
    Send(ClientMsg),
    /// Fetch the snapshot; hand it to [`Device::got_snapshot`]. What is not brought is asked for again after a while.
    FetchSnapshot,
    /// Fetch the sheet of a Gebiet; hand it to [`Device::got_sheet`].
    FetchSheet(GebietId),
    /// The outbox changed: store [`Device::outbox`] now.
    SaveOutbox,
    /// The confirmed copy changed: store [`Device::base`] soon.
    SaveBase,
    Tell(Notice),
}

/// What the person is to know.
#[derive(Clone, Debug, PartialEq)]
pub enum Notice {
    /// A command was refused for good; what it showed is gone from the view. `body` is what was asked, so that the person can be told what.
    Rejected { cid: CommandId, body: Body, reason: Reason },
    /// One mark of a batch was refused on its own.
    Refused { gebiet: GebietId, key: Key, reason: Reason },
    /// The server speaks another version of the protocol: the app must be updated. Edits are kept.
    Update,
    /// The person may no longer enter this Aktion.
    Shut,
    /// The server has used up its day: edits are kept and sent later.
    Later,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Link {
    /// Not connected; try again at `retry_at`, and wait `wait` longer after the next failure.
    Down { retry_at: u64, wait: u64 },
    /// The channel is being opened, or is open and has not said hello.
    Connecting,
    /// Greeted, and waiting for a snapshot before the feed can start.
    Greeted,
    /// The feed runs.
    Live,
}

/// Sheets that can be read and not written: for judging a command ahead of the server without touching the confirmed copy.
struct Looking<'a>(&'a BTreeMap<GebietId, Sheet>);

impl Sheets for Looking<'_> {
    fn get(&self, gebiet: &GebietId) -> Option<&Sheet> {
        self.0.get(gebiet)
    }
    fn get_mut(&mut self, _: &GebietId) -> Option<&mut Sheet> {
        None
    }
}

pub struct Device {
    pub(crate) frame: Frame,
    pub(crate) me: Caller,
    /// The name of this device in its stamps and command ids.
    pub(crate) node: String,
    pub(crate) config: Config,
    pub(crate) base: StoredBase,
    pub(crate) out: StoredOutbox,
    pub(crate) overlay: Overlay,
    /// The world with the pending world commands judged ahead.
    pub(crate) seen: World,
    /// Gebiete whose sheet is being fetched, and the entries about them that came meanwhile.
    pub(crate) opening: BTreeMap<GebietId, Vec<Entry>>,
    /// Let go by the person while a pending command may still need them (the rules of some commands read the sheet): kept until nothing is
    /// pending, so that what such a command does stays shown.
    pub(crate) closing: BTreeSet<GebietId>,
    /// What was asked of the host and not answered, and when: `None` is the snapshot.
    pub(crate) asked: BTreeMap<Option<GebietId>, u64>,
    pub(crate) link: Link,
    pub(crate) fresh: bool,
    pub(crate) pace_ms: u32,
    /// Server time minus device time.
    pub(crate) offset: i64,
    pub(crate) last_slot: u64,
    /// Nothing is sent before this time (the server asked for patience).
    pub(crate) hold_until: u64,
    /// What was sent and not answered must be sent again (after a reconnect, or after the server could not store it).
    pub(crate) resend: bool,
    /// When the oldest command that is still unanswered was (last) sent.
    pub(crate) sent_at: u64,
    pub(crate) online: Vec<Online>,
    /// The Lauf the person is out with on this device: said to the others while connected (Plan 064 N5).
    pub(crate) lauf: Option<fm_domain::LaufId>,
    pub(crate) shut: bool,
}

impl Device {
    /// A device for `me` in the Aktion of `frame`. `node` names the device (1 to 40 characters of an id); `base` and `out` are what was stored
    /// when the app last ran, if anything.
    pub fn new(frame: Frame, me: Caller, node: &str, config: Config, base: Option<StoredBase>, out: Option<StoredOutbox>, now: u64) -> Device {
        let fresh = base.is_none();
        let out = out.unwrap_or_default();
        let mut device = Device {
            overlay: Overlay::of(&out),
            link: Link::Down { retry_at: now, wait: config.retry_ms },
            frame,
            me,
            node: node.to_string(),
            config,
            base: base.unwrap_or_default(),
            out,
            seen: World::default(),
            opening: BTreeMap::new(),
            closing: BTreeSet::new(),
            asked: BTreeMap::new(),
            fresh,
            pace_ms: 4_000,
            offset: 0,
            last_slot: 0,
            hold_until: 0,
            resend: false,
            sent_at: 0,
            online: Vec::new(),
            lauf: None,
            shut: false,
        };
        device.look_ahead(now);
        device
    }

    /// The server's time, as far as the device knows it.
    pub(crate) fn server_time(&self, now: u64) -> u64 {
        now.saturating_add_signed(self.offset)
    }

    /// The next stamp of this device.
    fn stamp(&mut self, now: u64) -> fm_domain::OpId {
        let state = self.out.clock.as_ref().and_then(|c| decode_clock(c.as_str())).unwrap_or(ClockState { wall: 0, counter: 0, node: self.node.clone() });
        let next = encode_clock(&tick(&state, self.server_time(now)));
        self.out.clock = Some(next.clone());
        next
    }

    pub(crate) fn ctx(&self, now: u64) -> Ctx<'_> {
        Ctx::new(&self.frame.org, &self.frame.aktion, &self.me, &self.seen, self.server_time(now), &self.frame.limits)
    }

    /// Judge the pending world commands ahead of the server, on a copy of the confirmed world. A command the rules refuse now simply does not
    /// show; whether it stands is the server's to say.
    pub(crate) fn look_ahead(&mut self, now: u64) {
        let mut seen = self.base.world.clone();
        let mut clock = ClockState { wall: 0, counter: 0, node: SERVER.into() };
        let pending = self.out.settling.iter().map(|(_, c)| c).chain(&self.out.inflight).chain(&self.out.queue);
        for command in pending.filter(|c| of_world(&c.body)) {
            let _ = handle(&mut seen, &mut Looking(&self.base.sheets), &self.frame, &self.me, &mut clock, self.server_time(now), &command.body);
        }
        self.seen = seen;
        // nothing is pending any more that could need a sheet the person let go: now it goes
        if !self.closing.is_empty() && !self.world_pending() {
            for g in std::mem::take(&mut self.closing) {
                self.base.sheets.remove(&g);
            }
        }
    }

    /// Is a command of the world still on its way (queued, sent, or answered and not yet in the copy)?
    fn world_pending(&self) -> bool {
        self.out.settling.iter().map(|(_, c)| c).chain(&self.out.inflight).chain(&self.out.queue).any(|c| of_world(&c.body))
    }

    pub(crate) fn relay(&mut self) {
        self.overlay = Overlay::of(&self.out);
    }

    /// Set the status of a house or street piece. Shows at once; goes to the server with the next beat.
    pub fn mark(&mut self, gebiet: &GebietId, key: &Key, status: Status, now: u64) -> Result<Vec<Do>, Reason> {
        if !key.is_wire_valid() {
            return Err(Reason::BadKey);
        }
        let cx = self.ctx(now);
        let held = cx.visible(&self.seen, gebiet)?;
        if held.deleted {
            return Err(Reason::Deleted);
        }
        cx.require(Action::Mark, &cx.gebiet_resource(&held.value))?;
        let mark = MarkIn { key: key.clone(), status, op: self.stamp(now) };
        self.out.marks.entry(gebiet.clone()).or_default().insert(key.clone(), mark);
        self.relay();
        Ok(vec![Do::SaveOutbox])
    }

    /// Write, change or delete a note (with `pin`, a Sonder-Marker whose hint is the text). `id` is `None` for a new one; the id it got is
    /// returned.
    #[allow(clippy::too_many_arguments)]
    pub fn note(
        &mut self,
        id: Option<NoteId>,
        gebiet: &GebietId,
        key: &Key,
        flag: Option<Flag>,
        text: &str,
        pin: Option<&Pin>,
        deleted: bool,
        now: u64,
    ) -> Result<(NoteId, Vec<Do>), Reason> {
        if !is_note_key(key.as_str()) || (pin.is_some() && key.kind().is_none()) {
            return Err(Reason::BadKey);
        }
        let text = clean_text(text);
        let pin = match pin {
            Some(p) => Some(clean_pin(p).ok_or(Reason::BadText)?),
            None => None,
        };
        if !deleted && flag.is_none() && pin.is_none() && text.is_empty() {
            return Err(Reason::BadText);
        }
        let cx = self.ctx(now);
        let held = cx.visible(&self.seen, gebiet)?;
        if held.deleted {
            return Err(Reason::Deleted);
        }
        cx.require(Action::Annotate, &cx.gebiet_resource(&held.value))?;
        let rev = self.stamp(now);
        let id = id.unwrap_or_else(|| NoteId::new(rev.as_str()));
        self.out.notes.insert(id.clone(), NoteIn { id: id.clone(), key: key.clone(), gebiet: gebiet.clone(), flag, text, rev, deleted, pin });
        self.relay();
        Ok((id, vec![Do::SaveOutbox]))
    }

    /// Any other command (a Gebiet drawn, a Lauf started, …). It is judged ahead for the view and sent with the next beat; the id is how the
    /// answer will name it.
    pub fn act(&mut self, body: Body, now: u64) -> (CommandId, Vec<Do>) {
        self.out.next_cid += 1;
        let cid = CommandId::new(format!("{}-{}", self.node, self.out.next_cid));
        self.out.queue.push(Command { cid: cid.clone(), body });
        self.relay();
        self.look_ahead(now);
        (cid, vec![Do::SaveOutbox])
    }

    /// Would the rules take this command now, as far as this device knows? For telling the person at once (a Gebiet that overlaps another, a
    /// name that is taken); the server decides. A command about a sheet this device does not hold is not judged here.
    pub fn check(&self, body: &Body, now: u64) -> Result<(), Reason> {
        let mut world = self.seen.clone();
        let mut clock = ClockState { wall: 0, counter: 0, node: SERVER.into() };
        match handle(&mut world, &mut Looking(&self.base.sheets), &self.frame, &self.me, &mut clock, self.server_time(now), body) {
            Ok(handled) => match handled.verdict {
                fm_domain::Verdict::Rejected { reason } => Err(reason),
                fm_domain::Verdict::Accepted { .. } => Ok(()),
            },
            Err(_) => Ok(()),
        }
    }

    /// Start to hold the marks and notes of a Gebiet (the person opened it).
    pub fn open(&mut self, gebiet: &GebietId, now: u64) -> Vec<Do> {
        self.closing.remove(gebiet);
        if self.base.sheets.contains_key(gebiet) || self.opening.contains_key(gebiet) || validate::id(gebiet.as_str()).is_err() {
            return Vec::new();
        }
        self.opening.insert(gebiet.clone(), Vec::new());
        self.asked.insert(Some(gebiet.clone()), now);
        vec![Do::FetchSheet(gebiet.clone())]
    }

    /// Let the marks and notes of a Gebiet go (it is no longer shown). Pending edits in it stay pending.
    pub fn close(&mut self, gebiet: &GebietId) -> Vec<Do> {
        self.opening.remove(gebiet);
        self.asked.remove(&Some(gebiet.clone()));
        if self.base.sheets.contains_key(gebiet) && self.world_pending() {
            self.closing.insert(gebiet.clone());
            return Vec::new();
        }
        if self.base.sheets.remove(gebiet).is_some() {
            return vec![Do::SaveBase];
        }
        Vec::new()
    }

    /// The host asked for a sheet (or, with `None`, the snapshot) and the server said no. A sheet the person may not read is no longer asked
    /// for; without access to the Aktion the device stops. Any other failure needs no word: what was not brought is asked for again.
    pub fn refused(&mut self, what: Option<&GebietId>, reason: &Reason) -> Vec<Do> {
        match (what, reason) {
            (Some(gebiet), Reason::Forbidden { .. } | Reason::NotFound) => {
                self.opening.remove(gebiet);
                self.asked.remove(&Some(gebiet.clone()));
                Vec::new()
            }
            (None, Reason::Forbidden { .. }) => {
                self.shut = true;
                vec![Do::Tell(Notice::Shut)]
            }
            _ => Vec::new(),
        }
    }

    /// The Gebiete whose sheet is held or being fetched.
    pub fn opened(&self) -> BTreeSet<&GebietId> {
        self.base.sheets.keys().chain(self.opening.keys()).collect()
    }
}
