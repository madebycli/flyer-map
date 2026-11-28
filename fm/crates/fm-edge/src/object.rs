//! The Durable Object of one Aktion: `fm_aktion` over the object's SQLite, and the sockets of the devices. It carries out what the native
//! parts decide: [`crate::serve`] answers requests, `Channel` decides what each socket is told; this file sends, sleeps and keeps the beat.
//!
//! Sockets use the runtime's hibernation: the object may sleep with devices connected and wakes for a frame. What it must know of a
//! connection then travels with the socket as its attachment; nothing is written for a connection.
use crate::{journal::DoJournal, serve, PACE_MS};
use flyermap_server::akteur::{
    link::{Link, HEADER},
    Kick,
};
use fm_aktion::{Aktion, Channel, Config, ConnState, Out};
use fm_domain::{AktionId, Caller, Frame, Limits, OrgId};
use fm_protocol::{ClientFrame, ServerFrame};
use serde::{Deserialize, Serialize};
use std::{cell::RefCell, time::Duration};
use worker::{durable_object, Date, DurableObject, Env, Method, Request, Response, Result, State, WebSocket, WebSocketIncomingMessage, WebSocketPair};

/// What a socket carries through a sleep of the object.
#[derive(Clone, Serialize, Deserialize)]
struct Attached {
    id: u64,
    org: String,
    aktion: String,
    session: String,
    state: ConnState,
}

struct Host {
    aktion: Aktion<DoJournal>,
    channel: Channel,
    next_id: u64,
}

#[durable_object]
pub struct AktionObject {
    state: State,
    host: RefCell<Option<Host>>,
}

fn now() -> u64 {
    Date::now().as_millis()
}

fn failure(e: impl std::fmt::Debug) -> worker::Error {
    worker::Error::RustError(format!("{e:?}"))
}

fn attached(ws: &WebSocket) -> Option<Attached> {
    ws.deserialize_attachment::<Attached>().ok().flatten()
}

impl AktionObject {
    /// Run `f` with the Aktion and its channel, opening them first if the object just woke. `link` names the Aktion for a request; without one
    /// (a socket woke the object) it is read from a socket's attachment. `None`: nobody to speak to and nothing to open.
    fn with_host<T>(&self, link: Option<&Link>, f: impl FnOnce(&mut Host) -> T) -> Result<Option<T>> {
        let mut slot = self.host.borrow_mut();
        if slot.is_none() {
            let sockets: Vec<Attached> = self.state.get_websockets().iter().filter_map(attached).collect();
            let (org, aktion) = match (link, sockets.first()) {
                (Some(l), _) => (l.org.clone(), l.aktion.clone()),
                (None, Some(a)) => (a.org.clone(), a.aktion.clone()),
                (None, None) => return Ok(None),
            };
            let frame = Frame { org: OrgId::new(org), aktion: AktionId::new(aktion), limits: Limits::default() };
            let journal = DoJournal::new(&self.state).map_err(failure)?;
            let aktion = Aktion::open(journal, frame, Config::default()).map_err(failure)?;
            let next_id = sockets.iter().map(|a| a.id).max().unwrap_or(0) + 1;
            let kept = sockets.into_iter().map(|a| (a.id, a.state)).collect();
            let channel = Channel::restore(&aktion, PACE_MS, kept, now());
            *slot = Some(Host { aktion, channel, next_id });
        }
        Ok(slot.as_mut().map(f))
    }

    /// Do what the channel decided: send frames, keep what a socket must carry, close sockets.
    fn carry_out(&self, outs: Vec<Out>) {
        for out in outs {
            match out {
                Out::Send(id, msg) => {
                    let Ok(text) = serde_json::to_string(&ServerFrame::new(msg)) else { continue };
                    for socket in self.state.get_websockets_with_tag(&id.to_string()) {
                        let _ = socket.send_with_str(&text);
                    }
                }
                Out::Store(id, state) => {
                    for socket in self.state.get_websockets_with_tag(&id.to_string()) {
                        if let Some(mut a) = attached(&socket) {
                            a.state = state.clone();
                            let _ = socket.serialize_attachment(&a);
                        }
                    }
                }
                Out::Close(id) => {
                    for socket in self.state.get_websockets_with_tag(&id.to_string()) {
                        let _ = socket.close(Some(1008), Some("closed"));
                    }
                }
            }
        }
    }

    /// The next beat: an alarm when the time passes a multiple of the pace, if none is set. One alarm stores what all devices sent.
    async fn beat_soon(&self) {
        let storage = self.state.storage();
        if matches!(storage.get_alarm().await, Ok(None)) {
            let wait = u64::from(PACE_MS) - now() % u64::from(PACE_MS);
            let _ = storage.set_alarm(Duration::from_millis(wait.max(1))).await;
        }
    }

    async fn upgrade(&self, link: Link) -> Result<Response> {
        let pair = WebSocketPair::new()?;
        let caller = Caller::new(&link.principal, link.access.clone());
        let id = self.with_host(Some(&link), |h| {
            let id = h.next_id;
            h.next_id += 1;
            id
        })?;
        let id = id.ok_or_else(|| failure("no Aktion"))?;
        // not `accept()`: the runtime keeps the socket across sleep
        self.state.accept_websocket_with_tags(&pair.server, &[&id.to_string()]);
        let state = ConnState { principal: link.principal.clone(), access: link.access.clone(), subscribed: false, lauf: None };
        let _ = pair.server.serialize_attachment(&Attached { id, org: link.org.clone(), aktion: link.aktion.clone(), session: link.session.clone(), state });
        let outs = self.with_host(Some(&link), |h| h.channel.connect(&h.aktion, id, caller, now()))?.unwrap_or_default();
        self.carry_out(outs);
        Response::from_websocket(pair.client)
    }

    fn kick(&self, body: &[u8]) -> Result<Response> {
        let Ok(kick) = serde_json::from_slice::<Kick>(body) else { return Response::error("malformed", 400) };
        let ids: Vec<u64> = self
            .state
            .get_websockets()
            .iter()
            .filter_map(attached)
            .filter(|a| {
                let person = kick.principal.as_deref().is_some_and(|p| p == a.state.principal);
                let session = kick.session.as_deref().is_some_and(|s| s == a.session);
                (person || session) && kick.except_session.as_deref() != Some(a.session.as_str())
            })
            .map(|a| a.id)
            .collect();
        if let Some(outs) = self.with_host(None, |h| h.channel.close(ids))? {
            self.carry_out(outs);
        }
        Response::ok("ok")
    }
}

impl DurableObject for AktionObject {
    fn new(state: State, _env: Env) -> Self {
        AktionObject { state, host: RefCell::new(None) }
    }

    async fn fetch(&self, mut req: Request) -> Result<Response> {
        let url = req.url()?;
        let path_and_query = match url.query() {
            Some(q) => format!("{}?{q}", url.path()),
            None => url.path().to_string(),
        };
        let body = if matches!(req.method(), Method::Post) { req.bytes().await.unwrap_or_default() } else { Vec::new() };
        if url.path() == "/kick" && matches!(req.method(), Method::Post) {
            return self.kick(&body);
        }
        let Some(link) = req.headers().get(HEADER)?.as_deref().and_then(Link::decode_unbound) else { return Response::error("no link", 400) };
        if url.path() == "/live" && req.headers().get("upgrade")?.as_deref() == Some("websocket") {
            return self.upgrade(link).await;
        }
        let Some(part) = serve::part(&path_and_query) else { return Response::error("not found", 404) };
        let caller = Caller::new(&link.principal, link.access.clone());
        let served = self.with_host(Some(&link), |h| serve::serve(&mut h.aktion, &mut h.channel, &caller, part, &body, now()))?;
        let served = served.ok_or_else(|| failure("no Aktion"))?;
        self.carry_out(served.outs);
        let mut response = Response::from_bytes(served.body)?.with_status(served.status);
        response.headers_mut().set("content-type", "application/json")?;
        Ok(response)
    }

    async fn websocket_message(&self, ws: WebSocket, message: WebSocketIncomingMessage) -> Result<()> {
        let WebSocketIncomingMessage::String(text) = message else {
            let _ = ws.close(Some(1003), Some("text frames only"));
            return Ok(());
        };
        let Some(id) = attached(&ws).map(|a| a.id) else { return Ok(()) };
        let Ok(frame) = serde_json::from_str::<ClientFrame>(&text) else {
            let _ = ws.close(Some(1007), Some("malformed"));
            return Ok(());
        };
        // who is there is told with the beat: subscribing or saying where one is wants one, as commands do
        let tells = matches!(frame.msg, fm_protocol::ClientMsg::Subscribe { .. } | fm_protocol::ClientMsg::Presence { .. });
        let open = self.with_host(None, |h| {
            let outs = h.channel.frame(&mut h.aktion, id, frame, now());
            (outs, h.aktion.has_open() || tells)
        })?;
        if let Some((outs, open)) = open {
            self.carry_out(outs);
            if open {
                self.beat_soon().await;
            }
        }
        Ok(())
    }

    async fn websocket_close(&self, ws: WebSocket, _code: usize, _reason: String, _was_clean: bool) -> Result<()> {
        let _ = ws.close(Some(1000), Some("bye"));
        self.gone(&ws).await
    }

    async fn websocket_error(&self, ws: WebSocket, _error: worker::Error) -> Result<()> {
        self.gone(&ws).await
    }

    async fn alarm(&self) -> Result<Response> {
        let outs = self.with_host(None, |h| {
            let mut outs = h.channel.commit(&mut h.aktion, now());
            outs.extend(h.channel.sweep(&h.aktion, now()));
            outs
        })?;
        if let Some(outs) = outs {
            self.carry_out(outs);
        }
        Response::ok("ok")
    }
}

impl AktionObject {
    async fn gone(&self, ws: &WebSocket) -> Result<()> {
        let Some(id) = attached(ws).map(|a| a.id) else { return Ok(()) };
        if self.with_host(None, |h| h.channel.disconnect(id))?.is_some() {
            // who is there is told with the next beat
            self.beat_soon().await;
        }
        Ok(())
    }
}
