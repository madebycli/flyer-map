//! The whole system in one process (Plan 062 §2, Leitsatz 4). Devices (`fm_client::Device`), the server of an Aktion with its live channel
//! (`fm_aktion`), and between them a network that loses connections and a storage that fails. Nothing here is a mock of our own code: only the
//! sockets, the clock and the disk are played. Every choice comes from one seed.
use fm_aktion::{Aktion, Channel, Config, ConnState, Fault, MemJournal, Out};
use fm_client::{Device, Do, Notice, StoredBase, StoredOutbox};
use fm_domain::{Body, Caller, Frame, GebietId, Key, Limits, OpId, Reason, Sheet, Status};
use fm_protocol::{ClientMsg, ServerMsg, SheetPage, Snapshot};
use fm_testkit::{admin, aktion, command, furniture, org, Rng, NOW};
use std::collections::{BTreeMap, VecDeque};

mod people;
mod weather;

pub fn frame() -> Frame {
    Frame { org: org(), aktion: aktion(), limits: Limits::default() }
}

enum Fetch {
    Snapshot,
    Sheet(GebietId),
}

/// The answer to a fetch, on its way to the phone (it can be overtaken by frames of the channel).
enum Arrival {
    Snapshot(Result<Snapshot, Reason>),
    Sheet(GebietId, Result<SheetPage, Reason>),
}

/// One device, the person holding it, and what lies between it and the server.
pub struct Phone {
    pub who: Caller,
    pub device: Device,
    name: String,
    /// The phone's clock is off by this much (ms).
    skew: i64,
    conn: Option<u64>,
    up: VecDeque<ClientMsg>,
    down: VecDeque<ServerMsg>,
    fetches: VecDeque<Fetch>,
    arriving: VecDeque<Arrival>,
    /// What is on the phone's disk.
    disk_out: StoredOutbox,
    disk_base: Option<StoredBase>,
    /// The last thing the person set each mark to here (unless they were told it is refused), and the stamp it got.
    pub made: BTreeMap<(GebietId, Key), (OpId, Status)>,
    /// The newest stamp the phone ever gave: its stamps only go up, whatever happens to its clock or to the app.
    newest: Option<OpId>,
    pub notices: Vec<Notice>,
}

pub struct Sim {
    pub rng: Rng,
    pub now: u64,
    pub server: Aktion<MemJournal>,
    channel: Channel,
    config: Config,
    kept: BTreeMap<u64, ConnState>,
    next_conn: u64,
    pub phones: Vec<Phone>,
    /// Faults happen only while this is set.
    pub rough: bool,
    pub stats: BTreeMap<&'static str, u64>,
}

const PACE_MS: u32 = 4_000;

impl Sim {
    /// A furnished Aktion and one phone per person.
    pub fn new(seed: u64, people: Vec<Caller>) -> Sim {
        let config = Config { ring: 48, save_every: 6, part_bytes: 600, ..Config::default() };
        let mut server = Aktion::open(MemJournal::default(), frame(), config.clone()).expect("open");
        for (i, body) in furniture().into_iter().enumerate() {
            server.submit(0, &admin(), command(&format!("f{i}"), body), NOW);
        }
        assert!(server.commit().fault.is_none());
        let mut rng = Rng(seed);
        let phones = people
            .into_iter()
            .enumerate()
            .map(|(i, who)| {
                let (name, skew) = (format!("d{i}"), rng.below(240_000) as i64 - 120_000);
                let device = Device::new(frame(), who.clone(), &name, fm_client::Config::default(), None, None, NOW.saturating_add_signed(skew));
                Phone {
                    who,
                    device,
                    name,
                    skew,
                    conn: None,
                    up: VecDeque::new(),
                    down: VecDeque::new(),
                    fetches: VecDeque::new(),
                    arriving: VecDeque::new(),
                    disk_out: StoredOutbox::default(),
                    disk_base: None,
                    made: BTreeMap::new(),
                    newest: None,
                    notices: Vec::new(),
                }
            })
            .collect();
        Sim {
            rng,
            now: NOW,
            server,
            channel: Channel::new(PACE_MS),
            config,
            kept: BTreeMap::new(),
            next_conn: 100,
            phones,
            rough: true,
            stats: BTreeMap::new(),
        }
    }

    fn count(&mut self, what: &'static str) {
        *self.stats.entry(what).or_default() += 1;
    }

    fn clock(&self, p: usize) -> u64 {
        self.now.saturating_add_signed(self.phones[p].skew)
    }

    fn route(&mut self, outs: Vec<Out>) {
        for out in outs {
            match out {
                Out::Store(id, state) => {
                    self.kept.insert(id, state);
                }
                Out::Send(id, msg) => {
                    if let Some(phone) = self.phones.iter_mut().find(|p| p.conn == Some(id)) {
                        phone.down.push_back(msg);
                    }
                }
                Out::Close(id) => {
                    self.kept.remove(&id);
                    // the frames already on the way still arrive; then the phone sees the channel close
                    if let Some(p) = self.phones.iter().position(|p| p.conn == Some(id)) {
                        self.hang_up(p, false);
                    }
                }
            }
        }
    }

    /// The connection of a phone is gone. `lost`: with everything that was on the way.
    fn hang_up(&mut self, p: usize, lost: bool) {
        let now = self.clock(p);
        let Some(id) = self.phones[p].conn.take() else { return };
        self.channel.disconnect(id);
        self.kept.remove(&id);
        self.phones[p].up.clear();
        if lost {
            self.phones[p].down.clear();
        }
        // what was already sent to it still arrives; then the phone sees the channel close
        while let Some(msg) = self.phones[p].down.pop_front() {
            let dos = self.phones[p].device.frame(msg, now);
            self.perform(p, dos);
        }
        let dos = self.phones[p].device.disconnected(now);
        self.perform(p, dos);
    }

    fn perform(&mut self, p: usize, dos: Vec<Do>) {
        for what in dos {
            match what {
                Do::Connect => {
                    if self.rough && self.rng.chance(25) {
                        let now = self.clock(p);
                        let dos = self.phones[p].device.disconnected(now);
                        self.perform(p, dos);
                        continue;
                    }
                    self.next_conn += 1;
                    let id = self.next_conn;
                    self.phones[p].conn = Some(id);
                    let dos = self.phones[p].device.connected();
                    self.perform(p, dos);
                    let outs = self.channel.connect(&self.server, id, self.phones[p].who.clone(), self.now);
                    self.route(outs);
                }
                Do::Send(msg) => {
                    if self.phones[p].conn.is_some() {
                        self.phones[p].up.push_back(msg);
                    }
                }
                Do::FetchSnapshot => self.phones[p].fetches.push_back(Fetch::Snapshot),
                Do::FetchSheet(g) => self.phones[p].fetches.push_back(Fetch::Sheet(g)),
                Do::SaveOutbox => self.phones[p].disk_out = self.phones[p].device.outbox().clone(),
                Do::SaveBase => {
                    // "soon": sometimes the app dies before
                    if !self.rough || self.rng.chance(60) {
                        self.phones[p].disk_base = Some(self.phones[p].device.base().clone());
                    }
                }
                Do::Tell(notice) => {
                    let phone = &mut self.phones[p];
                    match &notice {
                        Notice::Rejected { body: Body::Marks { gebiet, marks }, .. } => {
                            for m in marks {
                                let key = (gebiet.clone(), m.key.clone());
                                if phone.made.get(&key).is_some_and(|(op, _)| *op == m.op) {
                                    phone.made.remove(&key);
                                }
                            }
                        }
                        Notice::Refused { gebiet, key, .. } => {
                            phone.made.remove(&(gebiet.clone(), key.clone()));
                        }
                        _ => {}
                    }
                    phone.notices.push(notice);
                }
            }
        }
    }

    fn commit(&mut self) {
        if self.rough && self.rng.chance(6) {
            self.server.journal_mut().fail_in = Some((1, if self.rng.chance(30) { Fault::Quota } else { Fault::Failed("sim".into()) }));
            self.count("storage faults");
        }
        let outs = self.channel.commit(&mut self.server, self.now);
        if self.server.journal_mut().fail_in.take().is_none() && self.stats.get("storage faults") != self.stats.get("armed") {
            self.count("storage faults felt");
        }
        *self.stats.entry("armed").or_default() = self.stats.get("storage faults").copied().unwrap_or(0);
        self.route(outs);
    }

    fn fetch(&mut self, p: usize) {
        let Some(fetch) = self.phones[p].fetches.pop_front() else { return };
        if self.rough && self.rng.chance(20) {
            return self.count("fetches lost");
        }
        // the host stores the open beat before anything is read
        self.commit();
        let who = self.phones[p].who.clone();
        let arrival = match fetch {
            Fetch::Snapshot => Arrival::Snapshot(self.server.snapshot(&who, self.now)),
            Fetch::Sheet(g) => {
                let page = self.server.sheet(&who, &g, self.now).map(|bytes| bytes.page().expect("a readable page"));
                Arrival::Sheet(g, page)
            }
        };
        self.phones[p].arriving.push_back(arrival);
    }

    /// The answer to a fetch reaches the phone. Frames of the channel may have overtaken it.
    fn arrive(&mut self, p: usize) {
        let Some(arrival) = self.phones[p].arriving.pop_front() else { return };
        let now = self.clock(p);
        let device = &mut self.phones[p].device;
        let dos = match arrival {
            Arrival::Snapshot(Ok(snapshot)) => device.got_snapshot(snapshot, now),
            Arrival::Snapshot(Err(reason)) => device.refused(None, &reason),
            Arrival::Sheet(_, Ok(page)) => device.got_sheet(page),
            Arrival::Sheet(g, Err(reason)) => device.refused(Some(&g), &reason),
        };
        self.perform(p, dos);
    }

    /// What the server would show this person now: the world, and the sheet of a Gebiet (when it may be read).
    pub fn truth(&mut self, who: &Caller) -> fm_domain::World {
        self.server.snapshot(who, self.now).map(|s| s.world).unwrap_or_default()
    }

    pub fn true_sheet(&mut self, who: &Caller, g: &GebietId) -> Result<Sheet, Reason> {
        let page = self.server.sheet(who, g, self.now)?.page().expect("a readable page");
        let mut sheet = Sheet::default();
        assert!(page.lay_over(&mut sheet));
        Ok(sheet)
    }
}
