//! A new outline for a Gebiet (Plan 064 P4, as v5): its corners go into the drawing mode; one takes corners back, sets new ones (they snap
//! onto neighbours as for a new Gebiet), or starts over; "Fertig" saves it. A Gebiet with a new outline holds other houses: its map is made
//! again on this device. Whether the outline may be (no overlap, its Abholen parts still inside) is the rules' to say (`judge::gebiet`).
use super::state::{Camera, Ui};
use crate::{core::Core, model::words};
use fm_domain::{Body, GebietId, GebietIn};
use leptos::prelude::*;

/// The outlines the drawing snaps to and must not overlap: every Gebiet but the one being reshaped.
pub fn others(core: Core, ui: Ui) -> Vec<Vec<[f64; 2]>> {
    let skip = ui.reshaping.get_untracked();
    core.peek(|i| i.device.world().gebiete.values().filter(|h| !h.deleted && Some(&h.value.id) != skip.as_ref()).map(|h| h.value.ring.clone()).collect())
        .unwrap_or_default()
}

/// Start: the corners of the Gebiet in the drawing, the map on it.
pub fn start(core: Core, ui: Ui, g: &GebietId) {
    let Some(ring) = core.peek(|i| i.device.world().gebiet(g).map(|x| x.ring.clone())).flatten() else { return };
    let mut corners = ring.clone();
    if corners.len() > 1 && corners.first() == corners.last() {
        corners.pop();
    }
    super::actions::stop_working(core, ui);
    ui.close();
    ui.reshaping.set(Some(g.clone()));
    ui.drawing.set(Some(corners));
    let b = fm_field::geo::Bounds::of(&ring);
    ui.camera.set(Some(Camera::Fit([b.min[0], b.min[1], b.max[0], b.max[1]])));
    fm_diag::breadcrumb("gebiet.reshape", None);
}

/// The drawing ended without saving: no longer reshaping.
pub fn watch(ui: Ui) {
    Effect::new(move |_| {
        if ui.drawing.with(Option::is_none) {
            if ui.reshaping.with_untracked(Option::is_some) {
                ui.reshaping.set(None);
            }
            // a part of a collecting area, saved or given up (P9)
            if ui.part_of.with_untracked(Option::is_some) && ui.place.with_untracked(|p| !matches!(p, Some(super::state::Place::SaveDrawing))) {
                ui.part_of.set(None);
            }
        }
    });
}

/// Save the new outline (closed, along a neighbour's border where it begins and ends on one), then make the map anew.
pub fn save(core: Core, ui: Ui) {
    let Some(g) = ui.reshaping.get_untracked() else { return };
    let corners = ui.drawing.get_untracked().unwrap_or_default();
    let Some(old) = core.peek(|i| i.device.world().gebiet(&g).cloned()).flatten() else { return };
    let o = others(core, ui);
    let ring = fm_area::along_neighbour(&corners, &o).unwrap_or_else(|| {
        let mut ring = corners.clone();
        if let Some(first) = ring.first().copied() {
            ring.push(first);
        }
        ring
    });
    let body = Body::Gebiet { gebiet: GebietIn { id: old.id, art: old.art, gruppe: old.gruppe, parent: old.parent, name: old.name, ring, base_rev: old.rev } };
    if let Err(r) = core.check(&body) {
        ui.say(format!("Geht so nicht: {}", words::reason(&r)));
        return;
    }
    core.act(body);
    ui.reshaping.set(None);
    ui.drawing.set(None);
    core.prepare_map(&g, move |done: Result<u32, fm_domain::Reason>| match done {
        Ok(houses) => ui.note(format!("Umriss gespeichert · {}", words::houses(houses))),
        Err(reason) => ui.say(format!("Umriss gespeichert, die Häuser noch nicht: {}", words::reason(&reason))),
    });
}
