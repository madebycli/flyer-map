//! The only place where the rules ask for rights. Every question goes to `fm_rights::decide` with the `Resource` the thing really is (its world and
//! Gruppe as held, never as the device claims). There is no second rule set here, only two translations: from "this command on that thing" to a
//! question, and from the state to the rights that follow from it ([`effective`]).
use crate::{
    answer::{Reason, Why},
    caller::Caller,
    event::Event,
    limits::Limits,
    model::Gebiet,
    world::{Held, World},
};
use fm_rights::{decide, AccessSet, Action, AktionId, Art, Decision, Denial, GebietId, Grant, GruppeId, OrgId, Resource, Role, Scope};

/// The grants of a caller plus those that follow from the state of the Aktion: whoever has taken a Gebiet over (Abholen) works in it as a Helper
/// for as long as they hold it and still have the right that let them take it. Nothing is stored for this; giving the Gebiet back ends it.
pub fn effective(caller: &Caller, world: &World, org: &OrgId, aktion: &AktionId, now: u64) -> AccessSet {
    let mut grants = caller.access.grants.clone();
    for g in world.gebiete.values().filter(|h| !h.deleted).map(|h| &h.value) {
        if g.collected.as_ref().is_some_and(|c| c.by == caller.principal) {
            let resource = Resource::gebiet(org, aktion, &g.id, g.art, g.gruppe.as_ref());
            if decide(&caller.access, now, Action::Collect, &resource).is_allowed() {
                grants.push(Grant::new(Role::Helper, Scope::Gebiet { org: org.clone(), aktion: aktion.clone(), gebiet: g.id.clone() }));
            }
        }
    }
    AccessSet::new(grants)
}

/// What one command, or one reader, is judged with.
pub struct Ctx<'a> {
    pub org: &'a OrgId,
    pub aktion: &'a AktionId,
    pub principal: &'a str,
    /// The effective access (see [`effective`]).
    pub access: AccessSet,
    pub now: u64,
    pub limits: &'a Limits,
}

pub(crate) fn why(denial: Denial) -> Why {
    match denial {
        Denial::NoGrant => Why::NoGrant,
        Denial::Expired => Why::Expired,
        Denial::OutOfScope => Why::OutOfScope,
        Denial::WrongArt => Why::WrongArt,
        // the last two come from handing out roles, which is not a question asked here
        Denial::MissingCapability | Denial::RoleScopeMismatch | Denial::CannotHandOut => Why::MissingCapability,
    }
}

impl<'a> Ctx<'a> {
    pub fn new(org: &'a OrgId, aktion: &'a AktionId, caller: &'a Caller, world: &World, now: u64, limits: &'a Limits) -> Ctx<'a> {
        Ctx { org, aktion, principal: &caller.principal, access: effective(caller, world, org, aktion, now), now, limits }
    }
    pub fn aktion_resource(&self) -> Resource {
        Resource::aktion(self.org, self.aktion)
    }
    pub fn gruppe_resource(&self, id: &GruppeId) -> Resource {
        Resource::gruppe(self.org, self.aktion, id)
    }
    /// A Gebiet of the given world and Gruppe (the Gruppe only counts for Austeilen).
    pub fn area_resource(&self, id: &GebietId, art: Art, gruppe: Option<&GruppeId>) -> Resource {
        Resource::gebiet(self.org, self.aktion, id, art, gruppe)
    }
    pub fn gebiet_resource(&self, g: &Gebiet) -> Resource {
        self.area_resource(&g.id, g.art, g.gruppe.as_ref())
    }
    pub fn decide(&self, action: Action, resource: &Resource) -> Decision {
        decide(&self.access, self.now, action, resource)
    }
    /// The question everything starts with: may the caller come into this Aktion at all?
    pub fn enter(&self) -> Result<(), Reason> {
        self.require(Action::Enter, &self.aktion_resource())
    }
    pub fn require(&self, action: Action, resource: &Resource) -> Result<(), Reason> {
        match self.decide(action, resource) {
            Decision::Allow => Ok(()),
            Decision::Deny(denial) => Err(Reason::Forbidden { why: why(denial) }),
        }
    }
    pub fn may(&self, action: Action, g: &Gebiet) -> bool {
        self.decide(action, &self.gebiet_resource(g)).is_allowed()
    }

    /// The Gebiet (also a deleted one), if the caller may know of it (may see its outline). Whoever may not gets the same answer as for a Gebiet
    /// that is not there, so that ids cannot be probed.
    pub fn visible<'w>(&self, world: &'w World, id: &GebietId) -> Result<&'w Held<Gebiet>, Reason> {
        crate::judge::validate::id(id.as_str())?;
        world.gebiete.get(id).filter(|held| self.may(Action::Outline, &held.value)).ok_or(Reason::NotFound)
    }

    /// May the caller be told of this event? Marks, notes and Läufe of a Gebiet need the right to read it, the outline of a Gebiet and who took
    /// it over need the right to see its outline, Gruppen the right to be in the Aktion. Asked after the event is applied.
    pub fn sees(&self, world: &World, event: &Event) -> bool {
        let Some(id) = event.gebiet() else { return self.enter().is_ok() };
        let Some(held) = world.gebiete.get(id) else { return false };
        let action = match event {
            Event::GebietSet { .. } | Event::GebietRemoved { .. } | Event::Collected { .. } | Event::Released { .. } => Action::Outline,
            _ => Action::Read,
        };
        self.may(action, &held.value)
    }
}
