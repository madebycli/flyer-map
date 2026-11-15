//! What a device reads: the world as it may see it, a sheet, the entries it missed.
use fm_domain::{block::Part, Entry, GebietId, Sheet, Tally, World};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The start: the world as this caller may see it (nothing deleted, nothing of a Gebiet it may not know of), and how far each Gebiet is, so that
/// an overview needs no marks. `head` is the position of the log it is taken at.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub head: u64,
    /// Entries up to and including this position are no longer kept: a device behind it starts over from a snapshot.
    pub floor: u64,
    pub server_now: u64,
    pub world: World,
    /// Live marks by status of every Gebiet the caller may read.
    pub tallies: BTreeMap<GebietId, Tally>,
}

/// The marks and notes of one Gebiet: the parts as the server stores them, and the entries about this Gebiet that came after they were stored.
/// Laid over each other in any order and then followed by `tail` in order, they are the sheet at `head`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SheetPage {
    pub gebiet: GebietId,
    pub head: u64,
    pub parts: Vec<Part>,
    pub tail: Vec<Entry>,
}

impl SheetPage {
    /// Lay the page over a sheet (an empty one, or what a device already holds of the Gebiet). `false`: a part is not one of ours.
    pub fn lay_over(self, sheet: &mut Sheet) -> bool {
        if !self.parts.into_iter().all(|part| part.lay_over(sheet)) {
            return false;
        }
        for entry in &self.tail {
            sheet.apply(&entry.by, &entry.event);
        }
        true
    }
}

/// The answer to "what happened after position `since`?".
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "kebab-case")]
pub enum Catchup {
    /// The entries the caller may see, oldest first, up to position `next` (which may be past the last entry shown: what the caller may not see
    /// is skipped, not held back). `more`: ask again from `next`.
    Entries { entries: Vec<Entry>, next: u64, head: u64, more: bool },
    /// The device is behind what is kept (or ahead of what ever was): take a snapshot.
    Resync { head: u64, floor: u64 },
}
