//! The bounds. Those of a single command are fixed here, so that the app and the server cannot disagree: a device cuts its work to them, the
//! server refuses what exceeds them. Those of a whole Aktion ([`Limits`]) are the host's to set.
/// Marks in one `Marks` command.
pub const MAX_MARKS: usize = 500;
/// Keys in one `Cleanup` or `Move` command, and in one event that lists keys.
pub const MAX_KEYS: usize = 500;
/// Length of an id, in characters.
pub const MAX_ID: usize = 64;
/// Length of a name (Gruppe, Gebiet), in characters.
pub const MAX_NAME: usize = 80;
/// Points of a ring, the closing point included.
pub const MAX_RING_POINTS: usize = 1_000;
/// Palette entries for a Gruppe colour (0 up to this, exclusive).
pub const COLORS: u8 = 32;
/// People counted by hand in a Lauf.
pub const MAX_PERSONS: u16 = 999;
/// A device clock this far ahead of the server is refused (10 minutes): a broken clock must not win every race.
pub const FUTURE_SKEW_MS: u64 = 10 * 60 * 1000;
/// An edit older than this (60 days) is refused: it was made before anything this Aktion still remembers.
pub const PAST_SKEW_MS: u64 = 60 * 24 * 60 * 60 * 1000;

#[derive(Clone, Debug)]
pub struct Limits {
    pub max_gruppen: u32,
    pub max_gebiete: u32,
    /// Marks per Gebiet (tombstones count): a person with the right to mark cannot grow the storage without end by inventing keys.
    pub max_marks_per_gebiet: u32,
    pub max_notes_per_gebiet: u32,
    pub max_active_runs: u32,
    /// An edit stamped further ahead of the server clock than this is refused.
    pub future_skew_ms: u64,
    /// An edit stamped further back than this is refused.
    pub past_skew_ms: u64,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            max_gruppen: 200,
            max_gebiete: 5_000,
            max_marks_per_gebiet: 200_000,
            max_notes_per_gebiet: 5_000,
            max_active_runs: 500,
            future_skew_ms: FUTURE_SKEW_MS,
            past_skew_ms: PAST_SKEW_MS,
        }
    }
}
