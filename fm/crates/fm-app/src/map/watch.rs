//! The map for the diagnostics: how long the style took, faults and lost graphics (counted, never their text: it can hold addresses),
//! and a probe of what it holds (layers, sources, tiles: they must not grow with use).
use super::{bridge, view::with};
use wasm_bindgen::{prelude::*, JsCast};

pub fn faults(map: &bridge::MlMap, made: f64) {
    let first = std::cell::Cell::new(true);
    let loaded = Closure::<dyn FnMut()>::new(move || {
        if first.replace(false) {
            fm_diag::observe("map.style_ms", crate::diag::now() - made);
        }
        fm_diag::count("map.style.load", 1);
    });
    bridge::on(map, "style.load", loaded.as_ref().unchecked_ref());
    loaded.forget();
    let fault = Closure::<dyn FnMut(String)>::new(|kind: String| {
        let (code, level, text) = match kind.as_str() {
            "context-lost" => ("map.context_lost", fm_diag::Level::Warn, "Grafik vom Browser entzogen"),
            "context-restored" => ("map.context_restored", fm_diag::Level::Info, "Grafik wiederhergestellt"),
            _ => ("map.error", fm_diag::Level::Warn, "Fehler der Karte"),
        };
        fm_diag::count(code, 1);
        fm_diag::emit(level, "map", Some(code), text, &[]);
    });
    bridge::watch_faults(map, fault.as_ref().unchecked_ref());
    fault.forget();
    crate::diag::with(|r| {
        r.register_probe("map", || with(|h| bridge::stats(&h.map)).and_then(|v| serde_wasm(&v)).unwrap_or_default());
    });
}

fn serde_wasm(v: &JsValue) -> Option<serde_json::Value> {
    let text = js_sys::JSON::stringify(v).ok()?.as_string()?;
    serde_json::from_str(&text).ok()
}

/// The street map under ours, on request (P1): again whenever the style was put on anew.
pub fn basemap(ui: crate::app::state::Ui, epoch: leptos::prelude::RwSignal<u32>) {
    use leptos::prelude::*;
    Effect::new(move |_| {
        epoch.track();
        let on = ui.basemap.get();
        with(|h| bridge::basemap(&h.map, on));
    });
}

/// The houses with a hint or note on them carry a ring, and the Sonder-Marker stand as points (P8): again whenever the notes or the houses
/// change.
pub fn notes(core: crate::core::Core, ui: crate::app::state::Ui, drawn: leptos::prelude::RwSignal<u32>) {
    use leptos::prelude::*;
    // the points go to the map only when they changed (or the map was drawn anew): not with every mark
    Effect::new(move |last: Option<(u32, String)>| {
        let epoch = drawn.get();
        core.rev.track();
        let worked = ui.working.get();
        let sheet = worked.as_ref().and_then(|g| core.peek(|i| i.device.sheet(g)).flatten());
        let pins = match (&sheet, worked.as_ref().and_then(|g| core.ground(g))) {
            (Some(s), Some(ground)) => super::layers::pins(&ground.field, s.notes.values()),
            _ => super::layers::pins(&fm_field::Field::default(), []),
        };
        if last.as_ref() != Some(&(epoch, pins.clone())) {
            with(|h| bridge::set_data(&h.map, super::layers::PINS, &pins));
        }
        let keys: Vec<fm_domain::Key> = sheet
            .map(|s| {
                let mut k: Vec<_> = s.notes.values().filter(|n| !n.deleted).map(|n| n.key.clone()).collect();
                k.sort();
                k.dedup();
                k
            })
            .unwrap_or_default();
        with(|h| h.note.set(&h.map, "note", keys));
        (epoch, pins)
    });
}
