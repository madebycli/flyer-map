//! What the person's gestures do: a tap or a stroke on the map, choosing a Gebiet to work in, taking a step back. The decisions about what may
//! be done are the device's (`Core`); here it is only worked out what was meant.
use super::{
    state::{Camera, Place, Tool, Ui},
    tools::{self, Hit},
};
use crate::core::Core;
use fm_domain::{Action, GebietId, Key, Status};
use fm_field::{geo, LngLat};
use leptos::prelude::*;

/// The Gebiet under a point: the smallest one that holds it (a sub-area before its main area).
pub fn gebiet_at(core: Core, at: LngLat) -> Option<GebietId> {
    core.peek(|i| {
        let mut found: Vec<(f64, GebietId)> = i
            .device
            .world()
            .gebiete
            .values()
            .filter(|h| !h.deleted && geo::contains(&h.value.ring, at))
            .map(|h| (fm_field::geo::Bounds::of(&h.value.ring).span(), h.value.id.clone()))
            .collect();
        found.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        found.into_iter().next().map(|(_, id)| id)
    })
    .flatten()
}

/// Show a Gebiet whole.
pub fn show_gebiet(core: Core, ui: Ui, gebiet: &GebietId) {
    if let Some(ring) = core.peek(|i| i.device.world().gebiet(gebiet).map(|g| g.ring.clone())).flatten() {
        let b = geo::Bounds::of(&ring);
        ui.camera.set(Some(Camera::Fit([b.min[0], b.min[1], b.max[0], b.max[1]])));
    }
}

/// Work in a Gebiet: its houses come onto the map, and a person who may mark there has the tapping tool in the hand.
pub fn work_in(core: Core, ui: Ui, gebiet: &GebietId) {
    if let Some(old) = ui.working.get_untracked() {
        if &old != gebiet {
            core.close(&old);
        }
    }
    core.open(gebiet);
    ui.working.set(Some(gebiet.clone()));
    ui.searching.set(false);
    ui.choosing.set(false);
    ui.bare.set(false);
    ui.walk.set(Vec::new());
    let may = core.peek(|i| i.device.may(Action::Mark, gebiet, crate::core::now())).unwrap_or(false);
    ui.tool.set(if may { Tool::Tap } else { Tool::Look });
    ui.picker.set(None);
    show_gebiet(core, ui, gebiet);
}

pub fn stop_working(core: Core, ui: Ui) {
    if let Some(g) = ui.working.get_untracked() {
        core.close(&g);
    }
    // done here: no longer out with a Lauf
    core.join_lauf(None);
    ui.working.set(None);
    ui.walk.set(Vec::new());
    ui.picker.set(None);
    ui.tool.set(Tool::Look);
}

/// Set keys of the Gebiet being worked in, remember the step, and say it.
pub(crate) fn apply(core: Core, ui: Ui, gebiet: &GebietId, keys: &[Key], toggle: bool) {
    let paint = ui.paint.get_untracked();
    let started = crate::diag::now();
    let Some(change) = core.peek(|i| tools::change(gebiet, keys, paint, toggle, |k| i.device.status(gebiet, k))).flatten() else { return };
    let marked = core.mark(gebiet, &change.keys, change.status);
    // how long from the finger to the colour (the device's part), how many, with which tool
    let tool = format!("{:?}", ui.tool.get_untracked()).to_lowercase();
    fm_diag::observe("marking.apply_ms", crate::diag::now() - started);
    fm_diag::observe("marking.keys", change.keys.len() as f64);
    fm_diag::count(&format!("marking.{tool}"), 1);
    fm_diag::breadcrumb(&format!("mark.{tool}"), Some(change.keys.len() as i64));
    match marked {
        Ok(()) => {
            ui.undo.update(|u| {
                u.push(change.undo);
                if u.len() > 50 {
                    u.remove(0);
                }
            });
            // more than one house: the count rises over the bar (one house is told by its colour on the map)
            let houses = change.keys.iter().filter(|k| k.kind() == Some(fm_domain::EntityKind::House)).count();
            if houses > 1 {
                ui.flash(houses.to_string(), Some(change.status));
            }
            crate::platform::feedback(change.status);
        }
        Err(reason) => {
            fm_diag::count("marking.refused", 1);
            fm_diag::emit(fm_diag::Level::Warn, "marking", Some("marking.refused"), "Markieren abgelehnt", &[("keys", change.keys.len().into())]);
            ui.say(format!("Geht nicht: {}", crate::model::words::reason(&reason)))
        }
    }
}

pub fn undo(core: Core, ui: Ui) {
    let Some(step) = ui.undo.try_update(Vec::pop).flatten() else { return };
    fm_diag::count("marking.undo", 1);
    fm_diag::breadcrumb("undo", Some(step.before.len() as i64));
    for (status, keys) in tools::undo_groups(&step) {
        if let Err(reason) = core.mark(&step.gebiet, &keys, status) {
            ui.say(format!("Geht nicht: {}", crate::model::words::reason(&reason)));
            return;
        }
    }
    ui.flash("Zurück", None);
}

/// A tap on the map.
pub fn tap(core: Core, ui: Ui, at: LngLat, m_per_px: f64) {
    // an open search (or the start panel under it) or an unfolded bar folds back first; the tap that does it marks nothing
    if ui.searching.get_untracked() {
        ui.searching.set(false);
        ui.search.set(String::new());
        return;
    }
    if ui.choosing.get_untracked() {
        ui.choosing.set(false);
        return;
    }
    if ui.picker.get_untracked().is_some() {
        ui.picker.set(None);
        return;
    }
    if ui.drawing.with_untracked(Option::is_some) {
        return draw_corner(core, ui, at, m_per_px);
    }
    let reach = tools::TAP_REACH_PX * m_per_px;
    if let Some(gebiet) = ui.working.get_untracked() {
        if let Some(ground) = core.ground(&gebiet) {
            let tool = ui.tool.get_untracked();
            // Strecke only cares for streets: a tap close to one takes the street, not a house beside it (as in v5)
            let street_first = (tool == Tool::Walk).then(|| ground.index.street_at(at, tools::STREET_FIRST_PX * m_per_px)).flatten().map(Hit::Street);
            let hit = street_first.unwrap_or_else(|| tools::hit(&ground.index, at, reach));
            match (&hit, tool) {
                (Hit::House(h), Tool::Look) => {
                    let key = ground.field.houses[*h as usize].key.clone();
                    ui.selected.set(Some(key.clone()));
                    ui.show(Place::House(gebiet, key));
                    return;
                }
                (Hit::House(h), Tool::Tap) => return apply(core, ui, &gebiet, &[ground.field.houses[*h as usize].key.clone()], true),
                // the whole street between two crossings, as in v5 (with its houses unless the person chose otherwise)
                (Hit::Street(s), Tool::Tap) => {
                    let keys = tools::street_keys(&ground.index, &ground.field, ground.index.whole_street(*s).iter().copied(), ui.marking.get_untracked());
                    return apply(core, ui, &gebiet, &keys, true);
                }
                // Strecke (as in v5): a street piece joins the way (the same piece again takes it back); a house joins or leaves by itself
                (Hit::Street(s), Tool::Walk) => {
                    let key = &ground.field.streets[*s as usize].key;
                    ui.walk.update(|w| {
                        if w.last() == Some(key) {
                            w.pop();
                        } else {
                            w.push(key.clone());
                        }
                    });
                    return;
                }
                (Hit::House(h), Tool::Walk) => {
                    let key = ground.field.houses[*h as usize].key.clone();
                    ui.walk.update(|w| match w.iter().position(|k| k == &key) {
                        Some(at) => {
                            w.remove(at);
                        }
                        None => w.push(key),
                    });
                    return;
                }
                (Hit::Nothing, _) | (_, Tool::Brush | Tool::Lasso) | (Hit::Street(..), _) => {}
            }
        }
    }
    match gebiet_at(core, at) {
        Some(g) if ui.working.get_untracked().as_ref() != Some(&g) => {
            ui.bare.set(false);
            ui.show(Place::Gebiet(g));
        }
        Some(_) => {}
        // an empty spot: an open sheet closes; with nothing open and nothing being worked on, the floating things go away or come back
        // (Plan 064 N7: the map has the whole screen on request)
        None if ui.place.with_untracked(Option::is_some) || ui.working.with_untracked(Option::is_some) => ui.close(),
        None => ui.bare.update(|b| *b = !*b),
    }
}

/// A corner of a Gebiet being drawn. Near the border of another Gebiet it snaps onto it (a corner there first), so neighbours share their
/// border instead of overlapping; a corner that would make the outline cross itself is not set (Plan 064 B1, B3).
fn draw_corner(core: Core, ui: Ui, at: LngLat, m_per_px: f64) {
    let others: Vec<Vec<[f64; 2]>> =
        core.peek(|i| i.device.world().gebiete.values().filter(|h| !h.deleted).map(|h| h.value.ring.clone()).collect()).unwrap_or_default();
    let snapped = fm_area::snap(at, &others, tools::SNAP_REACH_PX * m_per_px, tools::SNAP_CORNER_PX * m_per_px).point;
    let path = ui.drawing.get_untracked().unwrap_or_default();
    if fm_area::next_crosses(&path, snapped) {
        ui.flash("Kreuzt sich", None);
        crate::platform::tick();
        return;
    }
    ui.drawing.update(|d| {
        if let Some(points) = d {
            points.push(snapped);
        }
    });
}

/// What a stroke of a finger takes: Wischen what it passes (the houses and, as in v5, the streets under it with their houses), Lasso what
/// it holds. Also shown while the finger draws.
pub fn stroke_keys(core: Core, ui: Ui, line: &[LngLat], m_per_px: f64) -> Vec<Key> {
    let Some(gebiet) = ui.working.get_untracked() else { return Vec::new() };
    let Some(ground) = core.ground(&gebiet) else { return Vec::new() };
    let m = ui.marking.get_untracked();
    let tool = ui.tool.get_untracked();
    let (houses, streets) = match tool {
        Tool::Brush => {
            let reach = m.brush.reach_px() * m_per_px;
            (ground.index.houses_along(line, reach), ground.index.streets_along(line, reach))
        }
        Tool::Lasso if tools::is_loop(line) => (ground.index.houses_in(line), ground.index.streets_in(line)),
        _ => return Vec::new(),
    };
    // a loop takes the streets inside, not their houses outside it
    let along =
        tools::street_keys(&ground.index, &ground.field, streets, crate::app::marking::Marking { with_houses: m.with_houses && tool != Tool::Lasso, ..m });
    let mut keys: Vec<Key> = houses.into_iter().map(|i| ground.field.houses[i as usize].key.clone()).collect();
    let mut seen: std::collections::HashSet<Key> = keys.iter().cloned().collect();
    keys.extend(along.into_iter().filter(|k| seen.insert(k.clone())));
    keys
}

/// A stroke of a finger, ended: what it takes is set.
pub fn stroke(core: Core, ui: Ui, line: Vec<LngLat>, m_per_px: f64) {
    let Some(gebiet) = ui.working.get_untracked() else { return };
    if !matches!(ui.tool.get_untracked(), Tool::Brush | Tool::Lasso) {
        return;
    }
    let keys = stroke_keys(core, ui, &line, m_per_px);
    if keys.is_empty() {
        ui.flash("0", None);
        return;
    }
    apply(core, ui, &gebiet, &keys, false);
}

/// Set one house from its sheet.
pub fn set_house(core: Core, ui: Ui, gebiet: &GebietId, key: &Key, status: Status) {
    let now = core.peek(|i| i.device.status(gebiet, key)).unwrap_or(Status::Open);
    let status = if now == status { Status::Open } else { status };
    let before = ui.paint.get_untracked();
    ui.paint.set(status);
    apply(core, ui, gebiet, std::slice::from_ref(key), false);
    ui.paint.set(before);
}
