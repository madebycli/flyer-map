//! The edits of this device that the server has not confirmed, as an overlay: for every mark and note they touch, the newest pending edit.
use crate::stored::StoredOutbox;
use fm_domain::{Body, Command, GebietId, Key, MarkIn, NoteId, NoteIn};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub(crate) struct Overlay {
    pub marks: BTreeMap<GebietId, BTreeMap<Key, MarkIn>>,
    pub notes: BTreeMap<NoteId, NoteIn>,
}

impl Overlay {
    fn mark(&mut self, gebiet: &GebietId, mark: &MarkIn) {
        let held = self.marks.entry(gebiet.clone()).or_default();
        if held.get(&mark.key).is_none_or(|old| old.op < mark.op) {
            held.insert(mark.key.clone(), mark.clone());
        }
    }
    fn note(&mut self, note: &NoteIn) {
        if self.notes.get(&note.id).is_none_or(|old| old.rev < note.rev) {
            self.notes.insert(note.id.clone(), note.clone());
        }
    }
    fn command(&mut self, command: &Command) {
        match &command.body {
            Body::Marks { gebiet, marks } => marks.iter().for_each(|m| self.mark(gebiet, m)),
            Body::Note { note } => self.note(note),
            _ => {}
        }
    }

    /// Everything pending in an outbox, at whatever stage: answered and settling, sent, gathered.
    pub fn of(out: &StoredOutbox) -> Overlay {
        let mut overlay = Overlay::default();
        out.settling.iter().for_each(|(_, c)| overlay.command(c));
        out.inflight.iter().for_each(|c| overlay.command(c));
        for (gebiet, marks) in &out.marks {
            marks.values().for_each(|m| overlay.mark(gebiet, m));
        }
        out.notes.values().for_each(|n| overlay.note(n));
        overlay
    }
}

/// Is the command about the world (and not a batch of marks or a note)?
pub(crate) fn of_world(body: &Body) -> bool {
    !matches!(body, Body::Marks { .. } | Body::Note { .. })
}
