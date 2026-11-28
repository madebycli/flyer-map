//! The Aktionen of a test directory: a fake that answers with who the link says asks, keeps live connections by their link, and closes
//! those a kick hits. What the Aktion itself decides is tested in `fm-aktion` and `fm-edge`; here only the directory's side counts.
use flyermap_host::http::{request::Request, response::Response};
use fm_directory::akteur::{
    link::{Link, HEADER},
    Akteure, Kick,
};
use serde_json::json;
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
};

#[derive(Default)]
pub struct FakeAkteure {
    /// Aktionen that were asked anything.
    woken: RefCell<BTreeSet<String>>,
    /// Open connections: id → (Aktion, link).
    open: RefCell<BTreeMap<String, (String, Link)>>,
    next: Cell<u64>,
    down: Cell<bool>,
}

impl FakeAkteure {
    /// The Aktionen stop answering (and being kicked).
    pub fn set_down(&self, down: bool) {
        self.down.set(down);
    }

    /// How many Aktionen were ever asked: a stranger's request must not wake one.
    pub fn woken(&self) -> usize {
        self.woken.borrow().len()
    }

    /// A live connection let in with `link`.
    pub fn connect(&self, link: Link) -> String {
        self.next.set(self.next.get() + 1);
        let id = format!("conn-{}", self.next.get());
        self.open.borrow_mut().insert(id.clone(), (link.aktion.clone(), link));
        id
    }

    pub fn is_open(&self, id: &str) -> bool {
        self.open.borrow().contains_key(id)
    }
}

impl Akteure for FakeAkteure {
    async fn call(&self, aktion: &str, request: Request) -> Result<Response, String> {
        if self.down.get() {
            return Err("down for the test".into());
        }
        self.woken.borrow_mut().insert(aktion.to_string());
        let link = request.header(HEADER).and_then(|h| Link::decode(h, aktion)).ok_or("no link")?;
        Ok(Response::json(200, &json!({ "principal": link.principal, "session": link.session, "path": request.url })))
    }

    async fn kick(&self, aktion: &str, kick: &Kick) -> Result<(), String> {
        if self.down.get() {
            return Err("down for the test".into());
        }
        self.open.borrow_mut().retain(|_, (a, link)| a != aktion || !kick.hits(link));
        Ok(())
    }
}
