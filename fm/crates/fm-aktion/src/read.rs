//! What a device reads, cut to its caller by `decide` and by nothing else: the world it may see, a sheet, the entries it missed.
use crate::{
    aktion::{reason_of, Aktion},
    journal::{log_key, sheet_key, Journal},
    record::Beat,
    state::of_sheet,
};
use fm_domain::{block::Part, Caller, Ctx, Entry, GebietId, Held, LaufStatus, Reason, World};
use fm_protocol::{Catchup, SheetPage, Snapshot, MAX_PAGE_ENTRIES};
use fm_rights::Action;
use std::collections::BTreeMap;

/// A sheet as it goes to a device: the stored parts, byte for byte, and the entries about the Gebiet that came after they were stored. The
/// server neither reads nor rewrites the parts to send them.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetBytes {
    pub gebiet: GebietId,
    pub head: u64,
    pub parts: Vec<Vec<u8>>,
    pub tail: Vec<Entry>,
}

impl SheetBytes {
    /// The JSON of a `fm_protocol::SheetPage`, put together around the parts as they are.
    pub fn to_json(&self) -> Vec<u8> {
        let mut out = format!("{{\"gebiet\":{},\"head\":{},\"parts\":[", json(&self.gebiet), self.head).into_bytes();
        for (i, part) in self.parts.iter().enumerate() {
            if i > 0 {
                out.push(b',');
            }
            out.extend_from_slice(part);
        }
        out.extend_from_slice(format!("],\"tail\":{}}}", json(&self.tail)).as_bytes());
        out
    }

    /// The same as a typed page (what a device makes of [`SheetBytes::to_json`]); `None` when a part cannot be read.
    pub fn page(&self) -> Option<SheetPage> {
        let parts = self.parts.iter().map(|bytes| serde_json::from_slice::<Part>(bytes).ok()).collect::<Option<Vec<_>>>()?;
        Some(SheetPage { gebiet: self.gebiet.clone(), head: self.head, parts, tail: self.tail.clone() })
    }
}

fn json<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "null".into())
}

impl<J: Journal> Aktion<J> {
    /// The world as the caller may see it, and how far each Gebiet it may read is.
    pub fn snapshot(&mut self, caller: &Caller, now: u64) -> Result<Snapshot, Reason> {
        self.settled()?;
        let cx = Ctx::new(&self.frame.org, &self.frame.aktion, caller, &self.state.world, now, &self.frame.limits);
        cx.enter()?;
        let world = &self.state.world;
        let known = |id: &GebietId| world.gebiete.get(id).is_some_and(|h| cx.may(Action::Read, &h.value));
        let recent = |ended: Option<u64>| ended.is_none_or(|at| at.saturating_add(self.config.recent_runs_ms) >= now);
        let seen = World {
            gruppen: world.gruppen.iter().filter(|(_, h)| !h.deleted).map(|(id, h)| (id.clone(), h.clone())).collect(),
            gebiete: world
                .gebiete
                .iter()
                .filter(|(_, h)| !h.deleted && cx.may(Action::Outline, &h.value))
                .map(|(id, h)| (id.clone(), Held { value: h.value.clone(), deleted: false }))
                .collect(),
            laeufe: world
                .laeufe
                .iter()
                .filter(|(_, l)| known(&l.gebiet) && (l.status == LaufStatus::Active || recent(l.ended_at)))
                .map(|(id, l)| (id.clone(), l.clone()))
                .collect(),
        };
        let tallies: BTreeMap<_, _> =
            seen.gebiete.values().filter(|h| cx.may(Action::Read, &h.value)).map(|h| (h.value.id.clone(), self.state.tally(&h.value.id))).collect();
        Ok(Snapshot { head: self.state.head, floor: self.state.floor, server_now: now, world: seen, tallies })
    }

    /// The marks and notes of a Gebiet the caller may read (also of a deleted one: its orphans are what a clean-up shows).
    pub fn sheet(&mut self, caller: &Caller, gebiet: &GebietId, now: u64) -> Result<SheetBytes, Reason> {
        self.settled()?;
        let cx = Ctx::new(&self.frame.org, &self.frame.aktion, caller, &self.state.world, now, &self.frame.limits);
        cx.enter()?;
        let held = cx.visible(&self.state.world, gebiet)?;
        cx.require(Action::Read, &cx.gebiet_resource(&held.value))?;
        let mut parts = Vec::new();
        for part in 0..self.state.parts.get(gebiet).copied().unwrap_or(0) {
            if let Some(bytes) = self.journal.get(&sheet_key(gebiet.as_str(), part)).map_err(|f| reason_of(&f))? {
                parts.push(bytes);
            }
        }
        let tail = self.state.tail.iter().filter(|e| of_sheet(&e.event) && e.event.gebiet() == Some(gebiet)).cloned().collect();
        Ok(SheetBytes { gebiet: gebiet.clone(), head: self.state.head, parts, tail })
    }

    /// The entries after position `since` that the caller may see, at most `limit` of them.
    pub fn catchup(&mut self, caller: &Caller, since: u64, limit: u32, now: u64) -> Result<Catchup, Reason> {
        self.settled()?;
        let cx = Ctx::new(&self.frame.org, &self.frame.aktion, caller, &self.state.world, now, &self.frame.limits);
        cx.enter()?;
        let (head, floor) = (self.state.head, self.state.floor);
        let resync = Catchup::Resync { head, floor };
        if since > head || since < floor {
            return Ok(resync);
        }
        let limit = limit.clamp(1, MAX_PAGE_ENTRIES) as usize;
        let (mut entries, mut next, mut full) = (Vec::new(), since, false);
        let mut look = |entry: &Entry, entries: &mut Vec<Entry>| {
            if entry.seq <= next || full {
                return;
            }
            if entries.len() == limit {
                full = true;
                return;
            }
            next = entry.seq;
            if cx.sees(&self.state.world, &entry.event) {
                entries.push(entry.clone());
            }
        };
        // the beats the saved world includes are read from the log; the ones after it are held
        let (saved_beat, saved_head) = self.state.saved;
        if since < saved_head {
            let stored: Vec<u64> = self.state.index.iter().filter(|(no, last)| *last > since && *no <= saved_beat).map(|(no, _)| *no).collect();
            for no in stored {
                let bytes = self.journal.get(&log_key(no % self.config.ring)).map_err(|f| reason_of(&f))?;
                let Some(beat) = bytes.and_then(|b| serde_json::from_slice::<Beat>(&b).ok()).filter(|beat| beat.no == no) else { return Ok(resync) };
                beat.entries.iter().for_each(|e| look(e, &mut entries));
            }
        }
        self.state.tail.iter().for_each(|e| look(e, &mut entries));
        Ok(Catchup::Entries { entries, next, head, more: next < head })
    }
}
