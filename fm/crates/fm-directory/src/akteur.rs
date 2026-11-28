//! The way from the directory to the Aktion of an Aktion (its Durable Object). The directory works out who asks and may go in
//! ([`crate::api::akteur`]); the Aktion decides everything else. [`link`] is what it tells the Aktion about the caller; the edge implements
//! [`Akteure`] over the Durable Objects, tests with a fake.
use flyermap_host::http::{request::Request, response::Response};
use serde::{Deserialize, Serialize};

pub use crate::link::{self, Link};

/// How the directory reaches the Aktion of an Aktion. A request carries the caller as `link::HEADER`.
#[allow(async_fn_in_trait)] // single-threaded hosts (the Worker, the tests): no Send bound wanted
pub trait Akteure {
    /// The internal request (`POST /push`, `GET /snapshot`, …) to the Aktion `aktion`. `Err` carries what went wrong, for the log only.
    async fn call(&self, aktion: &str, request: Request) -> Result<Response, String>;

    /// Close the live connections `kick` names, in the Aktion `aktion`.
    async fn kick(&self, aktion: &str, kick: &Kick) -> Result<(), String>;
}

/// The directory without Aktionen: every call fails. What `App::new` starts with.
pub struct NoAkteure;

impl Akteure for NoAkteure {
    async fn call(&self, _aktion: &str, _request: Request) -> Result<Response, String> {
        Err("no Akteure configured".into())
    }

    async fn kick(&self, _aktion: &str, _kick: &Kick) -> Result<(), String> {
        Ok(())
    }
}

/// Whom to drop when rights end: a person (all their devices), one session, or all of a person's sessions but one (signing the other
/// devices out). The directory sends it when a grant or a session is revoked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kick {
    #[serde(default)]
    pub principal: Option<String>,
    #[serde(default)]
    pub session: Option<String>,
    #[serde(default)]
    pub except_session: Option<String>,
}

impl Kick {
    pub fn person(principal: &str) -> Kick {
        Kick { principal: Some(principal.into()), ..Kick::default() }
    }

    pub fn session(principal: &str, session: &str) -> Kick {
        Kick { principal: Some(principal.into()), session: Some(session.into()), ..Kick::default() }
    }

    pub fn others(principal: &str, keep: &str) -> Kick {
        Kick { principal: Some(principal.into()), except_session: Some(keep.into()), ..Kick::default() }
    }

    /// Does it hit the connection of `principal` in `session`? Everything it names must match, and a kick that names neither a person nor a
    /// session hits nobody (never everybody).
    pub fn hits_one(&self, principal: &str, session: &str) -> bool {
        (self.principal.is_some() || self.session.is_some())
            && self.principal.as_deref().is_none_or(|p| p == principal)
            && self.session.as_deref().is_none_or(|s| s == session)
            && self.except_session.as_deref().is_none_or(|s| s != session)
    }

    pub fn hits(&self, link: &Link) -> bool {
        self.hits_one(&link.principal, &link.session)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flyermap_identity::{AccessSet, Grant, OrgId, Role, Scope};

    #[test]
    fn an_empty_kick_hits_nobody_and_a_full_one_only_what_it_names() {
        let grants = vec![Grant::new(Role::Member, Scope::Organisation { org: OrgId::new("o1") })];
        let link = Link::new("o1", "a1", "per_1", "ses_1", &AccessSet::new(grants));
        assert!(!Kick::default().hits(&link), "nothing named, nobody hit");
        assert!(Kick::person("per_1").hits(&link));
        assert!(Kick { session: Some("ses_1".into()), ..Kick::default() }.hits(&link));
        assert!(!Kick::session("per_1", "ses_2").hits(&link), "both must match");
        assert!(!Kick { principal: Some("per_2".into()), ..Kick::default() }.hits(&link));
        assert!(Kick::others("per_1", "ses_2").hits(&link), "the other devices go");
        assert!(!Kick::others("per_1", "ses_1").hits(&link), "the device that asked stays");
    }
}
