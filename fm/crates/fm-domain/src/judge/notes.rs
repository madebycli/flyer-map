//! Notes: a flag and/or a short text on a house, a street piece or a whole Gebiet, or a Sonder-Marker on a house or a street piece. One note is
//! one register, won by the newest stamp; deleting is an edit like any other.
use super::{sheet, validate, Judged, J};
use crate::{
    answer::Reason,
    command::NoteIn,
    event::Event,
    model::Notiz,
    note::{clean_pin, clean_text, is_note_key},
    rights::Ctx,
    state::Sheets,
    world::World,
};
use fm_rights::Action;

pub(super) fn run(world: &World, sheets: &impl Sheets, cx: &Ctx, input: &NoteIn) -> J<Judged> {
    validate::id(input.id.as_str())?;
    if !is_note_key(input.key.as_str()) {
        return Err(Reason::BadKey.into());
    }
    // a note on a whole Gebiet is a note on the Gebiet it is in
    if input.key.as_str().strip_prefix("a:").is_some_and(|area| area != input.gebiet.as_str()) {
        return Err(Reason::BadKey.into());
    }
    validate::stamp(&input.rev, cx.now, cx.limits)?;
    let text = clean_text(&input.text);
    // a Sonder-Marker sits at a house or on a street, and has a title
    let pin = match &input.pin {
        Some(_) if input.key.kind().is_none() => return Err(Reason::BadKey.into()),
        Some(pin) => Some(clean_pin(pin).ok_or(Reason::BadText)?),
        None => None,
    };
    if !input.deleted && input.flag.is_none() && pin.is_none() && text.is_empty() {
        return Err(Reason::BadText.into());
    }
    let held = cx.visible(world, &input.gebiet)?;
    if held.deleted {
        return Err(Reason::Deleted.into());
    }
    cx.require(Action::Annotate, &cx.gebiet_resource(&held.value))?;
    let stored = sheet(sheets, &input.gebiet)?;
    match stored.notes.get(&input.id) {
        // a note stays what it was made as: on its key, a Sonder-Marker or not
        Some(note) if note.key != input.key || (!input.deleted && note.pin.is_some() != pin.is_some()) => return Err(Reason::Exists.into()),
        Some(note) if note.rev >= input.rev => return Ok(Judged::unchanged()),
        Some(_) => {}
        None => {
            if stored.notes.len() as u32 >= cx.limits.max_notes_per_gebiet {
                return Err(Reason::LimitReached { limit: cx.limits.max_notes_per_gebiet }.into());
            }
        }
    }
    let (flag, text, pin) = if input.deleted { (None, String::new(), None) } else { (input.flag, text, pin) };
    let note = Notiz {
        id: input.id.clone(),
        key: input.key.clone(),
        gebiet: input.gebiet.clone(),
        flag,
        text,
        rev: input.rev.clone(),
        deleted: input.deleted,
        by: cx.principal.to_string(),
        pin,
    };
    Ok(Judged::one(Event::NoteSet { note }))
}
