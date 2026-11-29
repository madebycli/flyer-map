//! One Aktion on a device (Plan 062 §4.2). What the person sees is the confirmed copy with their own unconfirmed edits laid over it:
//!
//! - **confirmed**: the world and the sheets of the opened Gebiete, as the server shows them to this caller, up to a position of the log;
//! - **pending**: edits that are gathered for the next beat, sent and not answered, or answered and not yet seen in the log.
//!
//! [`Device`] is a state machine. The host (a browser worker) tells it what happened (a tap, a frame, a tick of the clock) and does what it
//! says ([`Do`]): open the channel, send a frame, fetch a page, store bytes. The rules are `fm_domain`, the same code the server runs.
mod device;
mod pending;
mod presence;
mod stored;
mod sync;
mod view;

pub use device::{Device, Do, Notice};
pub use stored::{StoredBase, StoredOutbox, HOLD_MAX};

/// What the host sets.
#[derive(Clone, Debug)]
pub struct Config {
    /// Wait this long before the first try to connect again; doubled with every failure.
    pub retry_ms: u64,
    /// Never wait longer than this between tries.
    pub retry_max_ms: u64,
    /// After the server said it has used up the day's allowance, do not send again before this much time has passed.
    pub quota_wait_ms: u64,
}

impl Default for Config {
    fn default() -> Config {
        Config { retry_ms: 1_000, retry_max_ms: 60_000, quota_wait_ms: 15 * 60 * 1000 }
    }
}
