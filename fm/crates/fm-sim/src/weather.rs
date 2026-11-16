//! The weather: what happens next, what breaks, and how everything comes to rest when it clears.
use crate::{frame, Phone, Sim, PACE_MS};
use fm_aktion::{Aktion, Channel};
use fm_client::Device;
use fm_protocol::ClientFrame;

impl Sim {
    /// The app is killed and started again: what is on the disk is all it has.
    pub(crate) fn crash(&mut self, p: usize) {
        assert_eq!(&self.phones[p].disk_out, self.phones[p].device.outbox(), "every change of the outbox was said, so it is on the disk");
        self.hang_up(p, true);
        // and the person may have set the phone's clock meanwhile
        if self.rng.chance(40) {
            self.phones[p].skew = self.rng.below(240_000) as i64 - 120_000;
        }
        let now = self.clock(p);
        let phone = &mut self.phones[p];
        phone.fetches.clear();
        phone.arriving.clear();
        phone.device =
            Device::new(frame(), phone.who.clone(), &phone.name, fm_client::Config::default(), phone.disk_base.clone(), Some(phone.disk_out.clone()), now);
        self.count("crashes");
    }

    /// The server sleeps and wakes: memory is gone, the storage and the sockets are not. A beat that was open is lost.
    pub(crate) fn sleep(&mut self) {
        let journal = std::mem::take(self.server.journal_mut());
        self.server = Aktion::open(journal, frame(), self.config.clone()).expect("wake");
        self.channel = Channel::restore(&self.server, PACE_MS, self.kept.iter().map(|(id, s)| (*id, s.clone())).collect(), self.now);
        self.count("sleeps");
    }

    /// A phone for which `ready` holds, if there is one.
    pub(crate) fn any(&mut self, ready: impl Fn(&Phone) -> bool) -> Option<usize> {
        let able: Vec<usize> = (0..self.phones.len()).filter(|p| ready(&self.phones[*p])).collect();
        (!able.is_empty()).then(|| *self.rng.pick(&able))
    }

    /// One thing happens. Most of the time the system works; now and then something breaks.
    pub fn step(&mut self) {
        self.now += 1 + self.rng.below(700) as u64;
        let p = self.rng.below(self.phones.len());
        match self.rng.below(1000) {
            0..=199 => self.act(p),
            200..=349 => {
                let now = self.clock(p);
                let dos = self.phones[p].device.tick(now);
                self.perform(p, dos);
            }
            350..=519 => {
                let Some(p) = self.any(|phone| phone.conn.is_some() && !phone.up.is_empty()) else { return };
                if let (Some(id), Some(msg)) = (self.phones[p].conn, self.phones[p].up.pop_front()) {
                    let outs = self.channel.frame(&mut self.server, id, ClientFrame::new(msg), self.now);
                    self.route(outs);
                }
            }
            520..=619 => self.commit(),
            620..=829 => {
                let Some(p) = self.any(|phone| !phone.down.is_empty()) else { return };
                if let Some(msg) = self.phones[p].down.pop_front() {
                    let now = self.clock(p);
                    let dos = self.phones[p].device.frame(msg, now);
                    self.perform(p, dos);
                }
            }
            830..=899 => {
                if let Some(p) = self.any(|phone| !phone.fetches.is_empty()) {
                    self.fetch(p);
                }
            }
            900..=969 => {
                if let Some(p) = self.any(|phone| !phone.arriving.is_empty()) {
                    self.arrive(p);
                }
            }
            _ if !self.rough => {}
            970..=984 => {
                self.hang_up(p, true);
                self.count("connections lost");
            }
            985..=990 => self.crash(p),
            991..=994 => self.sleep(),
            _ => {
                self.server.rest().ok();
            }
        }
    }

    /// The weather clears: no more faults, and everything is carried out until nothing is on the way and nobody waits for an answer.
    pub fn settle(&mut self) {
        self.rough = false;
        for round in 0..20_000 {
            self.now += 250;
            for p in 0..self.phones.len() {
                let now = self.clock(p);
                let dos = self.phones[p].device.tick(now);
                self.perform(p, dos);
                while let (Some(id), Some(msg)) = (self.phones[p].conn, self.phones[p].up.pop_front()) {
                    let outs = self.channel.frame(&mut self.server, id, ClientFrame::new(msg), self.now);
                    self.route(outs);
                }
                self.fetch(p);
                self.arrive(p);
            }
            self.commit();
            for p in 0..self.phones.len() {
                while let Some(msg) = self.phones[p].down.pop_front() {
                    let now = self.clock(p);
                    let dos = self.phones[p].device.frame(msg, now);
                    self.perform(p, dos);
                }
            }
            let quiet = |p: &Phone| {
                p.device.waiting() == 0
                    && p.device.outbox().settling.is_empty()
                    && p.fetches.is_empty()
                    && p.arriving.is_empty()
                    && p.device.asking() == 0
                    && p.up.is_empty()
                    && p.down.is_empty()
                    && p.device.cursor() == self.server.head()
            };
            if round > 5 && self.phones.iter().all(quiet) {
                return;
            }
        }
        let stuck: Vec<String> = (0..self.phones.len()).map(|p| self.describe(p)).collect();
        panic!("the system does not come to rest (head {}, floor {}):\n{}", self.server.head(), self.server.floor(), stuck.join("\n"));
    }
}
