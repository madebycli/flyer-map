//! The geometry rules of Gebiete, in one place: an outline must be a proper shape, must not lie over another Gebiet of the same world and level,
//! a sub-area must lie inside its main area, and a main area must keep its sub-areas inside. The geometry itself is `flyermap-area`.
use crate::{
    answer::{Reason, RingFault},
    model::{Gebiet, Ring},
    rights::Ctx,
    world::World,
};
use flyermap_area::{check, within, DrawError};
use fm_rights::{Action, Art, GebietId};

fn shape(error: DrawError) -> Reason {
    match error {
        DrawError::TooFewPoints => Reason::BadRing { fault: RingFault::TooFewPoints },
        DrawError::SelfCrossing => Reason::BadRing { fault: RingFault::SelfCrossing },
        DrawError::TooSmall => Reason::BadRing { fault: RingFault::TooSmall },
        _ => Reason::BadValue,
    }
}

/// `[min_lng, min_lat, max_lng, max_lat]`
fn bbox(ring: &Ring) -> [f64; 4] {
    ring.iter()
        .fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])])
}

fn meet(a: [f64; 4], b: [f64; 4]) -> bool {
    a[2] >= b[0] && a[0] <= b[2] && a[3] >= b[1] && a[1] <= b[3]
}

/// The live sub-areas of a main area.
pub(super) fn children<'w>(world: &'w World, main: &'w GebietId) -> impl Iterator<Item = &'w Gebiet> {
    world.gebiete.values().filter(|h| !h.deleted).map(|h| &h.value).filter(move |g| g.parent.as_ref() == Some(main))
}

/// May `ring` be the outline of the Gebiet `this` (new or reshaped) of world `art`, inside `parent` if it is a sub-area? Sub-areas are compared with
/// their siblings, everything else with the Gebiete of its world that are not sub-areas. The Gebiet that is in the way is only named to a caller
/// who may see it.
pub(super) fn outline(world: &World, cx: &Ctx, ring: &Ring, art: Art, parent: Option<&Gebiet>, this: &GebietId) -> Result<(), Reason> {
    check(ring, &[]).map_err(shape)?;
    if parent.is_some_and(|main| !within(ring, &main.ring)) {
        return Err(Reason::OutsideParent);
    }
    let around = bbox(ring);
    let neighbours: Vec<&Gebiet> = world
        .gebiete
        .values()
        .filter(|h| !h.deleted)
        .map(|h| &h.value)
        .filter(|g| g.art == art && &g.id != this && g.parent.as_ref() == parent.map(|p| &p.id) && meet(bbox(&g.ring), around))
        .collect();
    let rings: Vec<Ring> = neighbours.iter().map(|g| g.ring.clone()).collect();
    match check(ring, &rings) {
        Ok(()) => Ok(()),
        Err(DrawError::OverlapsArea(i)) => Err(Reason::Overlaps { with: neighbours.get(i).filter(|g| cx.may(Action::Outline, g)).map(|g| g.id.clone()) }),
        Err(other) => Err(shape(other)),
    }
}

/// A main area that is reshaped must still hold all its sub-areas.
pub(super) fn children_stay(world: &World, main: &GebietId, new_ring: &Ring) -> Result<(), Reason> {
    if children(world, main).all(|child| within(&child.ring, new_ring)) {
        Ok(())
    } else {
        Err(Reason::OutsideParent)
    }
}
