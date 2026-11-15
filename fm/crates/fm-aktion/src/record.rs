//! What lies in the storage: the saved world ([`Record`]) and one [`Beat`] per stored row of the log. JSON, so that a newer server reads what an
//! older one wrote; the sheets are `fm_domain::block::Part`.
use fm_domain::{AktionId, CommandId, Entry, GebietId, OpId, OrgId, Tally, Verdict, World};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const VERSION: u8 = 1;

/// The answer to a command that changed something, kept so that the same command sent again (a lost answer) gets the same answer and is not
/// judged a second time against a state it has already changed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ack {
    pub by: String,
    pub cid: CommandId,
    /// A fingerprint of the command, to tell a retry from another command under the same id.
    pub fp: u64,
    pub verdict: Verdict,
}

/// One stored row of the log: everything that happened in one beat.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Beat {
    pub no: u64,
    pub entries: Vec<Entry>,
    #[serde(default)]
    pub acks: Vec<Ack>,
}

/// The state as of beat `beat`: what a waking server reads first. Beats after it are read from the log and applied on top.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub v: u8,
    pub org: OrgId,
    pub aktion: AktionId,
    pub world: World,
    /// The server's own clock.
    pub clock: OpId,
    /// The position of the newest entry included.
    pub head: u64,
    /// The number of the newest beat included.
    pub beat: u64,
    /// Entries up to and including this position are no longer in the log.
    pub floor: u64,
    /// `(beat, position of its last entry)` of the beats still in the log, oldest first.
    pub index: Vec<(u64, u64)>,
    pub acks: Vec<Ack>,
    /// Live marks by status of every Gebiet that has any, as of this save.
    pub tallies: BTreeMap<GebietId, Tally>,
    /// Into how many parts the sheet of a Gebiet is cut.
    pub parts: BTreeMap<GebietId, u32>,
}

/// FNV-1a over the command as it is written: the fingerprint of an [`Ack`].
pub fn fingerprint(body: &fm_domain::Body) -> u64 {
    let text = serde_json::to_vec(body).unwrap_or_default();
    text.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3))
}
