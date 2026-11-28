//! Where the device is, on the map: off, looking, shown, or shown and followed (the map keeps the person in the middle until a finger
//! moves it). The position never leaves the device.
use super::state::{Camera, Locate, Ui};
use leptos::prelude::*;
use std::cell::RefCell;
use wasm_bindgen::{closure::Closure, prelude::*};

#[wasm_bindgen(module = "/js/locate.js")]
extern "C" {
    fn watch(on_fix: &js_sys::Function, on_fail: &js_sys::Function) -> i32;
    fn clear(id: i32);
}

/// A position: where, and how far off it may be in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fix {
    pub at: [f64; 2],
    pub accuracy: f64,
}

type Handlers = (Closure<dyn FnMut(f64, f64, f64)>, Closure<dyn FnMut(i32)>);

thread_local! {
    /// The running watch and its handlers (dropped only after the watch is cleared).
    static WATCH: RefCell<Option<(i32, Handlers)>> = const { RefCell::new(None) };
}

/// The button: off → look (and follow once found); followed → off; shown (the map was moved) → follow again.
pub fn tap(ui: Ui) {
    match ui.locate.get_untracked() {
        Locate::Off => start(ui),
        Locate::Seeking | Locate::Following => stop(ui),
        Locate::Shown => {
            ui.locate.set(Locate::Following);
            if let Some(fix) = ui.me.get_untracked() {
                ui.camera.set(Some(Camera::Center(fix.at)));
            }
        }
    }
}

/// A finger moved the map: the position stays shown, the map no longer follows it.
pub fn moved(ui: Ui) {
    if ui.locate.get_untracked() == Locate::Following {
        ui.locate.set(Locate::Shown);
    }
}

fn start(ui: Ui) {
    ui.locate.set(Locate::Seeking);
    let on_fix = Closure::<dyn FnMut(f64, f64, f64)>::new(move |lng: f64, lat: f64, accuracy: f64| {
        let fix = Fix { at: [lng, lat], accuracy };
        ui.me.set(Some(fix));
        match ui.locate.get_untracked() {
            Locate::Seeking => {
                ui.locate.set(Locate::Following);
                ui.camera.set(Some(Camera::Center(fix.at)));
            }
            Locate::Following => ui.camera.set(Some(Camera::Center(fix.at))),
            _ => {}
        }
    });
    let on_fail = Closure::<dyn FnMut(i32)>::new(move |code: i32| {
        let found = ui.me.with_untracked(Option::is_some);
        match code {
            1 => {
                stop(ui);
                ui.say("Der Standort ist nicht freigegeben. Erlaube ihn in den Einstellungen des Browsers.");
            }
            0 => {
                stop(ui);
                ui.say("Dieses Gerät kann seinen Standort nicht bestimmen.");
            }
            // not found yet: give up; found before: keep the last one and keep watching
            _ if !found => {
                stop(ui);
                ui.say("Der Standort ist gerade nicht zu bestimmen.");
            }
            _ => {}
        }
    });
    let id = watch(on_fix.as_ref().unchecked_ref(), on_fail.as_ref().unchecked_ref());
    WATCH.with(|w| {
        if let Some((old, _)) = w.borrow_mut().replace((id, (on_fix, on_fail))) {
            clear(old);
        }
    });
}

fn stop(ui: Ui) {
    // the watch is cleared first, then its handlers go: the browser never calls a dropped one
    let gone = WATCH.with(|w| w.borrow_mut().take());
    if let Some((id, handlers)) = gone {
        clear(id);
        // dropped after this call returns: `stop` may be running inside one of them
        wasm_bindgen_futures::spawn_local(async move { drop(handlers) });
    }
    ui.locate.set(Locate::Off);
    ui.me.set(None);
}

/// The circle of `metres` around `at`, as a ring of points.
pub fn circle(at: [f64; 2], metres: f64) -> Vec<[f64; 2]> {
    let lat = metres / 111_320.0;
    let lng = lat / at[1].to_radians().cos().max(0.01);
    (0..=48).map(|i| f64::from(i) * std::f64::consts::TAU / 48.0).map(|a| [at[0] + lng * a.cos(), at[1] + lat * a.sin()]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_circle_is_closed_and_as_wide_as_said() {
        let c = circle([13.0, 51.2], 50.0);
        assert_eq!(c.first().map(|p| (p[0] * 1e9).round()), c.last().map(|p| (p[0] * 1e9).round()));
        let north = c.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
        assert!(((north - 51.2) * 111_320.0 - 50.0).abs() < 0.5);
        let east = c.iter().map(|p| p[0]).fold(f64::MIN, f64::max);
        assert!(((east - 13.0) * 111_320.0 * 51.2f64.to_radians().cos() - 50.0).abs() < 0.5);
    }
}
