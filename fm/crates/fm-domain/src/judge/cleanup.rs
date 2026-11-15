//! Removing marks and notes for good, and handing them from one Gebiet to another. Both leave tombstones stamped by the server, each later than
//! the stamp it removes ([`Removal`]): an edit that was known then cannot bring the removed thing back, in whatever order it arrives.
use super::{sheet, Judged, Recount, Removal, J};
use crate::{
    answer::Reason,
    clock::{ClockState, OpId},
    event::Event,
    ids::NoteId,
    key::Key,
    limits::MAX_KEYS,
    model::{Counts, Notiz},
    note::is_note_key,
    rights::Ctx,
    sheet::{Mark, Sheet},
    state::Sheets,
    world::World,
};
use fm_rights::{Action, GebietId};
use std::collections::{BTreeMap, BTreeSet};

fn distinct(keys: &[Key], accepts: impl Fn(&Key) -> bool) -> Result<BTreeSet<&Key>, Reason> {
    if keys.is_empty() {
        return Err(Reason::BadValue);
    }
    if keys.len() > MAX_KEYS {
        return Err(Reason::TooLarge { limit: MAX_KEYS as u32 });
    }
    if !keys.iter().all(accepts) {
        return Err(Reason::BadKey);
    }
    Ok(keys.iter().collect())
}

/// The live marks and notes of a sheet that sit on `keys` (all of them when `keys` is `None`).
fn found<'s>(sheet: &'s Sheet, keys: Option<&BTreeSet<&Key>>) -> (Vec<(&'s Key, &'s Mark)>, Vec<&'s Notiz>) {
    let wanted = |key: &Key| keys.is_none_or(|set| set.contains(key));
    (sheet.live_marks().filter(|(key, _)| wanted(key)).collect(), sheet.notes.values().filter(|n| !n.deleted && wanted(&n.key)).collect())
}

/// What is removed, by the stamp that removes it (nearly always one stamp for all).
fn by_stamp(removal: &Removal, marks: &[(&Key, &Mark)], notes: &[&Notiz]) -> BTreeMap<OpId, (Vec<Key>, Vec<NoteId>)> {
    let mut groups: BTreeMap<OpId, (Vec<Key>, Vec<NoteId>)> = BTreeMap::new();
    for (key, mark) in marks {
        groups.entry(removal.of(&mark.op)).or_default().0.push((*key).clone());
    }
    for note in notes {
        groups.entry(removal.of(&note.rev)).or_default().1.push(note.id.clone());
    }
    groups
}

/// Remove marks and notes of a Gebiet. Without `keys`: every orphan of a deleted Gebiet; with `keys`: those on these keys, of a live or deleted
/// Gebiet. `expect` must be what would be removed now: the person has seen the numbers and agreed to them.
pub(super) fn clean(
    world: &World,
    sheets: &impl Sheets,
    cx: &Ctx,
    clock: &mut ClockState,
    gebiet: &GebietId,
    keys: Option<&[Key]>,
    expect: Counts,
) -> J<Judged> {
    let held = cx.visible(world, gebiet)?;
    cx.require(Action::DrawArea, &cx.gebiet_resource(&held.value))?;
    let wanted = match keys {
        None if !held.deleted => return Err(Reason::NotDeleted.into()),
        None => None,
        Some(list) => Some(distinct(list, |k| k.is_wire_valid() || is_note_key(k.as_str()))?),
    };
    let (marks, notes) = found(sheet(sheets, gebiet)?, wanted.as_ref());
    let would = Counts { marks: marks.len() as u32, notes: notes.len() as u32 };
    if would != expect {
        return Err(Reason::ConfirmMismatch { marks: would.marks, notes: would.notes }.into());
    }
    if would == Counts::default() {
        return Ok(Judged::unchanged());
    }
    let mut events = Vec::new();
    for (rev, (keys, ids)) in by_stamp(&Removal::new(clock, cx.now), &marks, &notes) {
        events.extend(keys.chunks(MAX_KEYS).map(|c| Event::MarksRemoved { gebiet: gebiet.clone(), keys: c.to_vec(), rev: rev.clone() }));
        events.extend(ids.chunks(MAX_KEYS).map(|c| Event::NotesRemoved { gebiet: gebiet.clone(), ids: c.to_vec(), rev: rev.clone() }));
    }
    Ok(Judged { events, applied: would.marks + would.notes, recount: vec![Recount::all(gebiet)], ..Judged::default() })
}

/// Give the marks and notes on `keys` that are in `from` to `to`. A mark keeps its stamp and its author.
pub(super) fn hand_over(world: &World, sheets: &impl Sheets, cx: &Ctx, clock: &mut ClockState, from: &GebietId, to: &GebietId, keys: &[Key]) -> J<Judged> {
    if from == to {
        return Err(Reason::BadValue.into());
    }
    let keys = distinct(keys, Key::is_wire_valid)?;
    let (source, target) = (cx.visible(world, from)?, cx.visible(world, to)?);
    cx.require(Action::DrawArea, &cx.gebiet_resource(&source.value))?;
    cx.require(Action::DrawArea, &cx.gebiet_resource(&target.value))?;
    if target.deleted {
        return Err(Reason::Deleted.into());
    }
    if source.value.art != target.value.art {
        return Err(Reason::WrongArt.into());
    }
    let (old, new) = (sheet(sheets, from)?, sheet(sheets, to)?);
    let (marks, notes) = found(old, Some(&keys));
    let fits = |held: usize, more: usize, limit: u32| (held as u32).saturating_add(more as u32) <= limit;
    if !fits(new.marks.len(), marks.len(), cx.limits.max_marks_per_gebiet) {
        return Err(Reason::LimitReached { limit: cx.limits.max_marks_per_gebiet }.into());
    }
    if !fits(new.notes.len(), notes.len(), cx.limits.max_notes_per_gebiet) {
        return Err(Reason::LimitReached { limit: cx.limits.max_notes_per_gebiet }.into());
    }
    let (applied, stale) = ((marks.len() + notes.len()) as u32, (keys.len() - marks.len()) as u32);
    if applied == 0 {
        return Ok(Judged { stale, ..Judged::default() });
    }
    let arrive =
        |(key, m): &(&Key, &Mark)| Event::MarkSet { gebiet: to.clone(), key: (*key).clone(), status: m.status, op: m.op.clone(), by: Some(m.by.clone()) };
    let mut events: Vec<Event> = marks.iter().map(arrive).collect();
    events.extend(notes.iter().map(|n| Event::NoteSet { note: Notiz { gebiet: to.clone(), ..(*n).clone() } }));
    for (rev, (keys, ids)) in by_stamp(&Removal::new(clock, cx.now), &marks, &notes) {
        for part in 0..keys.len().max(ids.len()).div_ceil(MAX_KEYS) {
            let (keys, notes) =
                (keys.iter().skip(part * MAX_KEYS).take(MAX_KEYS).cloned().collect(), ids.iter().skip(part * MAX_KEYS).take(MAX_KEYS).cloned().collect());
            events.push(Event::HandedOver { from: from.clone(), to: to.clone(), keys, notes, rev: rev.clone() });
        }
    }
    Ok(Judged { events, applied, stale, recount: vec![Recount::all(from), Recount::all(to)], ..Judged::default() })
}
