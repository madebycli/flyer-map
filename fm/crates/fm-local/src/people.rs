//! The people of the try-out Aktion and its directory: who has which rights, and the invitations. The same rule decides as on the real
//! server: `fm_rights::may_grant`.
use crate::{aktion, org, Local};
use fm_domain::{Caller, GruppeId, Reason, Why};
use fm_protocol::{Invite, People, PeopleAsk, Person};
use fm_rights::{may_grant, AccessSet, Action, Grant, Resource, Role, Scope};

/// As whom the app is tried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Persona {
    /// Runs the Aktion: everything.
    Admin,
    /// Leads the Gruppe Nord.
    Lead,
    /// Works in the Gruppe Nord.
    Member,
    /// Looks only.
    Viewer,
    /// Collects: takes parts of a collecting area over (Abholen).
    Helper,
}

impl Persona {
    pub const ALL: [Persona; 5] = [Persona::Admin, Persona::Lead, Persona::Member, Persona::Helper, Persona::Viewer];

    pub fn principal(self) -> &'static str {
        match self {
            Persona::Admin => "p-kim",
            Persona::Lead => "p-lea",
            Persona::Member => "p-mio",
            Persona::Viewer => "p-vera",
            Persona::Helper => "p-jo",
        }
    }
}

pub(crate) fn in_aktion() -> Scope {
    Scope::Aktion { org: org(), aktion: aktion() }
}
pub(crate) fn in_gruppe(id: &str) -> Scope {
    Scope::Gruppe { org: org(), aktion: aktion(), gruppe: GruppeId::new(id) }
}

pub(crate) fn cast() -> Vec<Person> {
    let person = |principal: &str, name: &str, role: Role, scope: Scope| Person {
        principal: principal.into(),
        name: name.into(),
        grants: vec![Grant::new(role, scope)],
    };
    vec![
        person("p-kim", "Kim Albrecht", Role::Admin, in_aktion()),
        person("p-lea", "Lea Brandt", Role::Lead, in_gruppe("nord")),
        person("p-mio", "Mio Demir", Role::Member, in_gruppe("nord")),
        person("p-anna", "Anna Schmidt", Role::Member, in_gruppe("nord")),
        person("p-ben", "Ben Okafor", Role::Member, in_gruppe("sued")),
        person("p-suse", "Suse Lang", Role::Lead, in_gruppe("sued")),
        person("p-jo", "Jo Peters", Role::Helper, in_aktion()),
        person("p-vera", "Vera Yilmaz", Role::Viewer, in_aktion()),
    ]
}

pub(crate) fn caller_of(people: &[Person], principal: &str) -> Caller {
    let grants = people.iter().find(|p| p.principal == principal).map(|p| p.grants.clone()).unwrap_or_default();
    Caller::new(principal, AccessSet::new(grants))
}

/// An invitation is good for a week.
const INVITE_MS: u64 = 7 * 24 * 60 * 60 * 1000;

impl Local {
    fn manages(&self, scope: &Scope, now: u64) -> bool {
        fm_rights::decide(&self.me().access, now, Action::ManagePeople, &Resource::of_scope(scope)).is_allowed()
    }

    fn list(&self, now: u64) -> People {
        let people =
            self.people.iter().map(|p| Person { grants: p.grants.iter().filter(|g| self.manages(&g.scope, now)).cloned().collect(), ..p.clone() }).collect();
        People { people, invites: self.invites.iter().filter(|i| i.not_after > now && self.manages(&i.scope, now)).cloned().collect() }
    }

    /// What the device asks about the people of the Aktion. The answer is the list as it is afterwards, cut to what the caller may know.
    pub fn people(&mut self, ask: PeopleAsk, now: u64) -> Result<People, Reason> {
        let no = || Reason::Forbidden { why: Why::MissingCapability };
        match ask {
            PeopleAsk::List => {}
            PeopleAsk::Invite { role, scope } => {
                if !may_grant(&self.me().access, now, role, &scope).is_allowed() {
                    return Err(no());
                }
                let letters = fm_protocol::CODE_LETTERS.as_bytes();
                let code: String = (0..fm_protocol::CODE_LEN).map(|_| letters[self.roll(letters.len() as u64) as usize] as char).collect();
                let by = self.me().principal.clone();
                self.invites.push(Invite { id: code.clone(), code, role, scope, not_after: now + INVITE_MS, by });
            }
            PeopleAsk::Withdraw { id } => {
                let Some(at) = self.invites.iter().position(|i| i.id == id) else { return Err(Reason::NotFound) };
                if !self.manages(&self.invites[at].scope, now) {
                    return Err(no());
                }
                self.invites.remove(at);
            }
            PeopleAsk::Revoke { principal, grant } => {
                // whoever could hand the right out may take it away; nobody takes their own
                if principal == self.me().principal || !may_grant(&self.me().access, now, grant.role, &grant.scope).is_allowed() {
                    return Err(no());
                }
                let Some(person) = self.people.iter_mut().find(|p| p.principal == principal) else { return Err(Reason::NotFound) };
                let before = person.grants.len();
                person.grants.retain(|g| *g != grant);
                if person.grants.len() == before {
                    return Err(Reason::NotFound);
                }
                // on the real server the edge closes the connections of somebody whose rights changed; the others here have none of their own
                // will, they just stop working
                self.others.retain(|o| o.who.principal != principal);
            }
        }
        Ok(self.list(now))
    }
}
