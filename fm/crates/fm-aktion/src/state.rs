//! What the server of an Aktion holds in memory, and how it comes from the storage and goes back to it: the saved world, then the beats that came
//! after it; the sheets of the Gebiete in use, loaded when first needed and written back in the parts that changed.
use crate::{
    journal::{log_key, sheet_key, Fault, Journal, WORLD},
    record::{Ack, Beat, Record, VERSION},
    Config,
};
use fm_domain::{
    apply_event,
    block::{cut, part_of_key, part_of_note, Part},
    clock::{decode_clock, encode_clock, ClockState},
    judge::SERVER,
    Entry, Event, Frame, GebietId, Sheet, Sheets, Tally, Verdict, World,
};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

#[derive(Debug, PartialEq, Eq)]
pub enum OpenError {
    Storage(Fault),
    /// The storage holds another Aktion (or another Organisation).
    Foreign,
    /// The storage was written by a layout this server does not know, or is damaged.
    Unreadable,
}

impl From<Fault> for OpenError {
    fn from(fault: Fault) -> OpenError {
        OpenError::Storage(fault)
    }
}

/// A sheet in memory and which of its parts differ from the storage.
#[derive(Debug, Default)]
pub(crate) struct Loaded {
    pub sheet: Sheet,
    pub dirty: BTreeSet<u32>,
    /// Touched since the last save: a sheet nobody touched between two saves is let go.
    pub used: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Held(pub BTreeMap<GebietId, Loaded>);

impl Sheets for Held {
    fn get(&self, gebiet: &GebietId) -> Option<&Sheet> {
        self.0.get(gebiet).map(|l| &l.sheet)
    }
    fn get_mut(&mut self, gebiet: &GebietId) -> Option<&mut Sheet> {
        self.0.get_mut(gebiet).map(|l| &mut l.sheet)
    }
}

/// Is the event about marks or notes (a sheet), and not about the world?
pub(crate) fn of_sheet(event: &Event) -> bool {
    matches!(event, Event::MarkSet { .. } | Event::MarksRemoved { .. } | Event::NoteSet { .. } | Event::NotesRemoved { .. } | Event::HandedOver { .. })
}

pub(crate) struct State {
    pub world: World,
    pub clock: ClockState,
    /// The position of the newest stored entry.
    pub head: u64,
    /// The number of the newest stored beat.
    pub beat: u64,
    /// The beat and position the saved world includes.
    pub saved: (u64, u64),
    pub floor: u64,
    pub index: VecDeque<(u64, u64)>,
    pub acks: VecDeque<Ack>,
    pub recent: HashMap<(String, String), (u64, Verdict)>,
    pub sheets: Held,
    pub tallies: BTreeMap<GebietId, Tally>,
    pub parts: BTreeMap<GebietId, u32>,
    /// The stored entries the saved world does not include yet.
    pub tail: Vec<Entry>,
}

fn unreadable<T>(_: T) -> OpenError {
    OpenError::Unreadable
}

impl State {
    fn fresh() -> State {
        State {
            world: World::default(),
            clock: ClockState { wall: 0, counter: 0, node: SERVER.into() },
            head: 0,
            beat: 0,
            saved: (0, 0),
            floor: 0,
            index: VecDeque::new(),
            acks: VecDeque::new(),
            recent: HashMap::new(),
            sheets: Held::default(),
            tallies: BTreeMap::new(),
            parts: BTreeMap::new(),
            tail: Vec::new(),
        }
    }

    /// Read the saved world and apply the beats stored after it.
    pub fn load<J: Journal>(journal: &mut J, frame: &Frame, config: &Config) -> Result<State, OpenError> {
        let mut state = State::fresh();
        if let Some(bytes) = journal.get(WORLD)? {
            let record: Record = serde_json::from_slice(&bytes).map_err(unreadable)?;
            if record.v != VERSION {
                return Err(OpenError::Unreadable);
            }
            if record.org != frame.org || record.aktion != frame.aktion {
                return Err(OpenError::Foreign);
            }
            state.world = record.world;
            state.clock = decode_clock(record.clock.as_str()).ok_or(OpenError::Unreadable)?;
            (state.head, state.beat, state.saved, state.floor) = (record.head, record.beat, (record.beat, record.head), record.floor);
            state.index = record.index.into();
            for ack in &record.acks {
                state.recent.insert((ack.by.clone(), ack.cid.0.clone()), (ack.fp, ack.verdict.clone()));
            }
            (state.acks, state.tallies, state.parts) = (record.acks.into(), record.tallies, record.parts);
        }
        // the beats stored after the save, until a slot holds something else (an older round of the ring, or nothing)
        for _ in 0..config.ring {
            let no = state.beat + 1;
            let Some(bytes) = journal.get(&log_key(no % config.ring))? else { break };
            let beat: Beat = serde_json::from_slice(&bytes).map_err(unreadable)?;
            if beat.no != no {
                break;
            }
            for entry in &beat.entries {
                if of_sheet(&entry.event) {
                    if let Some(gebiet) = entry.event.gebiet() {
                        state.need(journal, gebiet)?;
                    }
                }
            }
            state.take(beat, config);
        }
        Ok(state)
    }

    /// Hold the sheet of a Gebiet: as it is stored, or empty when nothing was ever written to it.
    pub fn need<J: Journal>(&mut self, journal: &mut J, gebiet: &GebietId) -> Result<(), Fault> {
        if self.sheets.0.contains_key(gebiet) {
            return Ok(());
        }
        let mut sheet = Sheet::default();
        for part in 0..self.parts.get(gebiet).copied().unwrap_or(0) {
            let Some(bytes) = journal.get(&sheet_key(gebiet.as_str(), part))? else { continue };
            let readable = serde_json::from_slice::<Part>(&bytes).is_ok_and(|block| block.lay_over(&mut sheet));
            if !readable {
                return Err(Fault::Failed("a stored sheet part cannot be read".into()));
            }
        }
        self.sheets.0.insert(gebiet.clone(), Loaded { sheet, ..Loaded::default() });
        Ok(())
    }

    /// Note which stored parts an event makes stale.
    pub fn touch(&mut self, event: &Event) {
        let Some(gebiet) = event.gebiet().filter(|_| of_sheet(event)) else { return };
        let parts = self.parts.get(gebiet).copied().unwrap_or(1);
        let Some(loaded) = self.sheets.0.get_mut(gebiet) else { return };
        loaded.used = true;
        let (keys, notes): (&[_], &[_]) = match event {
            Event::MarkSet { key, .. } => (std::slice::from_ref(key), &[]),
            Event::MarksRemoved { keys, .. } => (keys, &[]),
            Event::NoteSet { note } => (&[], std::slice::from_ref(&note.id)),
            Event::NotesRemoved { ids, .. } => (&[], ids),
            Event::HandedOver { keys, notes, .. } => (keys, notes),
            _ => (&[], &[]),
        };
        loaded.dirty.extend(keys.iter().map(|k| part_of_key(k, parts)));
        loaded.dirty.extend(notes.iter().map(|n| part_of_note(n, parts)));
    }

    /// A beat that is stored becomes part of the state. (On waking its events are applied here; in a running server they were applied when judged.)
    pub fn take(&mut self, beat: Beat, config: &Config) {
        self.take_stored(beat, config, true);
    }

    pub fn take_stored(&mut self, beat: Beat, config: &Config, apply: bool) {
        for entry in &beat.entries {
            if apply {
                apply_event(&mut self.world, &mut self.sheets, &entry.by, &entry.event);
            }
            self.touch(&entry.event);
            self.head = entry.seq;
        }
        for ack in beat.acks {
            self.recent.insert((ack.by.clone(), ack.cid.0.clone()), (ack.fp, ack.verdict.clone()));
            self.acks.push_back(ack);
        }
        while self.acks.len() > config.acks_kept {
            if let Some(old) = self.acks.pop_front() {
                self.recent.remove(&(old.by, old.cid.0));
            }
        }
        self.beat = beat.no;
        self.index.push_back((beat.no, self.head));
        // what the ring has overwritten is gone
        while self.index.front().is_some_and(|(no, _)| no + config.ring <= self.beat) {
            if let Some((_, last)) = self.index.pop_front() {
                self.floor = last;
            }
        }
        self.tail.extend(beat.entries);
    }

    /// How far a Gebiet is: counted when its sheet is held, else as of the last save.
    pub fn tally(&self, gebiet: &GebietId) -> Tally {
        self.sheets.0.get(gebiet).map(|l| l.sheet.tally()).or_else(|| self.tallies.get(gebiet).copied()).unwrap_or_default()
    }

    /// The blocks that save the state as it is now: the world, and the parts of the sheets that changed. A sheet that has outgrown its parts is
    /// cut into more (never fewer), and then written whole.
    pub fn save_puts(&mut self, frame: &Frame, config: &Config) -> Vec<(String, Vec<u8>)> {
        let mut puts = Vec::new();
        for (gebiet, loaded) in self.sheets.0.iter_mut().filter(|(_, l)| !l.dirty.is_empty()) {
            let have = self.parts.get(gebiet).copied().unwrap_or(1);
            let size = loaded.sheet.marks.len() * config.mark_bytes + loaded.sheet.notes.len() * config.note_bytes;
            let want = (size.div_ceil(config.part_bytes.max(1)).max(1) as u32).next_power_of_two().max(have);
            let all = want != have || !self.parts.contains_key(gebiet);
            self.parts.insert(gebiet.clone(), want);
            for (number, part) in cut(&loaded.sheet, want, |p| all || loaded.dirty.contains(&p)) {
                puts.push((sheet_key(gebiet.as_str(), number), serde_json::to_vec(&part).unwrap_or_default()));
            }
            self.tallies.insert(gebiet.clone(), loaded.sheet.tally());
        }
        let record = Record {
            v: VERSION,
            org: frame.org.clone(),
            aktion: frame.aktion.clone(),
            world: self.world.clone(),
            clock: encode_clock(&self.clock),
            head: self.head,
            beat: self.beat,
            floor: self.floor,
            index: self.index.iter().copied().collect(),
            acks: self.acks.iter().cloned().collect(),
            tallies: self.tallies.clone(),
            parts: self.parts.clone(),
        };
        puts.push((WORLD.to_string(), serde_json::to_vec(&record).unwrap_or_default()));
        puts
    }

    /// The blocks of `save_puts` are stored.
    pub fn saved(&mut self) {
        self.saved = (self.beat, self.head);
        self.tail.clear();
        self.sheets.0.retain(|_, l| l.used);
        for loaded in self.sheets.0.values_mut() {
            loaded.dirty.clear();
            loaded.used = false;
        }
    }
}
