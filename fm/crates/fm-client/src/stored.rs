//! What a device keeps across restarts, in two pieces with different urgency. The outbox is written at once whenever it changes: an edit the
//! person has seen take effect must survive the app being killed. The base is written now and then: losing some of it only means catching up
//! from a little further back.
use fm_domain::{Command, GebietId, Key, MarkIn, NoteId, NoteIn, OpId, Sheet, Tally, World};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The edits that are not confirmed yet, and the clock that stamps them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StoredOutbox {
    /// The device's clock.
    pub clock: Option<OpId>,
    /// Counts the command ids this device has given.
    pub next_cid: u64,
    /// Marks gathered for the next beat: per Gebiet and key the newest.
    pub marks: BTreeMap<GebietId, BTreeMap<Key, MarkIn>>,
    /// Notes gathered for the next beat: per note the newest.
    pub notes: BTreeMap<NoteId, NoteIn>,
    /// Other commands waiting for the next beat, in the order they were given.
    pub queue: Vec<Command>,
    /// Sent and not answered: sent again, under the same ids, after a reconnect.
    pub inflight: Vec<Command>,
    /// Answered with yes: laid over the copy until the copy has reached the position of the answer.
    pub settling: Vec<(u64, Command)>,
}

/// The confirmed copy.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StoredBase {
    /// What is held is known not to be what the person may see now (their rights or the Gebiete changed): a snapshot is needed before
    /// anything else. Kept with the copy, so that an app killed before the snapshot came still knows.
    #[serde(default)]
    pub stale: bool,
    pub cursor: u64,
    pub world: World,
    pub sheets: BTreeMap<GebietId, Sheet>,
    pub tallies: BTreeMap<GebietId, Tally>,
}
