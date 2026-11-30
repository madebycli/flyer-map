//! The rules. `judge` looks at a command, the caller's rights and the state, and says what happens: a list of events, or a reason why nothing does.
//! It changes nothing itself, so a refused command cannot leave anything half done; [`crate::handle`] applies what was decided.
//!
//! One module per kind of command. Each one: look at the shape, ask the rights ([`Ctx`]), look at the state, list the events.
mod cleanup;
mod collect;
mod gebiet;
mod geometry;
mod gruppe;
mod lauf;
mod marks;
mod notes;
pub mod validate;

pub use lauf::{may_join, RESUME_WITHIN_MS};

use crate::{
    answer::{Reason, Refused},
    clock::{encode_clock, tick, ClockState, OpId},
    command::Body,
    event::Event,
    model::Counts,
    rights::Ctx,
    sheet::Sheet,
    state::Sheets,
    world::World,
};
use fm_rights::GebietId;

/// Why `judge` did not decide.
#[derive(Clone, Debug, PartialEq)]
pub enum No {
    /// The command is refused; nothing happens.
    Reason(Reason),
    /// The sheet of this Gebiet is needed and not held: load it and ask again.
    Sheet(GebietId),
}

impl From<Reason> for No {
    fn from(reason: Reason) -> No {
        No::Reason(reason)
    }
}

pub(crate) type J<T> = Result<T, No>;

/// Marks of a Gebiet stamped within `[lo, hi]` (ms) changed: the Läufe of the Gebiet whose window meets that span must be counted again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recount {
    pub gebiet: GebietId,
    pub lo: u64,
    pub hi: u64,
}

impl Recount {
    pub(crate) fn all(gebiet: &GebietId) -> Recount {
        Recount { gebiet: gebiet.clone(), lo: 0, hi: u64::MAX }
    }
}

/// What a command does.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Judged {
    pub events: Vec<Event>,
    /// Items that change the state.
    pub applied: u32,
    /// Items that were already there or lost the race to a newer one.
    pub stale: u32,
    /// Items of a batch refused on their own (the rest still happens).
    pub refused: Vec<Refused>,
    /// A Gebiet is deleted: what then hangs on it without an owner.
    pub orphans: Option<Counts>,
    /// The command changes who may read a Gebiet (it goes to another Gruppe).
    pub rights_moved: bool,
    pub recount: Vec<Recount>,
}

impl Judged {
    pub(crate) fn one(event: Event) -> Judged {
        Judged { events: vec![event], applied: 1, ..Judged::default() }
    }
    /// Nothing to do: the command says what already is.
    pub(crate) fn unchanged() -> Judged {
        Judged { stale: 1, ..Judged::default() }
    }
}

pub(crate) fn sheet<'s>(sheets: &'s impl Sheets, gebiet: &GebietId) -> J<&'s Sheet> {
    sheets.get(gebiet).ok_or_else(|| No::Sheet(gebiet.clone()))
}

/// The stamps that remove things. What was stamped before the server's own time is removed with one stamp of the server's clock. What is stamped
/// later than that (a device whose clock runs ahead, within the bound that is allowed) is removed with a stamp just after its own, and the
/// server's clock is not moved by it: one fast phone must not make a whole clean-up win against the honest edits of the next minutes.
pub(crate) struct Removal {
    usual: OpId,
}

impl Removal {
    pub(crate) fn new(clock: &mut ClockState, now: u64) -> Removal {
        *clock = tick(clock, now);
        Removal { usual: encode_clock(clock) }
    }

    /// The stamp that removes what `op` stamped.
    pub(crate) fn of(&self, op: &OpId) -> OpId {
        if *op < self.usual {
            return self.usual.clone();
        }
        // the last counter of a millisecond is followed by the next millisecond
        const LAST: u32 = 36u32.pow(4) - 1;
        match op.decode() {
            Some(c) if c.counter < LAST => encode_clock(&ClockState { wall: c.wall, counter: c.counter + 1, node: SERVER.into() }),
            Some(c) => encode_clock(&ClockState { wall: c.wall + 1, counter: 0, node: SERVER.into() }),
            None => self.usual.clone(),
        }
    }
}

/// The node name of the server's clock.
pub const SERVER: &str = "srv";

/// Decide one command of a caller who may enter the Aktion. `clock` is the server's own clock (it stamps what it removes).
pub fn judge(world: &World, sheets: &impl Sheets, cx: &Ctx, clock: &mut ClockState, body: &Body) -> J<Judged> {
    match body {
        Body::Marks { gebiet, marks } => marks::run(world, sheets, cx, gebiet, marks),
        Body::Note { note } => notes::run(world, sheets, cx, note),
        Body::Gruppe { gruppe } => Ok(gruppe::upsert(world, cx, gruppe)?),
        Body::GruppeRemove { id, base_rev } => Ok(gruppe::remove(world, cx, id, *base_rev)?),
        Body::Gebiet { gebiet } => Ok(gebiet::upsert(world, cx, gebiet)?),
        Body::GebietRemove { id, base_rev } => gebiet::remove(world, sheets, cx, id, *base_rev),
        Body::Collect { gebiet } => Ok(collect::take(world, cx, gebiet)?),
        Body::Release { gebiet } => Ok(collect::give_back(world, cx, gebiet)?),
        Body::RunStart { run } => lauf::start(world, sheets, cx, run),
        Body::RunUpdate { id, persons, join } => Ok(lauf::update(world, cx, id, *persons, *join)?),
        Body::RunEnd { id } => lauf::end(world, sheets, cx, id),
        Body::RunResume { id } => lauf::resume(world, sheets, cx, id),
        Body::Cleanup { gebiet, keys, expect } => cleanup::clean(world, sheets, cx, clock, gebiet, keys.as_deref(), *expect),
        Body::Move { from, to, keys } => cleanup::hand_over(world, sheets, cx, clock, from, to, keys),
        Body::MapPin { gebiet, base_rev, map } => Ok(gebiet::pin(world, cx, gebiet, *base_rev, map)?),
    }
}
