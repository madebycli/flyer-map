//! Läufe: shared outings in one Gebiet. One at a time per Gebiet; what it has done is counted from the marks (see `handle::recount`).
use super::{sheet, validate, Judged, J};
use crate::{
    answer::Reason,
    command::LaufIn,
    event::Event,
    ids::LaufId,
    limits::MAX_PERSONS,
    model::{Join, Lauf, LaufStatus},
    rights::Ctx,
    state::Sheets,
    world::World,
};
use fm_rights::{Action, Resource};

fn active(lauf: &Lauf) -> bool {
    lauf.status == LaufStatus::Active
}

/// The Lauf and the Gebiet it is in, as the thing the right is asked about. A Lauf in a Gebiet the caller may not know of is not there.
fn find<'w>(world: &'w World, cx: &Ctx, id: &LaufId) -> Result<(&'w Lauf, Resource), Reason> {
    validate::id(id.as_str())?;
    let lauf = world.laeufe.get(id).ok_or(Reason::NotFound)?;
    let held = cx.visible(world, &lauf.gebiet)?;
    Ok((lauf, cx.gebiet_resource(&held.value)))
}

/// Whether the caller may be in the Lauf, that is: tell the others they are out with it while they mark. It must be under way, the caller must
/// be allowed to mark in its Gebiet, and a closed Lauf is its opener's alone. The server asks this before it tells anyone; a device before it
/// offers to join.
pub fn may_join(world: &World, cx: &Ctx, id: &LaufId) -> Result<(), Reason> {
    let (lauf, resource) = find(world, cx, id)?;
    if !active(lauf) {
        return Err(Reason::RunEnded);
    }
    cx.require(Action::Mark, &resource)?;
    if lauf.join == Join::Closed && lauf.by != cx.principal {
        return Err(Reason::Forbidden { why: crate::Why::NoGrant });
    }
    Ok(())
}

pub(super) fn start(world: &World, sheets: &impl Sheets, cx: &Ctx, input: &LaufIn) -> J<Judged> {
    validate::id(input.id.as_str())?;
    if input.persons > MAX_PERSONS {
        return Err(Reason::BadValue.into());
    }
    let held = cx.visible(world, &input.gebiet)?;
    cx.require(Action::StartRun, &cx.gebiet_resource(&held.value))?;
    if held.deleted {
        return Err(Reason::Deleted.into());
    }
    if world.laeufe.contains_key(&input.id) {
        return Err(Reason::Exists.into());
    }
    if world.laeufe.values().any(|l| active(l) && l.gebiet == input.gebiet) {
        return Err(Reason::RunActive.into());
    }
    if world.laeufe.values().filter(|l| active(l)).count() as u32 >= cx.limits.max_active_runs {
        return Err(Reason::LimitReached { limit: cx.limits.max_active_runs }.into());
    }
    let houses = sheet(sheets, &input.gebiet)?.done_between(cx.now, None);
    let lauf = Lauf {
        id: input.id.clone(),
        gebiet: input.gebiet.clone(),
        persons: input.persons,
        join: input.join,
        status: LaufStatus::Active,
        started_at: cx.now,
        ended_at: None,
        houses,
        by: cx.principal.to_string(),
        rev: 1,
    };
    Ok(Judged::one(Event::LaufSet { lauf }))
}

pub(super) fn update(world: &World, cx: &Ctx, id: &LaufId, persons: Option<u16>, join: Option<Join>) -> Result<Judged, Reason> {
    let (lauf, resource) = find(world, cx, id)?;
    cx.require(Action::StartRun, &resource)?;
    if persons.is_some_and(|n| n > MAX_PERSONS) {
        return Err(Reason::BadValue);
    }
    if !active(lauf) {
        return Err(Reason::RunEnded);
    }
    let (persons, join) = (persons.unwrap_or(lauf.persons), join.unwrap_or(lauf.join));
    if persons == lauf.persons && join == lauf.join {
        return Ok(Judged::unchanged());
    }
    Ok(Judged::one(Event::LaufSet { lauf: Lauf { persons, join, rev: lauf.rev + 1, ..lauf.clone() } }))
}

pub(super) fn end(world: &World, sheets: &impl Sheets, cx: &Ctx, id: &LaufId) -> J<Judged> {
    let (lauf, resource) = find(world, cx, id)?;
    cx.require(Action::StartRun, &resource)?;
    if !active(lauf) {
        return Err(Reason::RunEnded.into());
    }
    let ended_at = cx.now.max(lauf.started_at);
    let houses = sheet(sheets, &lauf.gebiet)?.done_between(lauf.started_at, Some(ended_at));
    let ended = Lauf { status: LaufStatus::Ended, ended_at: Some(ended_at), houses, rev: lauf.rev + 1, ..lauf.clone() };
    Ok(Judged::one(Event::LaufEnded { lauf: ended }))
}

/// How long after its end a Lauf can be gone on with (ms): a day.
pub const RESUME_WITHIN_MS: u64 = 24 * 60 * 60 * 1000;

/// Go on with an ended Lauf: who may start one in its Gebiet, within a day of its end, while no other runs there.
pub(super) fn resume(world: &World, sheets: &impl Sheets, cx: &Ctx, id: &LaufId) -> J<Judged> {
    let (lauf, resource) = find(world, cx, id)?;
    cx.require(Action::StartRun, &resource)?;
    if active(lauf) {
        return Err(Reason::RunActive.into());
    }
    if lauf.ended_at.is_none_or(|end| cx.now.saturating_sub(end) > RESUME_WITHIN_MS) {
        return Err(Reason::RunEnded.into());
    }
    if world.laeufe.values().any(|l| active(l) && l.gebiet == lauf.gebiet) {
        return Err(Reason::RunActive.into());
    }
    if world.laeufe.values().filter(|l| active(l)).count() as u32 >= cx.limits.max_active_runs {
        return Err(Reason::LimitReached { limit: cx.limits.max_active_runs }.into());
    }
    let houses = sheet(sheets, &lauf.gebiet)?.done_between(lauf.started_at, None);
    let going = Lauf { status: LaufStatus::Active, ended_at: None, houses, rev: lauf.rev + 1, ..lauf.clone() };
    Ok(Judged::one(Event::LaufSet { lauf: going }))
}
