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
    // a tablet gives the map the room the list took; a desktop has room for both
    if ui.form.get_untracked() == crate::app::state::Form::Tablet {
        ui.studio.set(false);
    }
    ui.walk_from.set(None);
    let may = core.peek(|i| i.device.may(Action::Mark, gebiet, crate::core::now())).unwrap_or(false);
    ui.tool.set(if may { Tool::Tap } else { Tool::Look });
    // the first thing to know, said once when one arrives
    ui.say(if may {
        "Tippe auf ein Haus: es wird „Erledigt“. Nochmal tippen nimmt es zurück."
    } else {
        "Tippe auf ein Haus, um seine Hinweise zu sehen."
    });
    show_gebiet(core, ui, gebiet);
}

pub fn stop_working(core: Core, ui: Ui) {
    if let Some(g) = ui.working.get_untracked() {
        core.close(&g);
    }
    ui.working.set(None);
    ui.walk_from.set(None);
    ui.tool.set(Tool::Look);
}

/// Set keys of the Gebiet being worked in, remember the step, and say it.
fn apply(core: Core, ui: Ui, gebiet: &GebietId, keys: &[Key], toggle: bool) {
    let paint = ui.paint.get_untracked();
    let Some(change) = core.peek(|i| tools::change(gebiet, keys, paint, toggle, |k| i.device.status(gebiet, k))).flatten() else { return };
    match core.mark(gebiet, &change.keys, change.status) {
        Ok(()) => {
            ui.undo.update(|u| {
                u.push(change.undo);
                if u.len() > 50 {
                    u.remove(0);
                }
            });
            if change.keys.len() > 1 {
                ui.say(format!("{} · {}", crate::model::words::houses(change.keys.len() as u32), crate::model::words::status(change.status)));
            }
            crate::platform::feedback(change.status);
        }
        Err(reason) => ui.say(format!("Geht nicht: {}", crate::model::words::reason(&reason))),
    }
}

pub fn undo(core: Core, ui: Ui) {
    let Some(step) = ui.undo.try_update(Vec::pop).flatten() else { return };
    for (status, keys) in tools::undo_groups(&step) {
        if let Err(reason) = core.mark(&step.gebiet, &keys, status) {
            ui.say(format!("Geht nicht: {}", crate::model::words::reason(&reason)));
            return;
        }
    }
    ui.say("Zurückgenommen");
}

/// A tap on the map.
pub fn tap(core: Core, ui: Ui, at: LngLat, m_per_px: f64) {
    if ui.mode_menu.get_untracked() {
        ui.mode_menu.set(false);
        return;
    }
    if ui.drawing.with_untracked(Option::is_some) {
        ui.drawing.update(|d| {
            if let Some(points) = d {
                points.push(at);
            }
        });
        return;
    }
    let reach = tools::TAP_REACH_PX * m_per_px;
    if let Some(gebiet) = ui.working.get_untracked() {
        if let Some(ground) = core.ground(&gebiet) {
            let hit = tools::hit(&ground.index, &ground.field, at, reach);
            let tool = ui.tool.get_untracked();
            match (&hit, tool) {
                (Hit::House(h), Tool::Look) => {
                    let key = ground.field.houses[*h as usize].key.clone();
                    ui.selected.set(Some(key.clone()));
                    ui.show(Place::House(gebiet, key));
                    return;
                }
                (Hit::House(h), Tool::Tap) => return apply(core, ui, &gebiet, &[ground.field.houses[*h as usize].key.clone()], true),
                (Hit::Street(key, houses), Tool::Tap) => {
                    let mut keys: Vec<Key> = houses.iter().map(|h| ground.field.houses[*h as usize].key.clone()).collect();
                    keys.push(key.clone());
                    return apply(core, ui, &gebiet, &keys, true);
                }
                (Hit::House(h), Tool::Walk) => {
                    let key = ground.field.houses[*h as usize].key.clone();
                    match ui.walk_from.get_untracked() {
                        None => {
                            ui.walk_from.set(Some(key));
                            ui.say("Jetzt das letzte Haus der Strecke antippen");
                        }
                        Some(from) => {
                            ui.walk_from.set(None);
                            let a = ground.field.houses.iter().position(|x| x.key == from);
                            if let Some(a) = a {
                                let keys: Vec<Key> = ground
                                    .index
                                    .between(&ground.field, a as u32, *h)
                                    .into_iter()
                                    .map(|i| ground.field.houses[i as usize].key.clone())
                                    .collect();
                                apply(core, ui, &gebiet, &keys, false);
                            }
                        }
                    }
                    return;
                }
                (Hit::Nothing, _) | (_, Tool::Brush | Tool::Lasso) | (Hit::Street(..), _) => {}
            }
        }
    }
    match gebiet_at(core, at) {
        Some(g) if ui.working.get_untracked().as_ref() != Some(&g) => ui.show(Place::Gebiet(g)),
        Some(_) => {}
        None => ui.close(),
    }
}

/// A stroke of a finger: Wischen sets what it passes, Lasso what it holds.
pub fn stroke(core: Core, ui: Ui, line: Vec<LngLat>, m_per_px: f64) {
    let Some(gebiet) = ui.working.get_untracked() else { return };
    let Some(ground) = core.ground(&gebiet) else { return };
    let found = match ui.tool.get_untracked() {
        Tool::Brush => ground.index.houses_along(&line, tools::BRUSH_REACH_PX * m_per_px),
        Tool::Lasso if tools::is_loop(&line) => ground.index.houses_in(&line),
        _ => return,
    };
    let keys: Vec<Key> = found.into_iter().map(|i| ground.field.houses[i as usize].key.clone()).collect();
    if keys.is_empty() {
        ui.say("Da ist kein Haus");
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
