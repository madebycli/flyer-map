//! The server of one Aktion (Plan 062 §4.1, §5a). A state machine: the host hands it commands and the time, and it hands back answers and the
//! entries to tell the devices. All rules are `fm_domain`; what is here is the keeping: gathering the commands of a beat, storing them as one
//! row, saving the state in a few blocks, and cutting what is read to who reads it.
//!
//! The storage is a [`Journal`]. Nothing is stored per mark and nothing is ever deleted: the log is a ring, a sheet is a handful of parts.
mod aktion;
mod channel;
mod journal;
mod read;
mod record;
mod state;

pub use aktion::{Aktion, Committed};
pub use channel::{Channel, ConnState, Out};
pub use journal::{log_key, sheet_key, Fault, Journal, MemJournal, WORLD};
pub use read::SheetBytes;
pub use state::OpenError;

/// What the host sets.
#[derive(Clone, Debug)]
pub struct Config {
    /// Beats the log keeps (it is a ring of this many rows). A device further behind takes a snapshot.
    pub ring: u64,
    /// After this many stored beats the state is saved with the next one, so a waking server never reads more beats than this.
    pub save_every: u32,
    /// About how large one stored part of a sheet may get, in bytes, before the sheet is cut into more parts.
    pub part_bytes: usize,
    /// About how many bytes a mark and a note take in a part (for the estimate that decides the cut).
    pub mark_bytes: usize,
    pub note_bytes: usize,
    /// Answers kept for retries.
    pub acks_kept: usize,
    /// Läufe that ended within this time still appear in a snapshot.
    pub recent_runs_ms: u64,
}

impl Default for Config {
    fn default() -> Config {
        Config { ring: 512, save_every: 32, part_bytes: 200_000, mark_bytes: 70, note_bytes: 300, acks_kept: 256, recent_runs_ms: 48 * 60 * 60 * 1000 }
    }
}
