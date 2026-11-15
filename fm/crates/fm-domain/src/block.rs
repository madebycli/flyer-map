//! A sheet as stored and as sent: cut into parts by the key, so that a change rewrites a small block and not the whole Gebiet, and a device can
//! fetch a big Gebiet piece by piece. The same bytes lie in the server's storage and travel to the device; nobody recodes them on the way.
//!
//! A part is compact JSON: the people are listed once, each mark is an array `[key, status, stamp, person, removed]`.
use crate::{
    clock::OpId,
    ids::NoteId,
    key::Key,
    model::Notiz,
    sheet::{Mark, Sheet},
    status::Status,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const VERSION: u8 = 1;

/// One part of a sheet.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    pub v: u8,
    /// The people named in this part; marks point into this list.
    pub by: Vec<String>,
    /// `(key, status, stamp, person, removed)`
    pub m: Vec<(Key, u8, OpId, u32, u8)>,
    pub n: Vec<Notiz>,
}

/// FNV-1a, 64 bit: the same on every machine, which a part number must be.
fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

/// The part a mark lives in, of `parts` parts.
pub fn part_of_key(key: &Key, parts: u32) -> u32 {
    (fnv(key.as_str()) % u64::from(parts.max(1))) as u32
}

/// The part a note lives in.
pub fn part_of_note(id: &NoteId, parts: u32) -> u32 {
    (fnv(id.as_str()) % u64::from(parts.max(1))) as u32
}

/// The parts `wanted` of a sheet cut into `parts` parts.
pub fn cut(sheet: &Sheet, parts: u32, wanted: impl Fn(u32) -> bool) -> BTreeMap<u32, Part> {
    let mut out: BTreeMap<u32, Part> = (0..parts.max(1)).filter(|p| wanted(*p)).map(|p| (p, Part { v: VERSION, ..Part::default() })).collect();
    let mut people: BTreeMap<u32, BTreeMap<&str, u32>> = BTreeMap::new();
    for (key, mark) in &sheet.marks {
        let number = part_of_key(key, parts);
        let Some(part) = out.get_mut(&number) else { continue };
        let known = people.entry(number).or_default();
        let person = *known.entry(mark.by.as_str()).or_insert_with(|| {
            part.by.push(mark.by.clone());
            part.by.len() as u32 - 1
        });
        part.m.push((key.clone(), mark.status.index() as u8, mark.op.clone(), person, u8::from(mark.removed)));
    }
    for note in sheet.notes.values() {
        if let Some(part) = out.get_mut(&part_of_note(&note.id, parts)) {
            part.n.push(note.clone());
        }
    }
    out
}

impl Part {
    /// Lay this part over a sheet. `false`: the part is not one of ours (another version, a status or a person that does not exist).
    pub fn lay_over(self, sheet: &mut Sheet) -> bool {
        if self.v != VERSION {
            return false;
        }
        for (key, status, op, person, removed) in self.m {
            let (Some(status), Some(by)) = (Status::ALL.get(usize::from(status)), self.by.get(person as usize)) else { return false };
            sheet.put_mark(&key, Mark { status: *status, op, by: by.clone(), removed: removed != 0 });
        }
        for note in self.n {
            sheet.put_note(note);
        }
        true
    }
}
