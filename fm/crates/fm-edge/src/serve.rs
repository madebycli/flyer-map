//! What the Durable Object of an Aktion answers over HTTP: the snapshot, the sheet of a Gebiet, what happened since a position, and commands
//! pushed by a device that has no socket (their answers come back in the same request, once they are stored). The paths are those the edge
//! of 6 forwards to (`flyermap_server::api::route::Part`).
use fm_aktion::{Aktion, Channel, Journal, Out};
use fm_domain::{Caller, Command, GebietId, Reason};
use fm_protocol::{MAX_COMMANDS, MAX_PAGE_ENTRIES};
use serde::Deserialize;
use serde_json::json;

/// The sender name of a push over HTTP; sockets are numbered from 1.
pub const HTTP: u64 = 0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    Push,
    Snapshot,
    Sheet(GebietId),
    Catchup(u64),
}

fn query<'a>(q: &'a str, name: &str) -> Option<&'a str> {
    q.split('&').filter_map(|p| p.split_once('=')).find(|(k, _)| *k == name).map(|(_, v)| v)
}

/// The part a path names (`/push`, `/snapshot`, `/marks?gebiet=…`, `/catchup?since=…`).
pub fn part(path_and_query: &str) -> Option<Part> {
    let (path, q) = path_and_query.split_once('?').unwrap_or((path_and_query, ""));
    match path {
        "/push" => Some(Part::Push),
        "/snapshot" => Some(Part::Snapshot),
        "/marks" => query(q, "gebiet").filter(|g| !g.is_empty() && g.len() <= 64).map(|g| Part::Sheet(GebietId::new(g))),
        "/catchup" => query(q, "since").and_then(|s| s.parse().ok()).map(Part::Catchup),
        _ => None,
    }
}

pub struct Served {
    pub status: u16,
    pub body: Vec<u8>,
    /// What the live channel is to do because of it (a push is told to the sockets too).
    pub outs: Vec<Out>,
}

fn json_of(status: u16, value: serde_json::Value) -> Served {
    Served { status, body: value.to_string().into_bytes(), outs: Vec::new() }
}

fn refused(reason: &Reason) -> Served {
    let status = match reason {
        Reason::Forbidden { .. } => 403,
        Reason::NotFound => 404,
        Reason::Storage => 503,
        Reason::Quota => 429,
        _ => 400,
    };
    json_of(status, json!({ "error": reason }))
}

#[derive(Deserialize)]
struct Push {
    commands: Vec<Command>,
}

pub fn serve<J: Journal>(aktion: &mut Aktion<J>, channel: &mut Channel, caller: &Caller, part: Part, body: &[u8], now: u64) -> Served {
    // A read sees only what is stored. While a beat is open (up to a beat after any edit, so nearly always in a busy Aktion) it is stored
    // now, early, instead of turning the reader away: the sockets hear it as with any beat, and the next beat simply has less to do.
    let early = if part != Part::Push && aktion.has_open() { channel.commit(aktion, now) } else { Vec::new() };
    let mut served = answer(aktion, channel, caller, part, body, now);
    if !early.is_empty() {
        let mut outs = early;
        outs.append(&mut served.outs);
        served.outs = outs;
    }
    served
}

fn answer<J: Journal>(aktion: &mut Aktion<J>, channel: &mut Channel, caller: &Caller, part: Part, body: &[u8], now: u64) -> Served {
    match part {
        Part::Snapshot => match aktion.snapshot(caller, now) {
            Ok(s) => json_of(200, serde_json::to_value(s).unwrap_or_default()),
            Err(r) => refused(&r),
        },
        Part::Sheet(g) => match aktion.sheet(caller, &g, now) {
            Ok(bytes) => Served { status: 200, body: bytes.to_json(), outs: Vec::new() },
            Err(r) => refused(&r),
        },
        Part::Catchup(since) => match aktion.catchup(caller, since, MAX_PAGE_ENTRIES, now) {
            Ok(c) => json_of(200, serde_json::to_value(c).unwrap_or_default()),
            Err(r) => refused(&r),
        },
        Part::Push => {
            let Ok(push) = serde_json::from_slice::<Push>(body) else { return json_of(400, json!({ "error": "malformed" })) };
            if push.commands.len() > MAX_COMMANDS {
                return json_of(413, json!({ "error": "too_many_commands", "limit": MAX_COMMANDS }));
            }
            if let Err(r) = aktion.ctx(caller, now).enter() {
                return refused(&r);
            }
            for command in push.commands {
                aktion.submit(HTTP, caller, command, now);
            }
            // stored at once: whoever pushes over HTTP waits for the answer, and the sockets hear it with the same beat
            let (outs, answers) = channel.commit_answering(aktion, now, Some(HTTP));
            Served { status: 200, body: json!({ "answers": answers, "head": aktion.head() }).to_string().into_bytes(), outs }
        }
    }
}
