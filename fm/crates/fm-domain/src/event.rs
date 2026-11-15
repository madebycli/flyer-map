//! The log. Every change of the state of an Aktion is one numbered [`Entry`]; the state is a function of the entries alone ([`crate::apply`]).
//!
//! Every event is about one Gebiet (or about Gruppen), so that "who is told" is one question about one thing. A hand-over between two Gebiete is
//! therefore two kinds of event: the marks and notes arrive in the new Gebiet as `MarkSet` and `NoteSet`, and the old Gebiet is told what left it
//! (`HandedOver`).
use crate::{
    clock::OpId,
    ids::NoteId,
    key::Key,
    model::{Gebiet, Gruppe, Lauf, Notiz},
    status::Status,
};
use fm_rights::{GebietId, GruppeId};
use serde::{Deserialize, Serialize};

/// One thing that happened. State-carrying variants hold the whole new state of the thing they name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "kebab-case")]
pub enum Event {
    /// The winner of a race on `key` in `gebiet`. Who made it is the `by` of the entry, unless `by` here names someone else: a mark that is handed
    /// over to another Gebiet keeps its author.
    MarkSet {
        gebiet: GebietId,
        key: Key,
        status: Status,
        op: OpId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<String>,
    },
    /// Marks cleaned away. They stay as tombstones stamped `rev` by the server: an older edit that arrives later does not bring them back.
    MarksRemoved {
        gebiet: GebietId,
        keys: Vec<Key>,
        rev: OpId,
    },
    NoteSet {
        note: Notiz,
    },
    NotesRemoved {
        gebiet: GebietId,
        ids: Vec<NoteId>,
        rev: OpId,
    },
    /// Marks on `keys` and the notes `notes` left `from` for `to`. They arrive in `to` as `MarkSet` and `NoteSet`, which only those who read `to`
    /// are shown; this event is for `from`, where they become tombstones stamped `rev`.
    HandedOver {
        from: GebietId,
        to: GebietId,
        keys: Vec<Key>,
        notes: Vec<NoteId>,
        rev: OpId,
    },
    GruppeSet {
        gruppe: Gruppe,
    },
    GruppeRemoved {
        id: GruppeId,
        rev: u64,
    },
    GebietSet {
        gebiet: Gebiet,
    },
    GebietRemoved {
        id: GebietId,
        rev: u64,
    },
    Collected {
        gebiet: GebietId,
        by: String,
        at: u64,
    },
    Released {
        gebiet: GebietId,
    },
    /// A Lauf was opened, changed or recounted.
    LaufSet {
        lauf: Lauf,
    },
    /// A Lauf ended (the whole final state).
    LaufEnded {
        lauf: Lauf,
    },
}

/// A numbered event. `seq` has no gaps: it is the position in the log and the cursor of every device.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub seq: u64,
    /// Server time, ms.
    pub at: u64,
    /// The principal that caused it (an opaque label, never a name).
    pub by: String,
    pub event: Event,
}

impl Event {
    /// A short stable name, for counters (no data in it).
    pub fn kind(&self) -> &'static str {
        match self {
            Event::MarkSet { .. } => "mark-set",
            Event::MarksRemoved { .. } => "marks-removed",
            Event::NoteSet { .. } => "note-set",
            Event::NotesRemoved { .. } => "notes-removed",
            Event::HandedOver { .. } => "handed-over",
            Event::GruppeSet { .. } => "gruppe-set",
            Event::GruppeRemoved { .. } => "gruppe-removed",
            Event::GebietSet { .. } => "gebiet-set",
            Event::GebietRemoved { .. } => "gebiet-removed",
            Event::Collected { .. } => "collected",
            Event::Released { .. } => "released",
            Event::LaufSet { .. } => "lauf-set",
            Event::LaufEnded { .. } => "lauf-ended",
        }
    }

    /// The Gebiet the event is about, when it is about one (rights are decided on it); `None` for Gruppen.
    pub fn gebiet(&self) -> Option<&GebietId> {
        match self {
            Event::MarkSet { gebiet, .. }
            | Event::MarksRemoved { gebiet, .. }
            | Event::NotesRemoved { gebiet, .. }
            | Event::HandedOver { from: gebiet, .. }
            | Event::Collected { gebiet, .. }
            | Event::Released { gebiet } => Some(gebiet),
            Event::NoteSet { note } => Some(&note.gebiet),
            Event::GebietSet { gebiet } => Some(&gebiet.id),
            Event::GebietRemoved { id, .. } => Some(id),
            Event::LaufSet { lauf } | Event::LaufEnded { lauf } => Some(&lauf.gebiet),
            Event::GruppeSet { .. } | Event::GruppeRemoved { .. } => None,
        }
    }
}
