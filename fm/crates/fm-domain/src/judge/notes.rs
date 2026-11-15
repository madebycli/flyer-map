//! Notes: a flag and/or a short text on a house, a street piece or a whole Gebiet. One note is one register, won by the newest stamp; deleting is
//! an edit like any other.
use super::{sheet, validate, Judged, J};
use crate::{
    answer::Reason,
    command::NoteIn,
    event::Event,
    model::Notiz,
    note::{clean_text, is_note_key},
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
    if !input.deleted && input.flag.is_none() && text.is_empty() {
        return Err(Reason::BadText.into());
    }
    let held = cx.visible(world, &input.gebiet)?;
    if held.deleted {
        return Err(Reason::Deleted.into());
    }
    cx.require(Action::Annotate, &cx.gebiet_resource(&held.value))?;
    let stored = sheet(sheets, &input.gebiet)?;
    match stored.notes.get(&input.id) {
        Some(note) if note.key != input.key => return Err(Reason::Exists.into()),
        Some(note) if note.rev >= input.rev => return Ok(Judged::unchanged()),
        Some(_) => {}
        None => {
            if stored.notes.len() as u32 >= cx.limits.max_notes_per_gebiet {
                return Err(Reason::LimitReached { limit: cx.limits.max_notes_per_gebiet }.into());
            }
        }
    }
    let (flag, text) = if input.deleted { (None, String::new()) } else { (input.flag, text) };
    let note = Notiz {
        id: input.id.clone(),
        key: input.key.clone(),
        gebiet: input.gebiet.clone(),
        flag,
        text,
        rev: input.rev.clone(),
        deleted: input.deleted,
        by: cx.principal.to_string(),
    };
    Ok(Judged::one(Event::NoteSet { note }))
}
