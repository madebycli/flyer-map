//! The app's one connection to its data: the device (`fm_client::Device`, the same state machine the simulation proves) and the server it
//! talks to. In this build that server is the try-out Aktion on the device itself (`fm_local`); the network host comes with the Cloudflare
//! edge. The interface never holds data of its own: it reads through [`Core`] and re-reads when `rev` moves.
use crate::ui::Snack;
use fm_client::{Device, Do, Notice};
use fm_domain::{Body, CommandId, GebietId, Key, NoteId, Reason, Status};
use fm_field::{Field, Index};
use fm_local::{Local, Persona};
use leptos::prelude::*;
use std::{cell::RefCell, collections::HashMap, rc::Rc};

/// A Gebiet's houses and streets, with the index the tools ask.
pub struct Ground {
    pub field: Field,
    pub index: Index,
}

pub struct Inner {
    pub local: Local,
    pub device: Device,
    pub persona: Persona,
    /// Put together from the pinned pieces, per Gebiet and the pins they were made from.
    grounds: HashMap<GebietId, (Vec<String>, Rc<Ground>)>,
    next_beat: u64,
}

thread_local! {
    static INNER: RefCell<Option<Inner>> = const { RefCell::new(None) };
}

/// What happened that the person should hear about, in words.
#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    /// The server said no to something the person did.
    No(Reason),
    /// The server has used up its day: edits wait on the device.
    Later,
    /// Access to the Aktion is gone.
    Shut,
    /// The app is older than the server.
    Update,
}

/// The handle the interface holds. It is `Copy`: every closure can have one.
#[derive(Clone, Copy)]
pub struct Core {
    /// Moves whenever anything the person can see may have changed.
    pub rev: RwSignal<u64>,
    /// The last thing heard (for the snackbar and the banner).
    pub heard: RwSignal<Option<(u64, Heard)>>,
    /// The persona the app is tried as; `None` before the person has chosen.
    pub persona: RwSignal<Option<Persona>>,
}

pub fn now() -> u64 {
    js_sys::Date::now() as u64
}

impl Core {
    pub fn new() -> Core {
        Core { rev: RwSignal::new(0), heard: RwSignal::new(None), persona: RwSignal::new(None) }
    }

    /// Start (or start over) as `persona`: a fresh try-out Aktion and a fresh device.
    pub fn start(self, persona: Persona) {
        let at = now();
        let local = Local::new(persona, at);
        let node = format!("w{}", at % 1_000_000);
        let device = Device::new(fm_local::frame(), local.me().clone(), &node, fm_client::Config::default(), None, None, at);
        INNER.with(|i| *i.borrow_mut() = Some(Inner { local, device, persona, grounds: HashMap::new(), next_beat: at }));
        self.persona.set(Some(persona));
        self.pulse();
    }

    pub fn stop(self) {
        INNER.with(|i| *i.borrow_mut() = None);
        self.persona.set(None);
        self.rev.update(|r| *r += 1);
    }

    /// Read the state. `None` before [`Core::start`]. Tracks `rev`, so a view that reads through here follows every change.
    pub fn read<T>(self, f: impl FnOnce(&Inner) -> T) -> Option<T> {
        self.rev.track();
        INNER.with(|i| i.borrow().as_ref().map(f))
    }

    /// Read without following changes (in event handlers).
    pub fn peek<T>(self, f: impl FnOnce(&Inner) -> T) -> Option<T> {
        INNER.with(|i| i.borrow().as_ref().map(f))
    }

    fn change<T>(self, f: impl FnOnce(&mut Inner, u64) -> (T, Vec<Do>)) -> Option<T> {
        let at = now();
        let out = INNER.with(|i| {
            let mut guard = i.borrow_mut();
            let inner = guard.as_mut()?;
            let (value, dos) = f(inner, at);
            let heard = run(inner, dos, at);
            Some((value, heard))
        });
        let (value, heard) = out?;
        self.tell(heard);
        self.rev.update(|r| *r += 1);
        Some(value)
    }

    fn tell(self, heard: Vec<Heard>) {
        if let Some(last) = heard.into_iter().last() {
            self.heard.set(Some((now(), last)));
        }
    }

    /// The clock moved: the device sends on its beat, the server stores on its own.
    pub fn pulse(self) {
        let moved = self.change(|inner, at| {
            let mut dos = inner.device.tick(at);
            if at >= inner.next_beat {
                inner.next_beat = at + u64::from(fm_local::PACE_MS);
                let msgs = inner.local.beat(at);
                for msg in msgs {
                    dos.extend(inner.device.frame(msg, at));
                }
            }
            ((), dos)
        });
        let _ = moved;
    }

    pub fn mark(self, gebiet: &GebietId, keys: &[Key], status: Status) -> Result<(), Reason> {
        self.change(|inner, at| {
            let mut dos = Vec::new();
            for key in keys {
                match inner.device.mark(gebiet, key, status, at) {
                    Ok(more) => dos.extend(more),
                    Err(reason) => return (Err(reason), dos),
                }
            }
            (Ok(()), dos)
        })
        .unwrap_or(Err(Reason::NotFound))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn note(
        self,
        id: Option<NoteId>,
        gebiet: &GebietId,
        key: &Key,
        flag: Option<fm_domain::note::Flag>,
        text: &str,
        deleted: bool,
    ) -> Result<NoteId, Reason> {
        self.change(|inner, at| match inner.device.note(id, gebiet, key, flag, text, deleted, at) {
            Ok((id, dos)) => (Ok(id), dos),
            Err(reason) => (Err(reason), Vec::new()),
        })
        .unwrap_or(Err(Reason::NotFound))
    }

    /// Would the rules take this now? (Judged on the device, at once; the server decides.)
    pub fn check(self, body: &Body) -> Result<(), Reason> {
        self.peek(|inner| inner.device.check(body, now())).unwrap_or(Err(Reason::NotFound))
    }

    pub fn act(self, body: Body) -> Option<CommandId> {
        self.change(|inner, at| inner.device.act(body, at))
    }

    pub fn open(self, gebiet: &GebietId) {
        let _ = self.change(|inner, at| ((), inner.device.open(gebiet, at)));
    }

    pub fn close(self, gebiet: &GebietId) {
        let _ = self.change(|inner, _| ((), inner.device.close(gebiet)));
    }

    /// The houses and streets of a Gebiet (derived once, then kept).
    pub fn ground(self, gebiet: &GebietId) -> Option<Rc<Ground>> {
        INNER.with(|i| {
            let mut guard = i.borrow_mut();
            let inner = guard.as_mut()?;
            let g = inner.device.world().gebiet(gebiet)?.clone();
            let names: Vec<String> = g.map.as_ref()?.pins.iter().map(|p| p.name.clone()).collect();
            if let Some((made_of, ground)) = inner.grounds.get(gebiet) {
                if *made_of == names {
                    return Some(ground.clone());
                }
            }
            // the pieces as the store holds them (the try-out server; at the real edge, R2), checked against their names
            let field = inner.local.pinned_field(&g)?;
            let ground = Rc::new(Ground { index: Index::new(&field), field });
            inner.grounds.insert(gebiet.clone(), (names, ground.clone()));
            Some(ground)
        })
    }

    /// Make the map of a Gebiet that has none (it was just drawn): derive the pieces of its cells from the source, upload them, pin them.
    /// The work of the device of whoever may draw it; every other device then only loads. Answers how many houses it holds.
    pub fn prepare_map(self, gebiet: &GebietId) -> Result<u32, Reason> {
        let out = INNER.with(|i| {
            let mut guard = i.borrow_mut();
            let inner = guard.as_mut().ok_or(Reason::NotFound)?;
            let g = inner.device.world().gebiet(gebiet).ok_or(Reason::NotFound)?.clone();
            let cells = fm_domain::map::cells_of(&g.ring).ok_or(Reason::TooLarge { limit: fm_domain::map::MAX_PINS as u32 })?;
            let mut named = Vec::new();
            for cell in cells {
                let piece = fm_maps::derive(&inner.local.source(cell), cell).map_err(|_| Reason::BadValue)?;
                let name = inner.local.upload(piece.bytes())?;
                named.push((name, piece));
            }
            let map = fm_maps::pins(&g.ring, &named).ok_or(Reason::BadValue)?;
            let houses = map.houses;
            let body = Body::MapPin { gebiet: gebiet.clone(), base_rev: g.rev, map };
            inner.device.check(&body, now())?;
            Ok((houses, body))
        });
        let (houses, body) = out?;
        self.act(body);
        Ok(houses)
    }

    /// Ask the directory about the people of the Aktion.
    pub fn people(self, ask: fm_protocol::PeopleAsk) -> Result<fm_protocol::People, Reason> {
        let changes = ask != fm_protocol::PeopleAsk::List;
        let out = INNER.with(|i| i.borrow_mut().as_mut().map(|inner| inner.local.people(ask, now())));
        if changes {
            self.rev.update(|r| *r += 1);
        }
        out.unwrap_or(Err(Reason::NotFound))
    }
}

impl Default for Core {
    fn default() -> Core {
        Core::new()
    }
}

/// Do what the device says, until it says nothing more. Answers come back at once: the server is in the same process.
fn run(inner: &mut Inner, dos: Vec<Do>, at: u64) -> Vec<Heard> {
    let mut heard = Vec::new();
    let mut todo = dos;
    // a bound, so that a fault in a state machine cannot hang the page
    for _ in 0..64 {
        if todo.is_empty() {
            break;
        }
        let mut next = Vec::new();
        for what in todo {
            match what {
                Do::Connect => {
                    next.extend(inner.device.connected());
                    for msg in inner.local.connect(at) {
                        next.extend(inner.device.frame(msg, at));
                    }
                }
                Do::Send(msg) => {
                    for back in inner.local.send(msg, at) {
                        next.extend(inner.device.frame(back, at));
                    }
                }
                Do::FetchSnapshot => match inner.local.snapshot(at) {
                    Ok(s) => next.extend(inner.device.got_snapshot(s, at)),
                    Err(r) => next.extend(inner.device.refused(None, &r)),
                },
                Do::FetchSheet(g) => match inner.local.sheet(&g, at) {
                    Ok(p) => next.extend(inner.device.got_sheet(p)),
                    Err(r) => next.extend(inner.device.refused(Some(&g), &r)),
                },
                // the try-out Aktion lives in memory: there is nothing to keep across a reload
                Do::SaveOutbox | Do::SaveBase => {}
                Do::Tell(notice) => heard.push(match notice {
                    Notice::Rejected { reason, .. } | Notice::Refused { reason, .. } => Heard::No(reason),
                    Notice::Later => Heard::Later,
                    Notice::Shut => Heard::Shut,
                    Notice::Update => Heard::Update,
                }),
            }
        }
        todo = next;
    }
    heard
}

/// The words for what was heard.
pub fn snack_of(heard: &Heard) -> Snack {
    Snack::say(match heard {
        Heard::No(reason) => format!("Nicht gespeichert: {}", crate::model::words::reason(reason)),
        Heard::Later => "Der Server ist für heute voll. Deine Änderungen warten auf dem Gerät.".into(),
        Heard::Shut => "Du hast keinen Zugang mehr zu dieser Aktion.".into(),
        Heard::Update => "Es gibt eine neue Version der App. Bitte neu laden.".into(),
    })
}
