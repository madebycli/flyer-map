//! A device wired to the real server of an Aktion, by hand: the test says when time passes, when a beat is stored, when the host brings what
//! the device asked for, and when the connection or the app dies.
#![allow(dead_code)]
use fm_aktion::{Aktion, Channel, Config as ServerConfig, MemJournal, Out};
use fm_client::{Config, Device, Do, Notice, StoredBase, StoredOutbox};
use fm_domain::{Body, Caller, Frame, GebietId, Limits, Reason, Status};
use fm_protocol::{ClientFrame, ClientMsg, SheetPage, Snapshot};
use fm_testkit::*;

pub fn frame() -> Frame {
    Frame { org: org(), aktion: aktion(), limits: Limits::default() }
}

pub const PACE: u64 = 4_000;

pub struct Rig {
    pub server: Aktion<MemJournal>,
    pub channel: Channel,
    pub device: Device,
    /// Who the edge takes the person for (their grants as they are now).
    pub who: Caller,
    pub conn: Option<u64>,
    pub conns: u64,
    pub now: u64,
    /// Frames the device sent that are held back from the server (`hold` is set).
    pub held: Vec<ClientMsg>,
    pub hold: bool,
    /// What the device asked the host to fetch, not yet brought.
    pub wants_snapshot: bool,
    pub wants_sheets: Vec<GebietId>,
    pub sent: Vec<ClientMsg>,
    pub told: Vec<Notice>,
    pub disk: (StoredOutbox, Option<StoredBase>),
    /// The host writes the copy later than the outbox (as the browser does): `SaveBase` is not done until [`Rig::write_base`].
    pub base_later: bool,
    pub cid: u64,
}

impl Rig {
    /// The furnished Aktion and a device of `who` that has never run.
    pub fn new(who: Caller) -> Rig {
        let mut server = Aktion::open(MemJournal::default(), frame(), ServerConfig::default()).expect("open");
        for (i, body) in furniture().into_iter().enumerate() {
            server.submit(0, &admin(), command(&format!("f{i}"), body), NOW);
        }
        server.commit();
        let device = Device::new(frame(), who.clone(), "dev", Config::default(), None, None, NOW);
        let channel = Channel::new(PACE as u32);
        Rig {
            server,
            channel,
            device,
            who,
            conn: None,
            conns: 0,
            now: NOW,
            held: vec![],
            hold: false,
            wants_snapshot: false,
            wants_sheets: vec![],
            sent: vec![],
            told: vec![],
            disk: (StoredOutbox::default(), None),
            base_later: false,
            cid: 0,
        }
    }

    /// Connected, with the snapshot, and the feed running.
    pub fn live(who: Caller) -> Rig {
        let mut rig = Rig::new(who);
        rig.tick(0);
        rig.bring();
        assert!(rig.device.is_live());
        rig
    }

    pub fn run(&mut self, dos: Vec<Do>) {
        for what in dos {
            match what {
                Do::Connect => {
                    self.conns += 1;
                    self.conn = Some(self.conns);
                    let dos = self.device.connected();
                    self.run(dos);
                    let outs = self.channel.connect(&self.server, self.conns, self.who.clone(), self.now);
                    self.route(outs);
                }
                Do::Send(msg) => {
                    self.sent.push(msg.clone());
                    if self.hold {
                        self.held.push(msg);
                    } else if let Some(id) = self.conn {
                        let outs = self.channel.frame(&mut self.server, id, ClientFrame::new(msg), self.now);
                        self.route(outs);
                    }
                }
                Do::FetchSnapshot => self.wants_snapshot = true,
                Do::FetchSheet(g) => self.wants_sheets.push(g),
                Do::SaveOutbox => {
                    let stored_cursor = self.disk.1.as_ref().map_or(0, |b| b.cursor);
                    self.disk.0 = self.device.outbox().keeping(&self.disk.0.settling, stored_cursor);
                }
                Do::SaveBase if self.base_later => {}
                Do::SaveBase => self.disk.1 = Some(self.device.base().clone()),
                Do::Tell(notice) => self.told.push(notice),
            }
        }
    }

    pub fn route(&mut self, outs: Vec<Out>) {
        for out in outs {
            match out {
                Out::Send(id, msg) if Some(id) == self.conn => {
                    let dos = self.device.frame(msg, self.now);
                    self.run(dos);
                }
                Out::Close(id) if Some(id) == self.conn => self.drop_connection(),
                _ => {}
            }
        }
    }

    pub fn tick(&mut self, ms: u64) {
        self.now += ms;
        let dos = self.device.tick(self.now);
        self.run(dos);
    }

    /// The server stores the open beat and everybody is told.
    pub fn beat(&mut self) {
        let outs = self.channel.commit(&mut self.server, self.now);
        self.route(outs);
    }

    pub fn page(&mut self, g: &GebietId) -> Result<SheetPage, Reason> {
        self.beat();
        self.server.sheet(&self.who, g, self.now).map(|bytes| bytes.page().expect("readable"))
    }
    pub fn snapshot(&mut self) -> Result<Snapshot, Reason> {
        self.beat();
        self.server.snapshot(&self.who, self.now)
    }

    /// The host brings everything the device asked it to fetch.
    pub fn bring(&mut self) {
        while self.wants_snapshot || !self.wants_sheets.is_empty() {
            if std::mem::take(&mut self.wants_snapshot) {
                let dos = match self.snapshot() {
                    Ok(snapshot) => self.device.got_snapshot(snapshot, self.now),
                    Err(reason) => self.device.refused(None, &reason),
                };
                self.run(dos);
            }
            for g in std::mem::take(&mut self.wants_sheets) {
                let dos = match self.page(&g) {
                    Ok(page) => self.device.got_sheet(page),
                    Err(reason) => self.device.refused(Some(&g), &reason),
                };
                self.run(dos);
            }
        }
    }

    pub fn drop_connection(&mut self) {
        if let Some(id) = self.conn.take() {
            self.channel.disconnect(id);
            let dos = self.device.disconnected(self.now);
            self.run(dos);
        }
    }

    /// The app is killed and started again from what is on the disk.
    pub fn restart(&mut self) {
        self.drop_connection();
        (self.wants_snapshot, self.wants_sheets) = (false, vec![]);
        self.device = Device::new(frame(), self.who.clone(), "dev", Config::default(), self.disk.1.clone(), Some(self.disk.0.clone()), self.now);
    }

    /// Somebody else does something, in the open beat.
    pub fn other(&mut self, who: &Caller, body: Body) {
        self.cid += 1;
        self.server.submit(0, who, command(&format!("o{}", self.cid), body), self.now);
    }

    pub fn open(&mut self, g: &str) {
        let dos = self.device.open(&gebiet(g), self.now);
        self.run(dos);
        self.bring();
    }
    pub fn mark(&mut self, g: &str, n: usize, status: Status) {
        let dos = self.device.mark(&gebiet(g), &house(n), status, self.now).expect("may mark");
        self.run(dos);
    }
    pub fn status(&self, g: &str, n: usize) -> Status {
        self.device.status(&gebiet(g), &house(n))
    }
    pub fn stored(&mut self, g: &str, n: usize) -> Option<Status> {
        self.server.sheet(&admin(), &gebiet(g), self.now).ok().and_then(|b| b.page()).and_then(|page| {
            let mut sheet = fm_domain::Sheet::default();
            page.lay_over(&mut sheet);
            sheet.marks.get(&house(n)).map(|m| m.status)
        })
    }
    pub fn commands_sent(&self) -> usize {
        self.sent.iter().filter(|m| matches!(m, ClientMsg::Commands { .. })).count()
    }
}
