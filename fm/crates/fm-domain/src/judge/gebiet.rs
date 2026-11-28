//! Gebiete: drawing, changing, deleting. The world (Austeilen or Abholen) and a sub-area's main area never change after creation. Deleting keeps
//! the Gebiet as a tombstone and its marks and notes as orphans, which the answer counts; removing them is a command of its own (`Cleanup`).
use super::{geometry, sheet, validate, Judged, J};
use crate::{
    answer::Reason,
    command::GebietIn,
    event::Event,
    map::{cells_of, is_name, MapPins, MAX_PINS},
    model::{Gebiet, LaufStatus},
    rights::Ctx,
    state::Sheets,
    world::World,
};
use fm_rights::{Action, Art, GebietId, GruppeId};

/// The Gruppe a Gebiet is given must be there; only Austeilen has one, only Abholen has a main area. Returns the main area.
fn check_shape<'w>(world: &'w World, art: Art, gruppe: Option<&GruppeId>, parent: Option<&GebietId>) -> Result<Option<&'w Gebiet>, Reason> {
    if let Some(id) = gruppe {
        validate::id(id.as_str())?;
        if art != Art::Austeilen {
            return Err(Reason::WrongArt);
        }
        if world.gruppe(id).is_none() {
            return Err(Reason::BadParent);
        }
    }
    let Some(id) = parent else { return Ok(None) };
    validate::id(id.as_str())?;
    if art != Art::Abholen {
        return Err(Reason::WrongArt);
    }
    // a main area that is there, not itself a sub-area, and not taken over (adding parts to it would change what the Helper took)
    match world.gebiet(id) {
        Some(main) if main.art == Art::Abholen && main.parent.is_none() => {
            if main.collected.is_some() {
                return Err(Reason::InUse);
            }
            Ok(Some(main))
        }
        _ => Err(Reason::BadParent),
    }
}

pub(super) fn upsert(world: &World, cx: &Ctx, input: &GebietIn) -> Result<Judged, Reason> {
    validate::id(input.id.as_str())?;
    let name = validate::name(&input.name)?;
    let ring = validate::ring(&input.ring)?;
    let wanted = cx.area_resource(&input.id, input.art, input.gruppe.as_ref());
    if input.base_rev == 0 {
        cx.require(Action::DrawArea, &wanted)?;
        let main = check_shape(world, input.art, input.gruppe.as_ref(), input.parent.as_ref())?;
        if world.gebiete.contains_key(&input.id) {
            return Err(Reason::Exists);
        }
        if world.gebiete.values().filter(|h| !h.deleted).count() as u32 >= cx.limits.max_gebiete {
            return Err(Reason::LimitReached { limit: cx.limits.max_gebiete });
        }
        geometry::outline(world, cx, &ring, input.art, main, &input.id)?;
        let gebiet = Gebiet {
            id: input.id.clone(),
            art: input.art,
            gruppe: input.gruppe.clone(),
            parent: input.parent.clone(),
            name,
            ring,
            rev: 1,
            collected: None,
            map: None,
        };
        return Ok(Judged::one(Event::GebietSet { gebiet }));
    }
    let held = cx.visible(world, &input.id)?;
    let old = &held.value;
    cx.require(Action::DrawArea, &cx.gebiet_resource(old))?;
    if held.deleted {
        return Err(Reason::Deleted);
    }
    if input.art != old.art {
        return Err(Reason::WrongArt);
    }
    if input.parent != old.parent {
        return Err(Reason::BadParent);
    }
    if input.gruppe != old.gruppe {
        // handing a Gebiet to another Gruppe takes the right to draw in both
        cx.require(Action::DrawArea, &wanted)?;
        check_shape(world, input.art, input.gruppe.as_ref(), None)?;
    }
    if old.rev != input.base_rev {
        return Err(Reason::RevMismatch { current: old.rev });
    }
    if old.name == name && old.ring == ring && old.gruppe == input.gruppe {
        return Ok(Judged::unchanged());
    }
    if old.ring != ring {
        let main = old.parent.as_ref().and_then(|p| world.gebiete.get(p)).map(|h| &h.value);
        geometry::outline(world, cx, &ring, old.art, main, &old.id)?;
        geometry::children_stay(world, &old.id, &ring)?;
    }
    let rights_moved = old.gruppe != input.gruppe;
    // a new outline may need other cells and holds other houses: its map is made again
    let map = if old.ring == ring { old.map.clone() } else { None };
    let gebiet = Gebiet { name, ring, gruppe: input.gruppe.clone(), rev: old.rev + 1, map, ..old.clone() };
    Ok(Judged { rights_moved, ..Judged::one(Event::GebietSet { gebiet }) })
}

pub(super) fn remove(world: &World, sheets: &impl Sheets, cx: &Ctx, id: &GebietId, base_rev: u64) -> J<Judged> {
    let held = cx.visible(world, id)?;
    let gebiet = &held.value;
    cx.require(Action::DrawArea, &cx.gebiet_resource(gebiet))?;
    if held.deleted {
        return Err(Reason::Deleted.into());
    }
    if gebiet.rev != base_rev {
        return Err(Reason::RevMismatch { current: gebiet.rev }.into());
    }
    if geometry::children(world, id).next().is_some() {
        return Err(Reason::HasChildren.into());
    }
    if gebiet.collected.is_some() || world.laeufe.values().any(|l| l.status == LaufStatus::Active && &l.gebiet == id) {
        return Err(Reason::InUse.into());
    }
    let orphans = sheet(sheets, id)?.counts();
    Ok(Judged { orphans: Some(orphans), ..Judged::one(Event::GebietRemoved { id: id.clone(), rev: gebiet.rev + 1 }) })
}

/// The most houses a pinned map may say a Gebiet holds.
const MAX_HOUSES: u32 = 2_000_000;

pub(super) fn pin(world: &World, cx: &Ctx, id: &GebietId, base_rev: u64, map: &MapPins) -> Result<Judged, Reason> {
    validate::id(id.as_str())?;
    let held = cx.visible(world, id)?;
    let gebiet = &held.value;
    cx.require(Action::DrawArea, &cx.gebiet_resource(gebiet))?;
    if held.deleted {
        return Err(Reason::Deleted);
    }
    if gebiet.rev != base_rev {
        return Err(Reason::RevMismatch { current: gebiet.rev });
    }
    if map.engine.is_empty() || map.engine.len() > 32 || map.houses > MAX_HOUSES || !map.pins.iter().all(|p| is_name(&p.name)) {
        return Err(Reason::BadValue);
    }
    // exactly the cells the outline needs, in their order: no piece missing, none from elsewhere
    let wanted = cells_of(&gebiet.ring).ok_or(Reason::TooLarge { limit: MAX_PINS as u32 })?;
    if map.pins.iter().map(|p| p.cell).ne(wanted.iter().copied()) {
        return Err(Reason::BadValue);
    }
    if gebiet.map.as_ref() == Some(map) {
        return Ok(Judged::unchanged());
    }
    let gebiet = Gebiet { map: Some(map.clone()), rev: gebiet.rev + 1, ..gebiet.clone() };
    Ok(Judged::one(Event::GebietSet { gebiet }))
}
