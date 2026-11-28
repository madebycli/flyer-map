//! Opening an Aktion of the real server, and the ways the network host reaches the device and what it keeps.
use super::{directory, now, remote, Core, Heard, Inner, Server, INNER};
use fm_client::{Device, Do};
use leptos::prelude::*;
use std::collections::HashMap;

impl Core {
    /// Open an Aktion of the real server as `me`, with what this device kept of it.
    pub fn join(self, aktion: directory::AktionRow, me: directory::Me) {
        let at = now();
        directory::remember(&aktion, &me);
        let remote = remote::Remote::new(aktion.id.clone(), aktion.org_id.clone(), aktion.name, me.id.clone());
        let (base, out) = remote.stored();
        let frame =
            fm_domain::Frame { org: fm_domain::OrgId::new(aktion.org_id), aktion: fm_domain::AktionId::new(aktion.id), limits: fm_domain::Limits::default() };
        let node = format!("w{}", at % 1_000_000_000);
        let device = Device::new(frame, fm_domain::Caller::new(&me.id, me.access), &node, fm_client::Config::default(), base, out, at);
        INNER.with(|i| *i.borrow_mut() = Some(Inner { server: Server::Remote(Box::new(remote)), device, grounds: HashMap::new(), next_beat: at }));
        self.persona.set(None);
        self.running.set(true);
        self.pulse();
        directory::refresh(self);
    }

    /// Is the Aktion the real one (else the try-out)?
    pub fn is_remote(self) -> bool {
        self.peek(|i| matches!(i.server, Server::Remote(_))).unwrap_or(false)
    }

    /// Something came back from the network: tell the device, and do what it says.
    pub fn feed(self, f: impl FnOnce(&mut Inner, u64) -> Vec<Do>) {
        let _ = self.change(|inner, at| ((), f(inner, at)));
    }

    /// Change what the network host keeps (pieces, people), and let the screens look again.
    pub fn with_remote(self, f: impl FnOnce(&mut remote::Remote)) {
        INNER.with(|i| {
            if let Some(Inner { server: Server::Remote(r), .. }) = i.borrow_mut().as_mut() {
                f(r);
            }
        });
        self.rev.update(|r| *r += 1);
    }

    pub fn peek_remote<T>(self, f: impl FnOnce(&remote::Remote) -> T) -> Option<T> {
        self.peek(|i| match &i.server {
            Server::Remote(r) => Some(f(r)),
            Server::Local(_) => None,
        })
        .flatten()
    }

    pub fn say(self, text: &str) {
        self.heard.set(Some((now(), Heard::Said(text.to_string()))));
    }
}
