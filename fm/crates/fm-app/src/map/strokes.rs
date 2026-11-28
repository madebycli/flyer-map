//! The gestures of the stroke tools on the map (Wischen, Lasso).
use super::{
    bridge::{self, MlMap},
    view::with,
};
use crate::app::state::Ui;
use fm_field::LngLat;
use leptos::prelude::*;
use std::rc::Rc;
use wasm_bindgen::{closure::Closure, JsCast};

/// One finger draws a stroke while a stroke tool is in the hand; a second finger gives the map back (pinch and pan).
pub fn wire(map: &MlMap, ui: Ui, stroke: RwSignal<Vec<LngLat>>, on_stroke: Callback<Vec<LngLat>>) {
    let canvas = bridge::canvas(map);
    let fingers = Rc::new(std::cell::Cell::new(0i32));
    let at = move |e: &web_sys::PointerEvent| -> Option<LngLat> {
        with(|h| {
            let rect = bridge::canvas(&h.map).get_bounding_client_rect();
            let p = bridge::unproject(&h.map, f64::from(e.client_x()) - rect.left(), f64::from(e.client_y()) - rect.top()).to_vec();
            [p[0], p[1]]
        })
    };
    let active = move || ui.tool.get_untracked().strokes() && ui.drawing.with_untracked(Option::is_none);
    let down = {
        let fingers = fingers.clone();
        Closure::<dyn FnMut(web_sys::PointerEvent)>::new(move |e: web_sys::PointerEvent| {
            fingers.set(fingers.get() + 1);
            if !active() || e.button() != 0 {
                return;
            }
            if fingers.get() > 1 {
                stroke.set(Vec::new());
                with(|h| bridge::drag_pan(&h.map, true));
                return;
            }
            if let Some(p) = at(&e) {
                stroke.set(vec![p]);
            }
        })
    };
    let moved = Closure::<dyn FnMut(web_sys::PointerEvent)>::new(move |e: web_sys::PointerEvent| {
        if !active() || stroke.with_untracked(Vec::is_empty) {
            return;
        }
        if let Some(p) = at(&e) {
            stroke.update(|s| s.push(p));
        }
        // a few points in, it is a stroke and not a tap: the bars step back
        if !ui.gesture.get_untracked() && stroke.with_untracked(Vec::len) >= 3 {
            ui.gesture.set(true);
        }
    });
    let up = {
        let fingers = fingers.clone();
        Closure::<dyn FnMut(web_sys::PointerEvent)>::new(move |_e: web_sys::PointerEvent| {
            fingers.set((fingers.get() - 1).max(0));
            if ui.gesture.get_untracked() {
                ui.gesture.set(false);
            }
            let line = stroke.get_untracked();
            if line.is_empty() {
                return;
            }
            stroke.set(Vec::new());
            if fingers.get() == 0 {
                with(|h| bridge::drag_pan(&h.map, !ui.tool.get_untracked().strokes()));
            }
            if line.len() >= 2 {
                on_stroke.run(line);
            }
        })
    };
    for (name, f) in [("pointerdown", &down), ("pointermove", &moved), ("pointerup", &up), ("pointercancel", &up)] {
        let _ = canvas.add_event_listener_with_callback(name, f.as_ref().unchecked_ref());
    }
    down.forget();
    moved.forget();
    up.forget();
}
