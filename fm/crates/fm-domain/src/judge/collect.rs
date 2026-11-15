//! Abholen: taking a Gebiet over and giving it back. Whoever holds it works in it (see `rights::effective`); only a Gebiet without sub-areas can
//! be taken, and only the one who took it, or whoever runs the Aktion, gives it back.
use super::{geometry::children, Judged};
use crate::{answer::Reason, event::Event, rights::Ctx, world::World};
use fm_rights::{Action, Art, GebietId};

pub(super) fn take(world: &World, cx: &Ctx, id: &GebietId) -> Result<Judged, Reason> {
    let held = cx.visible(world, id)?;
    let gebiet = &held.value;
    cx.require(Action::Collect, &cx.gebiet_resource(gebiet))?;
    if held.deleted {
        return Err(Reason::Deleted);
    }
    if gebiet.art != Art::Abholen {
        return Err(Reason::WrongArt);
    }
    if gebiet.collected.is_some() {
        return Err(Reason::NotFree);
    }
    if children(world, id).next().is_some() {
        return Err(Reason::NotLeaf);
    }
    Ok(Judged::one(Event::Collected { gebiet: id.clone(), by: cx.principal.to_string(), at: cx.now }))
}

pub(super) fn give_back(world: &World, cx: &Ctx, id: &GebietId) -> Result<Judged, Reason> {
    let held = cx.visible(world, id)?;
    let gebiet = &held.value;
    let Some(collected) = gebiet.collected.as_ref().filter(|_| !held.deleted) else {
        cx.require(Action::Collect, &cx.gebiet_resource(gebiet))?;
        return Err(Reason::NotCollected);
    };
    if collected.by == cx.principal {
        cx.require(Action::Collect, &cx.gebiet_resource(gebiet))?;
    } else {
        cx.require(Action::ManageAktion, &cx.aktion_resource())?;
    }
    Ok(Judged::one(Event::Released { gebiet: id.clone() }))
}
