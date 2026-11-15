//! One command, from asking to done: build the caller's context, judge, apply what was decided, count the Läufe again. This is what the server
//! runs for every command, and what a device runs to show its own edits before the server has answered.
use crate::{
    answer::{Reason, Verdict, Why},
    caller::Caller,
    clock::ClockState,
    command::Body,
    event::Event,
    judge::{judge, No, Recount},
    limits::Limits,
    model::Lauf,
    rights::Ctx,
    state::{apply_event, Sheets},
    world::World,
};
use fm_rights::{AktionId, GebietId, OrgId};

/// The Aktion a command is for, and the bounds the host has set for it.
#[derive(Clone, Debug)]
pub struct Frame {
    pub org: OrgId,
    pub aktion: AktionId,
    pub limits: Limits,
}

/// What a command did.
#[derive(Clone, Debug, PartialEq)]
pub struct Handled {
    pub verdict: Verdict,
    /// What happened, in order. Empty when the command was refused or changed nothing.
    pub events: Vec<Event>,
    /// The command changed who may read a Gebiet: whoever held it may have to start over from a snapshot.
    pub rights_moved: bool,
}

impl Handled {
    fn refused(reason: Reason) -> Handled {
        Handled { verdict: Verdict::rejected(reason), events: Vec::new(), rights_moved: false }
    }
}

/// The Läufe of a Gebiet whose window meets the span, counted again from the marks: the houses that stand completed by an edit stamped within the
/// window. Counted, never added up, so a repeated delivery, an edit that arrives late or an edit undone cannot skew it.
fn recount(world: &World, sheets: &impl Sheets, span: &Recount) -> Vec<Event> {
    let Some(sheet) = sheets.get(&span.gebiet) else { return Vec::new() };
    let meets = |l: &Lauf| l.gebiet == span.gebiet && l.started_at <= span.hi && l.ended_at.is_none_or(|end| end >= span.lo);
    let mut events = Vec::new();
    for lauf in world.laeufe.values().filter(|l| meets(l)) {
        let houses = sheet.done_between(lauf.started_at, lauf.ended_at);
        if houses != lauf.houses {
            events.push(Event::LaufSet { lauf: Lauf { houses, rev: lauf.rev + 1, ..lauf.clone() } });
        }
    }
    events
}

/// Do one command of `caller` at server time `now` (ms), or refuse it. All or nothing: a refused command changed nothing.
///
/// `Err(gebiet)`: the sheet of that Gebiet is needed and not held. Nothing changed; load it and call again.
pub fn handle(
    world: &mut World,
    sheets: &mut impl Sheets,
    frame: &Frame,
    caller: &Caller,
    clock: &mut ClockState,
    now: u64,
    body: &Body,
) -> Result<Handled, GebietId> {
    if !caller.is_valid() {
        return Ok(Handled::refused(Reason::Forbidden { why: Why::NoGrant }));
    }
    let cx = Ctx::new(&frame.org, &frame.aktion, caller, world, now, &frame.limits);
    if let Err(reason) = cx.enter() {
        return Ok(Handled::refused(reason));
    }
    let mut judged = match judge(world, sheets, &cx, clock, body) {
        Ok(judged) => judged,
        Err(No::Reason(reason)) => return Ok(Handled::refused(reason)),
        Err(No::Sheet(gebiet)) => return Err(gebiet),
    };
    for event in &judged.events {
        apply_event(world, sheets, &caller.principal, event);
    }
    for span in &judged.recount {
        for event in recount(world, sheets, span) {
            apply_event(world, sheets, &caller.principal, &event);
            judged.events.push(event);
        }
    }
    let verdict = Verdict::Accepted { applied: judged.applied, stale: judged.stale, refused: judged.refused, orphans: judged.orphans };
    Ok(Handled { verdict, events: judged.events, rights_moved: judged.rights_moved })
}
