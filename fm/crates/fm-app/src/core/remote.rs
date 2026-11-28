//! The real server: the live channel on a WebSocket, the snapshot, sheets and pieces of map over HTTP, and what must survive the app on the
//! device itself. This is a host of `fm_client::Device`: it does what the device says and tells it what came back. Nothing here decides.
use super::{net, Core};
use fm_client::{Do, StoredBase, StoredOutbox};
use fm_domain::{GebietId, Reason};
use fm_protocol::{ClientFrame, ClientMsg, ServerFrame, SheetPage, Snapshot};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
};
use wasm_bindgen::{closure::Closure, JsCast};
use web_sys::{MessageEvent, WebSocket};

/// One Aktion on the server, as this device reaches it.
pub struct Remote {
    pub aktion: String,
    pub org: String,
    pub name: String,
    /// Who is signed in (the key of what is kept on the device).
    pub person: String,
    ws: Option<WebSocket>,
    /// Loaded pieces of map, by name, and the names being loaded.
    pub pieces: HashMap<String, Rc<Vec<u8>>>,
    pub loading: HashSet<String>,
    /// What the directory last said about the people, and the codes made on this device (the directory shows a code once).
    pub people: Option<fm_protocol::People>,
    /// Who holds which grant, and the directory's id of it (to end it).
    pub grant_ids: Vec<(String, fm_rights::Grant, String)>,
    pub codes: HashMap<String, String>,
}

type Handler = Closure<dyn FnMut(web_sys::Event)>;

thread_local! {
    /// The handlers of the socket: kept as long as it lives.
    static HANDLERS: RefCell<Vec<Handler>> = const { RefCell::new(Vec::new()) };
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

impl Remote {
    pub fn new(aktion: String, org: String, name: String, person: String) -> Remote {
        Remote {
            aktion,
            org,
            name,
            person,
            ws: None,
            pieces: HashMap::new(),
            loading: HashSet::new(),
            people: None,
            grant_ids: Vec::new(),
            codes: HashMap::new(),
        }
    }

    fn key(&self, what: &str) -> String {
        format!("fm7/{what}/{}/{}", self.person, self.aktion)
    }

    /// What was kept on this device when the app last ran here.
    pub fn stored(&self) -> (Option<StoredBase>, Option<StoredOutbox>) {
        let read = |k: String| storage().and_then(|s| s.get_item(&k).ok().flatten());
        let base = read(self.key("base")).and_then(|t| serde_json::from_str(&t).ok());
        let out = read(self.key("out")).and_then(|t| serde_json::from_str(&t).ok());
        (base, out)
    }

    /// Keep it now. The outbox must be written before anything else happens: an edit the person saw take effect survives the app.
    pub fn keep(&self, what: &str, json: String) {
        if let Some(s) = storage() {
            let _ = s.set_item(&self.key(what), &json);
        }
    }

    fn path(&self, part: &str) -> String {
        format!("/v6/aktionen/{}/{part}", self.aktion)
    }

    pub fn send(&self, msg: ClientMsg) {
        if let (Some(ws), Ok(text)) = (&self.ws, serde_json::to_string(&ClientFrame::new(msg))) {
            if ws.ready_state() == WebSocket::OPEN {
                let _ = ws.send_with_str(&text);
            }
        }
    }

    pub fn close(&mut self) {
        if let Some(ws) = self.ws.take() {
            // unhook first: the close event comes later, after the handlers below are gone
            ws.set_onopen(None);
            ws.set_onmessage(None);
            ws.set_onclose(None);
            let _ = ws.close();
        }
        HANDLERS.with(|h| h.borrow_mut().clear());
    }

    /// Open the live channel. What it brings goes to the device through `core`.
    pub fn connect(&mut self, core: Core) {
        self.close();
        let Some(window) = web_sys::window() else { return };
        let location = window.location();
        let scheme = if location.protocol().ok().as_deref() == Some("https:") { "wss" } else { "ws" };
        let url = format!("{scheme}://{}{}", location.host().unwrap_or_default(), self.path("live"));
        let Ok(ws) = WebSocket::new(&url) else {
            // told later, never while the device is being asked
            wasm_bindgen_futures::spawn_local(async move { core.feed(|inner, at| inner.device.disconnected(at)) });
            return;
        };
        let on_open = Closure::<dyn FnMut(web_sys::Event)>::new(move |_| core.feed(|inner, _| inner.device.connected()));
        let on_message = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
            let Some(text) = e.dyn_ref::<MessageEvent>().and_then(|m| m.data().as_string()) else { return };
            if let Ok(frame) = serde_json::from_str::<ServerFrame>(&text) {
                core.feed(move |inner, at| inner.device.frame(frame.msg, at));
            }
        });
        let on_close = Closure::<dyn FnMut(web_sys::Event)>::new(move |_| core.feed(|inner, at| inner.device.disconnected(at)));
        ws.set_onopen(Some(on_open.as_ref().unchecked_ref()));
        ws.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
        ws.set_onclose(Some(on_close.as_ref().unchecked_ref()));
        HANDLERS.with(|h| h.borrow_mut().extend([on_open, on_message, on_close]));
        self.ws = Some(ws);
    }

    pub fn fetch_snapshot(&self, core: Core) {
        let path = self.path("snapshot");
        wasm_bindgen_futures::spawn_local(async move {
            match net::call("GET", &path, None, false).await {
                Ok((200, bytes)) => {
                    if let Ok(s) = serde_json::from_slice::<Snapshot>(&bytes) {
                        core.feed(move |inner, at| inner.device.got_snapshot(s, at));
                    }
                }
                Ok((403 | 404, _)) => core.feed(|inner, _| inner.device.refused(None, &Reason::Forbidden { why: fm_domain::Why::NoGrant })),
                // anything else: the device asks again
                _ => {}
            }
        });
    }

    pub fn fetch_sheet(&self, core: Core, gebiet: GebietId) {
        let path = format!("{}?gebiet={}", self.path("marks"), gebiet.as_str());
        wasm_bindgen_futures::spawn_local(async move {
            match net::call("GET", &path, None, false).await {
                Ok((200, bytes)) => {
                    if let Ok(page) = serde_json::from_slice::<SheetPage>(&bytes) {
                        core.feed(move |inner, _| inner.device.got_sheet(page));
                    }
                }
                Ok((403, _)) => core.feed(move |inner, _| inner.device.refused(Some(&gebiet), &Reason::Forbidden { why: fm_domain::Why::OutOfScope })),
                Ok((404, _)) => core.feed(move |inner, _| inner.device.refused(Some(&gebiet), &Reason::NotFound)),
                _ => {}
            }
        });
    }

    /// Load a piece of map by its name, once. The bytes are checked against the name when they are read.
    pub fn load_piece(&mut self, core: Core, name: &str) {
        if self.pieces.contains_key(name) || !self.loading.insert(name.to_string()) {
            return;
        }
        let name = name.to_string();
        wasm_bindgen_futures::spawn_local(async move {
            let got = net::call("GET", &format!("/v7/pieces/{name}"), None, false).await;
            core.with_remote(move |r| {
                r.loading.remove(&name);
                if let Ok((200, bytes)) = got {
                    r.pieces.insert(name, Rc::new(bytes));
                }
            });
        });
    }
}

/// Do one thing the device said, on the network.
pub fn carry_out(remote: &mut Remote, core: Core, what: Do, device: &fm_client::Device) {
    match what {
        Do::Connect => remote.connect(core),
        Do::Send(msg) => remote.send(msg),
        Do::FetchSnapshot => remote.fetch_snapshot(core),
        Do::FetchSheet(g) => remote.fetch_sheet(core, g),
        Do::SaveOutbox => remote.keep("out", serde_json::to_string(device.outbox()).unwrap_or_default()),
        Do::SaveBase => remote.keep("base", serde_json::to_string(device.base()).unwrap_or_default()),
        Do::Tell(_) => {}
    }
}
