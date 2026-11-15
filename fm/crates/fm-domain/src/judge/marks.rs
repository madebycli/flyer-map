//! Marks: edits of the status of houses and streets. The right to mark is asked once for the Gebiet; each edit is judged on its own (key, stamp).
//! The newest stamp per key wins, whatever the order or the number of deliveries: an edit that is not newer is `stale`, and says so.
use super::{sheet, validate, Judged, Recount, J};
use crate::{
    answer::{Reason, Refused},
    command::MarkIn,
    event::Event,
    key::Key,
    limits::MAX_MARKS,
    rights::Ctx,
    state::Sheets,
    world::World,
};
use fm_rights::{Action, GebietId};
use std::collections::BTreeMap;

pub(super) fn run(world: &World, sheets: &impl Sheets, cx: &Ctx, gebiet: &GebietId, marks: &[MarkIn]) -> J<Judged> {
    if marks.is_empty() {
        return Err(Reason::BadValue.into());
    }
    if marks.len() > MAX_MARKS {
        return Err(Reason::TooLarge { limit: MAX_MARKS as u32 }.into());
    }
    let held = cx.visible(world, gebiet)?;
    if held.deleted {
        return Err(Reason::Deleted.into());
    }
    cx.require(Action::Mark, &cx.gebiet_resource(&held.value))?;
    let stored = sheet(sheets, gebiet)?;
    // judge each edit on its own; of several for one key in the batch only the newest is looked at
    let mut done = Judged::default();
    let mut newest: BTreeMap<&Key, (usize, &MarkIn)> = BTreeMap::new();
    for (index, mark) in marks.iter().enumerate() {
        let refuse = |reason| Refused { index: index as u32, reason };
        if !mark.key.is_wire_valid() {
            done.refused.push(refuse(Reason::BadKey));
        } else if let Err(reason) = validate::stamp(&mark.op, cx.now, cx.limits) {
            done.refused.push(refuse(reason));
        } else if newest.get(&mark.key).is_some_and(|(_, prior)| prior.op >= mark.op) {
            done.stale += 1;
        } else {
            done.stale += u32::from(newest.insert(&mark.key, (index, mark)).is_some());
        }
    }
    // against what is held (a tombstone is held too: an edit older than the removal stays removed)
    let wall = |op: &crate::OpId| op.decode().map(|c| c.wall);
    let mut winners: Vec<&MarkIn> = Vec::new();
    let (mut new_rows, mut walls) = (0u32, Vec::new());
    for (_, mark) in newest.values() {
        match stored.marks.get(&mark.key) {
            Some(current) if current.op >= mark.op => {
                done.stale += 1;
                continue;
            }
            Some(current) => walls.extend(wall(&current.op)),
            None => new_rows += 1,
        }
        walls.extend(wall(&mark.op));
        winners.push(mark);
    }
    if new_rows > 0 && (stored.marks.len() as u32).saturating_add(new_rows) > cx.limits.max_marks_per_gebiet {
        return Err(Reason::LimitReached { limit: cx.limits.max_marks_per_gebiet }.into());
    }
    // oldest stamp first: the order in the log is the order of the race
    winners.sort_by(|a, b| a.op.cmp(&b.op));
    done.events = winners.iter().map(|m| Event::MarkSet { gebiet: gebiet.clone(), key: m.key.clone(), status: m.status, op: m.op.clone(), by: None }).collect();
    done.applied = winners.len() as u32;
    done.refused.sort_by_key(|r| r.index);
    if let (Some(lo), Some(hi)) = (walls.iter().min(), walls.iter().max()) {
        done.recount.push(Recount { gebiet: gebiet.clone(), lo: *lo, hi: *hi });
    }
    Ok(done)
}
