//! The device's side of the channel: connecting, the feed, sending on the beat, catching up, starting over.
use crate::device::{Device, Do, Link, Notice};
use fm_domain::{apply, Body, Command, CommandId, Entry, Event, Reason, Sheet, Verdict};
use fm_protocol::{ClientMsg, ProtocolError, ServerMsg, SheetPage, Snapshot, MAX_COMMANDS};
use fm_rights::Action;

/// A fetch that was not answered within this time is asked for again.
const ASK_AGAIN_MS: u64 = 15_000;
/// Commands that were sent and not answered within this time are sent again (the server may have lost the beat they were in).
const SEND_AGAIN_MS: u64 = 20_000;

fn of_sheet(event: &Event) -> bool {
    matches!(event, Event::MarkSet { .. } | Event::MarksRemoved { .. } | Event::NoteSet { .. } | Event::NotesRemoved { .. } | Event::HandedOver { .. })
}

impl Device {
    /// The channel is open. (The server speaks first.)
    pub fn connected(&mut self) -> Vec<Do> {
        self.link = Link::Connecting;
        Vec::new()
    }

    /// The channel closed, or could not be opened. What was sent and not answered will be sent again.
    pub fn disconnected(&mut self, now: u64) -> Vec<Do> {
        let wait = match self.link {
            Link::Down { wait, .. } => (wait * 2).min(self.config.retry_max_ms),
            _ => self.config.retry_ms,
        };
        self.link = Link::Down { retry_at: now + wait, wait };
        self.online.clear();
        Vec::new()
    }

    fn ask_snapshot(&mut self, now: u64) -> Vec<Do> {
        self.link = Link::Greeted;
        self.base.stale = true;
        self.asked.insert(None, now);
        vec![Do::SaveBase, Do::FetchSnapshot]
    }

    /// Time passes. Call this about once a second, and whenever the person did something.
    pub fn tick(&mut self, now: u64) -> Vec<Do> {
        if self.shut {
            return Vec::new();
        }
        let mut out = Vec::new();
        if let Link::Down { retry_at, .. } = self.link {
            if now >= retry_at {
                self.link = Link::Connecting;
                out.push(Do::Connect);
            }
            return out;
        }
        // what the host was asked to fetch and did not bring
        for (what, at) in self.asked.iter_mut().filter(|(_, at)| now.saturating_sub(**at) >= ASK_AGAIN_MS) {
            *at = now;
            out.push(what.clone().map_or(Do::FetchSnapshot, Do::FetchSheet));
        }
        if self.link != Link::Live || now < self.hold_until {
            return out;
        }
        self.resend |= !self.out.inflight.is_empty() && now.saturating_sub(self.sent_at) >= SEND_AGAIN_MS;
        if std::mem::take(&mut self.resend) {
            self.sent_at = now;
            out.extend(self.out.inflight.chunks(MAX_COMMANDS).map(|c| Do::Send(ClientMsg::Commands { commands: c.to_vec() })));
        }
        // the beat: everybody sends when the server's clock passes a multiple of the pace
        let slot = self.server_time(now) / u64::from(self.pace_ms.max(1));
        if slot > self.last_slot {
            self.last_slot = slot;
            let commands = self.gather();
            if !commands.is_empty() {
                if self.out.inflight.is_empty() {
                    self.sent_at = now;
                }
                self.out.inflight.extend(commands.iter().cloned());
                out.extend([Do::Send(ClientMsg::Commands { commands }), Do::SaveOutbox]);
            }
        }
        out
    }

    /// What goes out with this beat: the waiting commands in order, then marks (per Gebiet, in batches the protocol allows), then notes. What
    /// does not fit into one frame waits for the next beat.
    fn gather(&mut self) -> Vec<Command> {
        let take = self.out.queue.len().min(MAX_COMMANDS);
        let mut commands: Vec<Command> = self.out.queue.drain(..take).collect();
        let cid = |next: &mut u64| {
            *next += 1;
            CommandId::new(format!("{}-{}", self.node, *next))
        };
        while commands.len() < MAX_COMMANDS {
            let Some((gebiet, marks)) = self.out.marks.iter_mut().next() else { break };
            let keys: Vec<_> = marks.keys().take(fm_domain::limits::MAX_MARKS).cloned().collect();
            let batch = keys.iter().filter_map(|k| marks.remove(k)).collect();
            let body = Body::Marks { gebiet: gebiet.clone(), marks: batch };
            if marks.is_empty() {
                let gebiet = gebiet.clone();
                self.out.marks.remove(&gebiet);
            }
            commands.push(Command { cid: cid(&mut self.out.next_cid), body });
        }
        while commands.len() < MAX_COMMANDS {
            let Some((_, note)) = self.out.notes.pop_first() else { break };
            commands.push(Command { cid: cid(&mut self.out.next_cid), body: Body::Note { note } });
        }
        commands
    }

    /// A frame from the server.
    pub fn frame(&mut self, msg: ServerMsg, now: u64) -> Vec<Do> {
        match msg {
            ServerMsg::Hello { head, floor, server_now, pace_ms, you } => {
                // what the person may do can have changed while the device was away: then nothing it holds is known to be theirs to see
                self.fresh |= you.access != self.me.access || you.principal != self.me.principal;
                self.me = fm_domain::Caller::new(you.principal, you.access);
                self.offset = server_now as i64 - now as i64;
                self.pace_ms = pace_ms;
                self.last_slot = server_now / u64::from(pace_ms.max(1));
                // a device that has nothing, or is behind what is kept, or ahead of what ever was, starts from a snapshot
                if self.fresh || self.base.stale || self.base.cursor < floor || self.base.cursor > head {
                    return self.ask_snapshot(now);
                }
                self.link = Link::Live;
                self.resend = !self.out.inflight.is_empty();
                self.subscribe()
            }
            ServerMsg::Entries { entries, head } => self.entries(entries, head, now),
            ServerMsg::Answers { answers, head } => {
                let mut out = vec![Do::SaveOutbox];
                for answer in answers {
                    let Some(at) = self.out.inflight.iter().position(|c| c.cid == answer.cid) else { continue };
                    match answer.verdict {
                        Verdict::Accepted { refused, .. } => {
                            let mut command = self.out.inflight.remove(at);
                            if let Body::Marks { gebiet, marks } = &mut command.body {
                                // newest index first, so that removing one does not move the others
                                for item in refused.iter().rev() {
                                    if (item.index as usize) < marks.len() {
                                        let gone = marks.remove(item.index as usize);
                                        out.push(Do::Tell(Notice::Refused { gebiet: gebiet.clone(), key: gone.key, reason: item.reason.clone() }));
                                    }
                                }
                            }
                            // it stays laid over the copy until the copy has reached the position of the answer
                            if head > self.base.cursor {
                                self.out.settling.push((head, command));
                            }
                        }
                        // not stored: it is sent again, under the same id
                        Verdict::Rejected { reason: Reason::Storage } => self.resend = true,
                        Verdict::Rejected { reason: Reason::Quota } => {
                            self.resend = true;
                            self.hold_until = now + self.config.quota_wait_ms;
                            out.push(Do::Tell(Notice::Later));
                        }
                        Verdict::Rejected { reason } => {
                            let command = self.out.inflight.remove(at);
                            out.push(Do::Tell(Notice::Rejected { cid: command.cid, body: command.body, reason }));
                        }
                    }
                }
                self.relay();
                self.look_ahead(now);
                out
            }
            ServerMsg::Resync { .. } => self.ask_snapshot(now),
            ServerMsg::Presence { online } => {
                self.online = online;
                Vec::new()
            }
            ServerMsg::Progress { tallies } => {
                self.base.tallies.extend(tallies);
                Vec::new()
            }
            ServerMsg::Pace { pace_ms } => {
                self.pace_ms = pace_ms;
                Vec::new()
            }
            ServerMsg::Error { code: ProtocolError::Version } => {
                self.shut = true;
                vec![Do::Tell(Notice::Update)]
            }
            ServerMsg::Error { code: ProtocolError::Forbidden } => {
                self.shut = true;
                vec![Do::Tell(Notice::Shut)]
            }
            // the server will close the channel; the device comes back
            ServerMsg::Error { .. } => Vec::new(),
        }
    }

    fn entries(&mut self, entries: Vec<Entry>, head: u64, now: u64) -> Vec<Do> {
        let mut world_changed = false;
        let could_read = self.readable(now);
        // the Lauf the person joined before the server knew it (started on this device a moment ago): say it again now that it is there
        let mut say_lauf = false;
        for entry in entries.into_iter().filter(|e| e.seq > self.base.cursor) {
            say_lauf |= matches!(&entry.event, Event::LaufSet { lauf } if lauf.rev == 1 && self.lauf.as_ref() == Some(&lauf.id));
            // a sheet that is being fetched: keep the entry until the page is here and says how far it reaches
            if let Some(kept) = entry.event.gebiet().filter(|_| of_sheet(&entry.event)).and_then(|g| self.opening.get_mut(g)) {
                kept.push(entry);
                continue;
            }
            world_changed |= !of_sheet(&entry.event);
            apply(&mut self.base.world, &mut self.base.sheets, &entry);
        }
        self.base.cursor = self.base.cursor.max(head);
        let mut out = vec![Do::SaveBase];
        if say_lauf && self.link == Link::Live {
            out.push(Do::Send(ClientMsg::Presence { lauf: self.lauf.clone() }));
        }
        let settling = self.out.settling.len();
        self.out.settling.retain(|(at, _)| *at > self.base.cursor);
        if self.out.settling.len() != settling {
            self.relay();
            out.push(Do::SaveOutbox);
            world_changed = true;
        }
        if world_changed {
            self.look_ahead(now);
            // what the person may read changed (a Gebiet went to another Gruppe): the device holds too much or was told too little, and
            // starts over. The server says so too, but that word is lost with a connection; this is not.
            if self.readable(now) != could_read {
                out.extend(self.ask_snapshot(now));
            }
        }
        out
    }

    /// The live Gebiete of the confirmed world the person may read.
    fn readable(&self, now: u64) -> std::collections::BTreeSet<fm_domain::GebietId> {
        let cx = fm_domain::Ctx::new(&self.frame.org, &self.frame.aktion, &self.me, &self.base.world, self.server_time(now), &self.frame.limits);
        let live = self.base.world.gebiete.values().filter(|h| !h.deleted).map(|h| &h.value);
        live.filter(|g| cx.may(Action::Read, g)).map(|g| g.id.clone()).collect()
    }

    /// The snapshot the device asked for: the world as the server shows it now. Sheets that are held are fetched again (what the person may
    /// see can have changed); those of Gebiete that are gone or may no longer be read are dropped.
    pub fn got_snapshot(&mut self, snapshot: Snapshot, now: u64) -> Vec<Do> {
        self.asked.remove(&None);
        self.offset = snapshot.server_now as i64 - now as i64;
        (self.base.world, self.base.cursor, self.base.tallies, self.fresh) = (snapshot.world, snapshot.head, snapshot.tallies, false);
        self.base.stale = false;
        self.look_ahead(now);
        let cx = self.ctx(now);
        let readable = |g: &fm_domain::GebietId| self.base.world.gebiet(g).is_some_and(|gebiet| cx.may(Action::Read, gebiet));
        let again: Vec<_> = self.base.sheets.keys().chain(self.opening.keys()).filter(|g| readable(g)).cloned().collect();
        self.base.sheets.clear();
        self.opening.clear();
        self.asked.clear();
        let mut out = vec![Do::SaveBase];
        // the feed starts from the snapshot, if the channel that was waiting for it is still there. If it closed meanwhile the device is not
        // connected, whatever arrives: it comes back on its own and then asks for the feed from here.
        if matches!(self.link, Link::Greeted | Link::Live) {
            self.link = Link::Live;
            self.resend = !self.out.inflight.is_empty();
            out.extend(self.subscribe());
        }
        for gebiet in again {
            self.opening.insert(gebiet.clone(), Vec::new());
            self.asked.insert(Some(gebiet.clone()), now);
            out.push(Do::FetchSheet(gebiet));
        }
        out
    }

    /// The sheet the device asked for. The entries about the Gebiet that came while it was fetched follow it, as far as the page did not
    /// already hold them.
    pub fn got_sheet(&mut self, page: SheetPage) -> Vec<Do> {
        let Some(kept) = self.opening.remove(&page.gebiet) else { return Vec::new() };
        let (gebiet, head) = (page.gebiet.clone(), page.head);
        let mut sheet = Sheet::default();
        if !page.lay_over(&mut sheet) {
            // not one of ours: asked for again on a later tick
            self.opening.insert(gebiet, kept);
            return Vec::new();
        }
        self.asked.remove(&Some(gebiet.clone()));
        for entry in kept.iter().filter(|e| e.seq > head) {
            sheet.apply(&entry.by, &entry.event);
        }
        self.base.sheets.insert(gebiet, sheet);
        vec![Do::SaveBase]
    }
}
