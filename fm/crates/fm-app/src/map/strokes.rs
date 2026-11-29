//! The gestures of the stroke tools on the map (Wischen, Lasso).
use super::{
    bridge::{self, MlMap},
    view::with,
};
use crate::app::state::Ui;
use fm_field::LngLat;
use leptos::prelude::*;
use std::{cell::Cell, rc::Rc};
use wasm_bindgen::{closure::Closure, JsCast};

/// How long a finger rests before a drawing tool takes it (as in v5), and how far it may move meanwhile (under the map's tap tolerance).
const HOLD_MS: u64 = 170;
const HOLD_SLOP_PX: f64 = 6.0;

/// One finger draws a stroke while a stroke tool is in the hand; a second finger gives the map back (pinch and pan).
///
/// A finger comes as touch events: on a phone the browser ends the pointer of a touch after its first move (`pointercancel`) and only the
/// touch events go on, so a stroke made of pointer events stopped at its first point (Plan 064, found on the owner's phone 2026-11-29).
/// Mouse and pen come as pointer events and draw at once (the mouse does not move the map while a stroke tool is in the hand, `view.rs`).
/// A finger draws after resting a moment, as in v5; a finger that moves at once moves the map.
pub fn wire(map: &MlMap, ui: Ui, stroke: RwSignal<Vec<LngLat>>, on_stroke: Callback<Vec<LngLat>>) {
    let canvas = bridge::canvas(map);
    let active = move || ui.tool.get_untracked().strokes() && ui.drawing.with_untracked(Option::is_none);
    let at = move |x: f64, y: f64| -> Option<LngLat> {
        with(|h| {
            let rect = bridge::canvas(&h.map).get_bounding_client_rect();
            let p = bridge::unproject(&h.map, x - rect.left(), y - rect.top()).to_vec();
            [p[0], p[1]]
        })
    };
    let begin = move |x: f64, y: f64| {
        if let Some(p) = at(x, y) {
            stroke.set(vec![p]);
        }
    };
    let extend = move |x: f64, y: f64| {
        if stroke.with_untracked(Vec::is_empty) {
            return;
        }
        if let Some(p) = at(x, y) {
            stroke.update(|s| s.push(p));
        }
        // a few points in, it is a stroke and not a tap: the bars step back
        if !ui.gesture.get_untracked() && stroke.with_untracked(Vec::len) >= 3 {
            ui.gesture.set(true);
        }
    };
    let finish = move || {
        if ui.gesture.get_untracked() {
            ui.gesture.set(false);
        }
        let line = stroke.get_untracked();
        stroke.set(Vec::new());
        if line.len() >= 2 {
            on_stroke.run(line);
        }
    };
    let drop_stroke = move || {
        stroke.set(Vec::new());
        if ui.gesture.get_untracked() {
            ui.gesture.set(false);
        }
    };

    // mouse and pen
    let pdown = Closure::<dyn FnMut(web_sys::PointerEvent)>::new(move |e: web_sys::PointerEvent| {
        if e.pointer_type() == "touch" || !active() || e.button() != 0 {
            return;
        }
        begin(f64::from(e.client_x()), f64::from(e.client_y()));
    });
    let pmove = Closure::<dyn FnMut(web_sys::PointerEvent)>::new(move |e: web_sys::PointerEvent| {
        if e.pointer_type() == "touch" || !active() {
            return;
        }
        extend(f64::from(e.client_x()), f64::from(e.client_y()));
    });
    let pup = Closure::<dyn FnMut(web_sys::PointerEvent)>::new(move |e: web_sys::PointerEvent| {
        if e.pointer_type() == "touch" || stroke.with_untracked(Vec::is_empty) {
            return;
        }
        finish();
    });
    for (name, f) in [("pointerdown", &pdown), ("pointermove", &pmove), ("pointerup", &pup), ("pointercancel", &pup)] {
        let _ = canvas.add_event_listener_with_callback(name, f.as_ref().unchecked_ref());
    }

    // fingers, as in v5: a finger that moves at once moves the map; one that rests a moment (HOLD_MS, within HOLD_SLOP_PX) is taken by the
    // tool, shown by a ring, and draws until it lifts; a second finger hands everything back to the map (pan, pinch, rotate)
    #[derive(Clone, Copy, PartialEq)]
    enum Phase {
        Idle,
        Waiting,
        Drawing,
        Map,
    }
    let phase = Rc::new(Cell::new(Phase::Idle));
    let start = Rc::new(Cell::new((0.0f64, 0.0f64)));
    let turn = Rc::new(Cell::new(0u32));
    let release = move || with(|h| bridge::finger_pan(&h.map, true));
    let tstart = {
        let (phase, start, turn) = (phase.clone(), start.clone(), turn.clone());
        Closure::<dyn FnMut(web_sys::TouchEvent)>::new(move |e: web_sys::TouchEvent| {
            let touches = e.touches();
            if touches.length() > 1 {
                if phase.get() == Phase::Drawing {
                    drop_stroke();
                    release();
                }
                phase.set(Phase::Map);
                return;
            }
            if !active() {
                phase.set(Phase::Map);
                return;
            }
            let Some(t) = touches.get(0) else { return };
            let at = (f64::from(t.client_x()), f64::from(t.client_y()));
            start.set(at);
            phase.set(Phase::Waiting);
            turn.set(turn.get().wrapping_add(1));
            let mine = turn.get();
            let (phase, turn) = (phase.clone(), turn.clone());
            set_timeout(
                move || {
                    if phase.get() != Phase::Waiting || turn.get() != mine || !active() {
                        return;
                    }
                    phase.set(Phase::Drawing);
                    with(|h| {
                        bridge::finger_pan(&h.map, false);
                        super::ink::arm(&h.map, at.0, at.1);
                    });
                    begin(at.0, at.1);
                },
                std::time::Duration::from_millis(HOLD_MS),
            );
        })
    };
    let tmove = {
        let (phase, start) = (phase.clone(), start.clone());
        Closure::<dyn FnMut(web_sys::TouchEvent)>::new(move |e: web_sys::TouchEvent| {
            let touches = e.touches();
            let Some(t) = touches.get(0) else { return };
            let (x, y) = (f64::from(t.client_x()), f64::from(t.client_y()));
            match phase.get() {
                // moved before the rest ran out: the finger wants the map (its pan was never switched off)
                Phase::Waiting => {
                    let (sx, sy) = start.get();
                    if (x - sx).hypot(y - sy) > HOLD_SLOP_PX {
                        phase.set(Phase::Map);
                    }
                }
                Phase::Drawing if touches.length() == 1 => {
                    // the finger draws: nothing else of the page moves with it
                    e.prevent_default();
                    extend(x, y);
                }
                _ => {}
            }
        })
    };
    let tend = {
        let phase = phase.clone();
        Closure::<dyn FnMut(web_sys::TouchEvent)>::new(move |e: web_sys::TouchEvent| {
            if e.touches().length() > 0 {
                return;
            }
            if phase.replace(Phase::Idle) == Phase::Drawing {
                release();
                if e.type_() == "touchcancel" {
                    drop_stroke();
                } else {
                    finish();
                }
            }
        })
    };
    let opts = web_sys::AddEventListenerOptions::new();
    opts.set_passive(false);
    for (name, f) in [("touchstart", &tstart), ("touchmove", &tmove), ("touchend", &tend), ("touchcancel", &tend)] {
        let _ = canvas.add_event_listener_with_callback_and_add_event_listener_options(name, f.as_ref().unchecked_ref(), &opts);
    }
    for c in [pdown, pmove, pup] {
        c.forget();
    }
    for c in [tstart, tmove, tend] {
        c.forget();
    }
}
