//! The live channel of an Aktion, without sockets: who is connected, what each one is told, and when one must start over. The host carries the
//! frames; every decision is here, and every "may this device see it" is `Ctx::sees`.
//!
//! A server that sleeps forgets this. What it must know again on waking is one [`ConnState`] per connection, which the host keeps with the socket
//! (not in the storage: nothing is written for a connection).
use crate::{aktion::Aktion, journal::Journal};
use fm_domain::{Caller, GebietId, LaufId, Reason, Tally};
use fm_protocol::{Catchup, ClientFrame, ClientMsg, Online, ProtocolError, ServerMsg, You, MAX_COMMANDS, MAX_PAGE_ENTRIES};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// What the host does with a connection.
#[derive(Clone, Debug, PartialEq)]
pub enum Out {
    Send(u64, ServerMsg),
    /// Keep this with the socket, in place of what was kept before.
    Store(u64, ConnState),
    Close(u64),
}

/// What must outlive a sleep of the server, per connection.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnState {
    pub principal: String,
    pub access: fm_rights::AccessSet,
    /// The device has asked for the feed.
    #[serde(default)]
    pub subscribed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lauf: Option<LaufId>,
}

struct Conn {
    caller: Caller,
    subscribed: bool,
    lauf: Option<LaufId>,
    /// The Gebiete the device may know of and whether it may read them, as of the last time that was looked at.
    sight: BTreeMap<GebietId, bool>,
}

impl Conn {
    fn state(&self) -> ConnState {
        ConnState { principal: self.caller.principal.clone(), access: self.caller.access.clone(), subscribed: self.subscribed, lauf: self.lauf.clone() }
    }
}

pub struct Channel {
    conns: BTreeMap<u64, Conn>,
    /// The beat the devices are told to send on.
    pub pace_ms: u32,
    /// Somebody came, went or changed Lauf since presence was last told.
    presence_due: bool,
}

impl Channel {
    pub fn new(pace_ms: u32) -> Channel {
        Channel { conns: BTreeMap::new(), pace_ms, presence_due: false }
    }

    /// After a sleep: the connections as the host kept them.
    pub fn restore<J: Journal>(aktion: &Aktion<J>, pace_ms: u32, kept: Vec<(u64, ConnState)>, now: u64) -> Channel {
        let mut channel = Channel::new(pace_ms);
        for (id, state) in kept {
            let caller = Caller::new(state.principal, state.access);
            let sight = aktion.sight(&caller, now);
            channel.conns.insert(id, Conn { caller, subscribed: state.subscribed, lauf: state.lauf, sight });
        }
        channel
    }

    /// Has this connection asked for the feed? (`None`: there is no such connection.)
    pub fn is_subscribed(&self, id: u64) -> Option<bool> {
        self.conns.get(&id).map(|c| c.subscribed)
    }

    pub fn len(&self) -> usize {
        self.conns.len()
    }
    pub fn is_empty(&self) -> bool {
        self.conns.is_empty()
    }

    /// A device connected as `caller` (whom the edge has identified).
    pub fn connect<J: Journal>(&mut self, aktion: &Aktion<J>, id: u64, caller: Caller, now: u64) -> Vec<Out> {
        if !caller.is_valid() || aktion.ctx(&caller, now).enter().is_err() {
            return vec![Out::Send(id, ServerMsg::Error { code: ProtocolError::Forbidden }), Out::Close(id)];
        }
        let hello = ServerMsg::Hello {
            head: aktion.head(),
            floor: aktion.floor(),
            server_now: now,
            pace_ms: self.pace_ms,
            you: You { principal: caller.principal.clone(), access: caller.access.clone() },
        };
        let conn = Conn { sight: aktion.sight(&caller, now), caller, subscribed: false, lauf: None };
        let out = vec![Out::Store(id, conn.state()), Out::Send(id, hello)];
        self.conns.insert(id, conn);
        self.presence_due = true;
        out
    }

    pub fn disconnect(&mut self, id: u64) {
        self.presence_due |= self.conns.remove(&id).is_some();
    }

    /// Close every connection of `principal` (their access was taken away). `except`: one connection that stays.
    pub fn kick(&mut self, principal: &str, except: Option<u64>) -> Vec<Out> {
        let gone: Vec<u64> = self.conns.iter().filter(|(id, c)| c.caller.principal == principal && Some(**id) != except).map(|(id, _)| *id).collect();
        self.drop_all(gone)
    }

    /// Close the connections whose caller may no longer enter (a grant ran out). For the host to call now and then.
    pub fn sweep<J: Journal>(&mut self, aktion: &Aktion<J>, now: u64) -> Vec<Out> {
        let gone: Vec<u64> = self.conns.iter().filter(|(_, c)| aktion.ctx(&c.caller, now).enter().is_err()).map(|(id, _)| *id).collect();
        self.drop_all(gone)
    }

    /// Close these connections (a session that ended: the host knows which sockets were its).
    pub fn close(&mut self, ids: Vec<u64>) -> Vec<Out> {
        self.drop_all(ids)
    }

    fn drop_all(&mut self, ids: Vec<u64>) -> Vec<Out> {
        let mut out = Vec::new();
        for id in ids {
            self.conns.remove(&id);
            self.presence_due = true;
            out.extend([Out::Send(id, ServerMsg::Error { code: ProtocolError::Forbidden }), Out::Close(id)]);
        }
        out
    }

    /// A frame from a device. Commands go into the open beat; their answers come with [`Channel::commit`].
    pub fn frame<J: Journal>(&mut self, aktion: &mut Aktion<J>, id: u64, frame: ClientFrame, now: u64) -> Vec<Out> {
        // reading (a device asking for what it missed) needs the open beat stored first
        let mut out = if matches!(frame.msg, ClientMsg::Subscribe { .. }) && aktion.has_open() { self.commit(aktion, now) } else { Vec::new() };
        out.extend(self.take(aktion, id, frame, now));
        out
    }

    fn take<J: Journal>(&mut self, aktion: &mut Aktion<J>, id: u64, frame: ClientFrame, now: u64) -> Vec<Out> {
        let Some(conn) = self.conns.get_mut(&id) else { return Vec::new() };
        if !frame.is_supported() {
            self.conns.remove(&id);
            return vec![Out::Send(id, ServerMsg::Error { code: ProtocolError::Version }), Out::Close(id)];
        }
        match frame.msg {
            ClientMsg::Commands { commands } => {
                if commands.len() > MAX_COMMANDS {
                    return vec![Out::Send(id, ServerMsg::Error { code: ProtocolError::Malformed }), Out::Close(id)];
                }
                for command in commands {
                    aktion.submit(id, &conn.caller, command, now);
                }
                Vec::new()
            }
            ClientMsg::Subscribe { since } => {
                conn.subscribed = true;
                conn.sight = aktion.sight(&conn.caller, now);
                let mut out = vec![Out::Store(id, conn.state())];
                let (mut from, mut starts_over) = (since.unwrap_or(aktion.head()), false);
                // everything the device missed, in pages; a device too far behind starts over
                loop {
                    match aktion.catchup(&conn.caller, from, MAX_PAGE_ENTRIES, now) {
                        Ok(Catchup::Entries { entries, next, head, more }) => {
                            if !entries.is_empty() || !more {
                                out.push(Out::Send(id, ServerMsg::Entries { entries, head: if more { next } else { head } }));
                            }
                            if !more {
                                break;
                            }
                            from = next;
                        }
                        Ok(Catchup::Resync { head, floor }) => {
                            out.push(Out::Send(id, ServerMsg::Resync { head, floor }));
                            starts_over = true;
                            break;
                        }
                        Err(Reason::Forbidden { .. }) => {
                            self.conns.remove(&id);
                            return vec![Out::Send(id, ServerMsg::Error { code: ProtocolError::Forbidden }), Out::Close(id)];
                        }
                        // the storage did not answer: the device asks again
                        Err(_) => break,
                    }
                }
                // how far every Gebiet it may read is: progress is not in the log, so a device that was away has to be told (one that starts
                // over reads it in its snapshot)
                let tallies: BTreeMap<GebietId, Tally> = conn.sight.iter().filter(|(_, read)| **read).map(|(g, _)| (g.clone(), aktion.tally(g))).collect();
                if !tallies.is_empty() && !starts_over {
                    out.push(Out::Send(id, ServerMsg::Progress { tallies }));
                }
                self.presence_due = true;
                out
            }
            ClientMsg::Presence { lauf } => {
                // only a Lauf the person may be in is told to the others (the rule is the one the device asks before it offers it)
                let lauf = lauf.filter(|l| fm_domain::judge::may_join(aktion.world(), &aktion.ctx(&conn.caller, now), l).is_ok());
                self.presence_due |= conn.lauf != lauf;
                conn.lauf = lauf;
                vec![Out::Store(id, conn.state())]
            }
        }
    }

    /// Store the open beat and tell everybody what they are to know: each sender its answers, each subscriber the entries it may see (or that
    /// it must start over, when what it may see has changed), how far the touched Gebiete now are, and who is there.
    pub fn commit<J: Journal>(&mut self, aktion: &mut Aktion<J>, now: u64) -> Vec<Out> {
        self.commit_answering(aktion, now, None).0
    }

    /// Like [`Channel::commit`], and the answers to `from` handed back instead of sent: a device that pushed over HTTP (no socket) waits for
    /// them in its request.
    pub fn commit_answering<J: Journal>(&mut self, aktion: &mut Aktion<J>, now: u64, from: Option<u64>) -> (Vec<Out>, Vec<fm_domain::Answer>) {
        let done = aktion.commit();
        let mut out = Vec::new();
        let mut answers: BTreeMap<u64, Vec<fm_domain::Answer>> = BTreeMap::new();
        for (sender, answer) in done.answers {
            answers.entry(sender).or_default().push(answer);
        }
        let mine = from.and_then(|f| answers.remove(&f)).unwrap_or_default();
        for (id, answers) in answers {
            if self.conns.contains_key(&id) {
                out.push(Out::Send(id, ServerMsg::Answers { answers, head: done.head }));
            }
        }
        let touched: BTreeSet<&GebietId> = done.entries.iter().filter(|e| crate::state::of_sheet(&e.event)).filter_map(|e| e.event.gebiet()).collect();
        let tallies: BTreeMap<GebietId, Tally> = touched.into_iter().map(|g| (g.clone(), aktion.tally(g))).collect();
        for (id, conn) in self.conns.iter_mut().filter(|(_, c)| c.subscribed) {
            if done.rights_moved {
                // what it may see changed. Losing sight means it holds what it may no longer have; gaining sight means there are things of
                // the Gebiet (its Läufe, how far it is) that it was never told. Either way it starts over.
                let sight = aktion.sight(&conn.caller, now);
                let changed = sight != conn.sight;
                conn.sight = sight;
                if changed {
                    out.push(Out::Send(*id, ServerMsg::Resync { head: done.head, floor: aktion.floor() }));
                    continue;
                }
            }
            let cx = aktion.ctx(&conn.caller, now);
            let entries: Vec<_> = done.entries.iter().filter(|e| cx.sees(aktion.world(), &e.event)).cloned().collect();
            if !done.entries.is_empty() {
                out.push(Out::Send(*id, ServerMsg::Entries { entries, head: done.head }));
            }
            let seen: BTreeMap<GebietId, Tally> = tallies.iter().filter(|(g, _)| conn.sight.get(*g) == Some(&true)).map(|(g, t)| (g.clone(), *t)).collect();
            if !seen.is_empty() {
                out.push(Out::Send(*id, ServerMsg::Progress { tallies: seen }));
            }
        }
        // a Lauf that ended (or was closed to others) has nobody in it any more
        if done.rights_moved || done.entries.iter().any(|e| matches!(e.event, fm_domain::Event::LaufSet { .. } | fm_domain::Event::LaufEnded { .. })) {
            for (id, conn) in &mut self.conns {
                if conn.lauf.as_ref().is_some_and(|l| fm_domain::judge::may_join(aktion.world(), &aktion.ctx(&conn.caller, now), l).is_err()) {
                    conn.lauf = None;
                    self.presence_due = true;
                    out.push(Out::Store(*id, conn.state()));
                }
            }
        }
        if std::mem::take(&mut self.presence_due) {
            let online: Vec<Online> =
                self.conns.values().filter(|c| c.subscribed).map(|c| Online { principal: c.caller.principal.clone(), lauf: c.lauf.clone() }).collect();
            out.extend(self.conns.iter().filter(|(_, c)| c.subscribed).map(|(id, _)| Out::Send(*id, ServerMsg::Presence { online: online.clone() })));
        }
        (out, mine)
    }
}
