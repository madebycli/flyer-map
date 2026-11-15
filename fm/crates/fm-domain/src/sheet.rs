//! The marks and notes of one Gebiet. Each mark is a register: of all edits of a key the one with the newest stamp is the state, whatever the order
//! and however often they arrive. A removed mark is a register too (a tombstone with the stamp of its removal), so the rule has no exception and
//! two sheets of the same Gebiet can be laid over each other ([`Sheet::merge`]) in any order.
use crate::{
    clock::OpId,
    event::Event,
    ids::NoteId,
    key::{EntityKind, Key},
    model::{Counts, Notiz},
    status::Status,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

fn is_false(flag: &bool) -> bool {
    !*flag
}

/// The state of one house or street piece: the winner of the race on its key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    pub status: Status,
    pub op: OpId,
    pub by: String,
    /// Cleaned away or handed over: `op` is then the stamp of that.
    #[serde(default, skip_serializing_if = "is_false")]
    pub removed: bool,
}

/// Live marks by status ([`Status::index`]), houses and street pieces apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tally {
    pub houses: [u32; 4],
    pub segments: [u32; 4],
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sheet {
    pub marks: BTreeMap<Key, Mark>,
    pub notes: BTreeMap<NoteId, Notiz>,
}

impl Sheet {
    /// Take the mark if its stamp is newer than what is held. `false`: it lost the race (or is the same edit again).
    pub fn put_mark(&mut self, key: &Key, mark: Mark) -> bool {
        match self.marks.get_mut(key) {
            Some(held) if held.op >= mark.op => false,
            Some(held) => {
                *held = mark;
                true
            }
            None => {
                self.marks.insert(key.clone(), mark);
                true
            }
        }
    }

    /// Take the note if its stamp is newer than what is held.
    pub fn put_note(&mut self, note: Notiz) -> bool {
        match self.notes.get_mut(&note.id) {
            Some(held) if held.rev >= note.rev => false,
            Some(held) => {
                *held = note;
                true
            }
            None => {
                self.notes.insert(note.id.clone(), note);
                true
            }
        }
    }

    fn remove_marks(&mut self, keys: &[Key], rev: &OpId, by: &str) {
        for key in keys {
            self.put_mark(key, Mark { status: Status::Open, op: rev.clone(), by: by.to_string(), removed: true });
        }
    }

    /// A note that is held and older than `rev` becomes a tombstone. (One that is not held is not made up: a note is more than its id.)
    fn remove_notes(&mut self, ids: &[NoteId], rev: &OpId) {
        for id in ids {
            if let Some(note) = self.notes.get_mut(id).filter(|n| n.rev < *rev) {
                note.rev = rev.clone();
                note.deleted = true;
                note.text.clear();
                note.flag = None;
            }
        }
    }

    /// What an event about this Gebiet's marks and notes means. `by` is who caused the entry.
    pub fn apply(&mut self, by: &str, event: &Event) {
        match event {
            Event::MarkSet { key, status, op, by: author, .. } => {
                let by = author.as_deref().unwrap_or(by).to_string();
                self.put_mark(key, Mark { status: *status, op: op.clone(), by, removed: false });
            }
            Event::MarksRemoved { keys, rev, .. } => self.remove_marks(keys, rev, by),
            Event::NoteSet { note } => {
                self.put_note(note.clone());
            }
            Event::NotesRemoved { ids, rev, .. } => self.remove_notes(ids, rev),
            Event::HandedOver { keys, notes, rev, .. } => {
                self.remove_marks(keys, rev, by);
                self.remove_notes(notes, rev);
            }
            _ => {}
        }
    }

    /// Lay another sheet of the same Gebiet over this one: per key and per note the newer stamp stays.
    pub fn merge(&mut self, other: Sheet) {
        for (key, mark) in other.marks {
            self.put_mark(&key, mark);
        }
        for note in other.notes.into_values() {
            self.put_note(note);
        }
    }

    /// The marks that are there (not removed).
    pub fn live_marks(&self) -> impl Iterator<Item = (&Key, &Mark)> {
        self.marks.iter().filter(|(_, m)| !m.removed)
    }

    pub fn tally(&self) -> Tally {
        let mut tally = Tally::default();
        for (key, mark) in self.live_marks() {
            match key.kind() {
                Some(EntityKind::House) => tally.houses[mark.status.index()] += 1,
                Some(EntityKind::Segment) => tally.segments[mark.status.index()] += 1,
                None => {}
            }
        }
        tally
    }

    /// Live marks and notes: the size of the heap a clean-up would remove.
    pub fn counts(&self) -> Counts {
        Counts { marks: self.live_marks().count() as u32, notes: self.notes.values().filter(|n| !n.deleted).count() as u32 }
    }

    /// Houses that stand completed by an edit stamped within `[from, to]` (ms; open-ended when `to` is `None`): what a Lauf has done.
    pub fn done_between(&self, from: u64, to: Option<u64>) -> u32 {
        let within = |op: &OpId| op.decode().is_some_and(|c| c.wall >= from && to.is_none_or(|end| c.wall <= end));
        self.live_marks().filter(|(key, m)| m.status == Status::Completed && key.kind() == Some(EntityKind::House) && within(&m.op)).count() as u32
    }
}
