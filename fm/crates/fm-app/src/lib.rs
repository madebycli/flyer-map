//! Flyer Map in the browser. `ui` is the design system (Material 3 Expressive), `screens` are the places of the app. The interface is a
//! view: what may be done and what is true is decided in `fm-client` and `fm-domain`, never here.
pub mod screens;
pub mod ui;

use leptos::prelude::*;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(start)]
pub fn start() {
    ui::theme::apply(screens::gallery::stored_theme());
    // until the app itself is here, the page is the Baukasten: every component, alive
    mount_to_body(|| view! { <screens::gallery::Gallery /> });
    if let Some(splash) = document().get_element_by_id("splash") {
        splash.remove();
    }
}
