//! What the people in the simulation do with their phones.
use crate::Sim;
use fm_domain::{Body, Counts, GebietId, Key, Sheet};
use fm_testkit::{gebiet, house, random_body};

impl Sim {
    /// The person does something: marks, writes a note, opens a Gebiet, or (those who may) changes the world.
    pub(crate) fn act(&mut self, p: usize) {
        let now = self.clock(p);
        let world = self.phones[p].device.world().clone();
        if self.rng.chance(15) {
            let g = gebiet(self.rng.pick(&["a1", "a2", "h1", "h2"]));
            let dos = if self.rng.chance(80) { self.phones[p].device.open(&g, now) } else { self.phones[p].device.close(&g) };
            return self.perform(p, dos);
        }
        let who = self.phones[p].who.clone();
        let counts = |g: &str, keys: Option<&[Key]>| {
            let on = |key: &Key| keys.is_none_or(|k| k.contains(key));
            self.phones[p].device.sheet(&gebiet(g)).map_or(Counts::default(), |s: Sheet| Counts {
                marks: s.live_marks().filter(|(k, _)| on(k)).count() as u32,
                notes: s.notes.values().filter(|n| !n.deleted && on(&n.key)).count() as u32,
            })
        };
        let server_now = self.now;
        let body = random_body(&mut self.rng, &world, server_now, &who, &counts);
        let mut wide = (self.rng.chance(50), self.rng.below(4_000));
        // people mostly work where they may: four times out of five a mark goes to a Gebiet the phone believes its person may mark in
        let mine: Vec<GebietId> = world.gebiete.keys().filter(|g| self.phones[p].device.may(fm_domain::Action::Mark, g, now)).cloned().collect();
        let own = (!mine.is_empty() && self.rng.chance(80)).then(|| self.rng.pick(&mine).clone());
        let phone = &mut self.phones[p];
        let dos = match body {
            Body::Marks { gebiet, marks } => {
                let gebiet = own.unwrap_or(gebiet);
                let mut dos = Vec::new();
                for m in marks {
                    // half of the marks go to houses hardly anybody else touches: an edit that is lost there stays lost and is seen
                    let key = if wide.0 { house(100 + wide.1) } else { m.key };
                    wide = (!wide.0, wide.1 / 7 + 13);
                    if let Ok(more) = phone.device.mark(&gebiet, &key, m.status, now) {
                        let stamp = phone.device.outbox().marks[&gebiet][&key].op.clone();
                        assert!(phone.newest.as_ref().is_none_or(|before| *before < stamp), "{}: a stamp that is not later than the one before", phone.name);
                        phone.newest = Some(stamp.clone());
                        phone.made.insert((gebiet.clone(), key), (stamp, m.status));
                        dos.extend(more);
                    }
                }
                dos
            }
            Body::Note { note } => phone
                .device
                .note(Some(note.id), &note.gebiet, &note.key, note.flag, &note.text, note.pin.as_ref(), note.deleted, now)
                .map(|(_, dos)| dos)
                .unwrap_or_default(),
            other => phone.device.act(other, now).1,
        };
        self.count("acts");
        self.perform(p, dos);
    }

    /// Where a phone stands, for a failure message.
    pub fn describe(&self, p: usize) -> String {
        let phone = &self.phones[p];
        let out = phone.device.outbox();
        format!(
            "{} ({}): conn {:?} subscribed {:?} live {} cursor {} asking {} | gathered {} queue {} inflight {} settling {:?} | up {} down {} fetches {} arriving {} | last notices {:?}",
            phone.name,
            phone.who.principal,
            phone.conn,
            phone.conn.and_then(|id| self.channel.is_subscribed(id)),
            phone.device.is_live(),
            phone.device.cursor(),
            phone.device.asking(),
            out.marks.values().map(|m| m.len()).sum::<usize>() + out.notes.len(),
            out.queue.len(),
            out.inflight.len(),
            out.settling.iter().map(|(at, _)| *at).collect::<Vec<_>>(),
            phone.up.len(),
            phone.down.len(),
            phone.fetches.len(),
            phone.arriving.len(),
            phone.notices.iter().rev().take(3).collect::<Vec<_>>(),
        )
    }
}
