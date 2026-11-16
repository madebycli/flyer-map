//! The live channel: one WebSocket per device and Aktion.
use crate::VERSION;
use fm_domain::{Answer, Command, Entry, GebietId, LaufId, Tally};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Who the server takes the device for, and what it lets them do. The device asks its own copy of the rules with these grants (to offer or
/// grey out); the server asks again with its own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct You {
    /// The label under which the device's edits are logged (`by` of the entries).
    pub principal: String,
    pub access: fm_rights::AccessSet,
}

/// One person (device) that is there, and the Lauf it is in, if any.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Online {
    pub principal: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lauf: Option<LaufId>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "kebab-case")]
pub enum ClientMsg {
    /// Start (or restart) the feed after position `since` (none: from now on).
    Subscribe {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        since: Option<u64>,
    },
    /// The edits of this beat. The answers come as [`ServerMsg::Answers`] once they are stored.
    Commands { commands: Vec<Command> },
    /// The device says which Lauf it is in (none: in none).
    Presence {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lauf: Option<LaufId>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClientFrame {
    pub v: u16,
    pub msg: ClientMsg,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "kebab-case")]
pub enum ServerMsg {
    /// The first frame after connecting. `pace_ms` is the beat: a device sends what it has gathered when the server's time passes a multiple of
    /// it, so that the edits of all devices arrive together and are stored as one.
    Hello { head: u64, floor: u64, server_now: u64, pace_ms: u32, you: You },
    /// New entries the device may see, oldest first. `head` is where the log stands.
    Entries { entries: Vec<Entry>, head: u64 },
    /// The answers to commands of this device. What they did is stored and lies at or before `head`.
    Answers { answers: Vec<Answer>, head: u64 },
    /// The device is too far behind, or what it may see has changed: take a snapshot.
    Resync { head: u64, floor: u64 },
    /// Who is there. Passing: not part of the log.
    Presence { online: Vec<Online> },
    /// How far Gebiete are (live marks by status). Passing: not part of the log.
    Progress { tallies: BTreeMap<GebietId, Tally> },
    /// The server changes the beat.
    Pace { pace_ms: u32 },
    /// The channel cannot go on.
    Error { code: ProtocolError },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProtocolError {
    /// The frame is of another version.
    Version,
    /// The frame is not a frame.
    Malformed,
    /// The caller has no access to this Aktion (any more).
    Forbidden,
    /// Too many frames too fast.
    Slow,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ServerFrame {
    pub v: u16,
    pub msg: ServerMsg,
}

impl ClientFrame {
    pub fn new(msg: ClientMsg) -> ClientFrame {
        ClientFrame { v: VERSION, msg }
    }
    pub fn is_supported(&self) -> bool {
        self.v == VERSION
    }
}

impl ServerFrame {
    pub fn new(msg: ServerMsg) -> ServerFrame {
        ServerFrame { v: VERSION, msg }
    }
    pub fn is_supported(&self) -> bool {
        self.v == VERSION
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_carry_the_version_and_read_what_they_wrote() {
        let frame = ClientFrame::new(ClientMsg::Subscribe { since: Some(12) });
        let text = serde_json::to_string(&frame).unwrap();
        assert_eq!(text, r#"{"v":7,"msg":{"t":"subscribe","since":12}}"#);
        assert_eq!(serde_json::from_str::<ClientFrame>(&text).unwrap(), frame);
        assert!(!serde_json::from_str::<ClientFrame>(r#"{"v":6,"msg":{"t":"subscribe"}}"#).unwrap().is_supported());
        let hello = ServerFrame::new(ServerMsg::Hello {
            head: 3,
            floor: 0,
            server_now: 9,
            pace_ms: 4000,
            you: You { principal: "p1".into(), access: Default::default() },
        });
        assert_eq!(serde_json::from_str::<ServerFrame>(&serde_json::to_string(&hello).unwrap()).unwrap(), hello);
    }
}
