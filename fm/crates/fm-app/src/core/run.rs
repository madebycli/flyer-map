//! Doing what the device says. The try-out server answers at once (it is in the same process); the real one later, through the network
//! host, whose answers come back through [`Core::feed`].
use super::{net, remote, Core, Heard, Inner, Server};
use fm_client::{Do, Notice};
use fm_domain::{map::CellId, GebietId, Reason};

fn heard(notice: Notice) -> Heard {
    match notice {
        Notice::Rejected { reason, .. } | Notice::Refused { reason, .. } => Heard::No(reason),
        Notice::Later => Heard::Later,
        Notice::Shut => Heard::Shut,
        Notice::Update => Heard::Update,
    }
}

/// Do what the device says, until it says nothing more (bounded, so that a fault in a state machine cannot hang the page).
pub fn run(inner: &mut Inner, dos: Vec<Do>, at: u64, core: Core) -> Vec<Heard> {
    let mut told = Vec::new();
    let mut todo = dos;
    for _ in 0..64 {
        if todo.is_empty() {
            break;
        }
        let mut next = Vec::new();
        for what in todo {
            fm_diag::count(do_name(&what), 1);
            if let Do::Tell(notice) = what {
                note(&notice);
                told.push(heard(notice));
                continue;
            }
            match &mut inner.server {
                Server::Remote(r) => told.extend(remote::carry_out(r, core, what, &inner.device)),
                Server::Local(local) => match what {
                    Do::Connect => {
                        next.extend(inner.device.connected());
                        for msg in local.connect(at) {
                            next.extend(inner.device.frame(msg, at));
                        }
                    }
                    Do::Send(msg) => {
                        for back in local.send(msg, at) {
                            next.extend(inner.device.frame(back, at));
                        }
                    }
                    Do::FetchSnapshot => match local.snapshot(at) {
                        Ok(s) => next.extend(inner.device.got_snapshot(s, at)),
                        Err(r) => next.extend(inner.device.refused(None, &r)),
                    },
                    Do::FetchSheet(g) => match local.sheet(&g, at) {
                        Ok(p) => next.extend(inner.device.got_sheet(p)),
                        Err(r) => next.extend(inner.device.refused(Some(&g), &r)),
                    },
                    // the try-out Aktion lives in memory: there is nothing to keep across a reload
                    Do::SaveOutbox | Do::SaveBase | Do::Tell(_) => {}
                },
            }
        }
        todo = next;
    }
    told
}

/// What the device asked for, as a counter of the diagnostics.
fn do_name(what: &Do) -> &'static str {
    match what {
        Do::Connect => "sync.connect",
        Do::Send(_) => "sync.send",
        Do::FetchSnapshot => "sync.fetch.snapshot",
        Do::FetchSheet(_) => "sync.fetch.sheet",
        Do::SaveOutbox => "store.save.outbox",
        Do::SaveBase => "store.save.base",
        Do::Tell(_) => "sync.notice",
    }
}

/// What the person is told, in the log too (the reason as its code, never the text of the edit).
fn note(notice: &fm_client::Notice) {
    use fm_client::Notice;
    let (code, level, text) = match notice {
        Notice::Rejected { .. } => ("sync.rejected", fm_diag::Level::Warn, "Änderung vom Server abgelehnt"),
        Notice::Refused { .. } => ("sync.refused", fm_diag::Level::Warn, "Markierung vom Server abgelehnt"),
        Notice::Update => ("sync.update", fm_diag::Level::Warn, "Server spricht ein neueres Protokoll"),
        Notice::Shut => ("sync.shut", fm_diag::Level::Warn, "Kein Zugang mehr zur Aktion"),
        Notice::Later => ("sync.later", fm_diag::Level::Warn, "Server für heute ausgelastet"),
    };
    fm_diag::count(code, 1);
    let why = match notice {
        Notice::Rejected { reason, .. } | Notice::Refused { reason, .. } => format!("{reason:?}").split([' ', '{', '(']).next().unwrap_or("").to_string(),
        _ => String::new(),
    };
    fm_diag::emit(level, "sync", Some(code), text, &[("why", why.into())]);
}

/// Make the map of a Gebiet on the real server: the raw data of each cell from the source, derived here, uploaded to R2 by name, pinned.
/// The raw data comes from the map source (Plan 062 §5: the device asks it, never the edge; several servers, see `source`). `report` hears
/// each step of each part.
pub async fn prepare_remote(
    core: Core,
    gebiet: GebietId,
    ring: Vec<[f64; 2]>,
    rev: u64,
    cells: Vec<CellId>,
    report: &impl Fn(u32, crate::model::making::Step),
) -> Result<u32, Reason> {
    use crate::model::making::Step;
    let mut named = Vec::new();
    for (n, cell) in cells.into_iter().enumerate() {
        let part = n as u32 + 1;
        let query = fm_maps::overpass_query(cell);
        let bytes = match super::source::fetch(&query, |host| report(part, Step::Asking(host.to_string()))).await {
            Ok(bytes) => bytes,
            Err(why) => {
                report(part, Step::Failed(why));
                return Err(Reason::Storage);
            }
        };
        report(part, Step::Deriving);
        // parsing, the street engine and the hash run on the background thread
        let (bytes, name) = super::derive::sealed(Some(&bytes), cell).await.map_err(|_| Reason::BadValue)?;
        report(part, Step::Uploading);
        let bytes = std::rc::Rc::new(bytes);
        match net::call("PUT", &format!("/v7/pieces/{name}"), Some(bytes.to_vec()), false).await {
            Ok((200 | 201, _)) => {
                // kept as loaded: opening the Gebiet next need not fetch it again
                let kept = bytes.clone();
                core.with_remote(|r| {
                    r.pieces.insert(name.clone(), kept);
                });
                named.push((name, bytes));
            }
            Ok((403, _)) => return Err(Reason::Forbidden { why: fm_domain::Why::MissingCapability }),
            _ => return Err(Reason::Storage),
        }
    }
    report(named.len() as u32, Step::Pinning);
    core.pin(&gebiet, &ring, rev, &named).await
}
