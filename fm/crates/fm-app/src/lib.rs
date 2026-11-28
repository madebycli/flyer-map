//! Flyer Map in the browser. `ui` is the design system (Material 3 Expressive), `screens` are the places of the app, `map` the map. The
//! interface is a view: what may be done and what is true is decided in `fm-client` and `fm-domain`, never here.
pub mod app;
pub mod core;
pub mod map;
pub mod model;
pub mod platform;
pub mod screens;
pub mod ui;

use leptos::prelude::*;
use wasm_bindgen::prelude::*;

#[component]
fn App() -> impl IntoView {
    let core = core::Core::new();
    let ui = app::state::Ui::new(ui::theme::stored());
    let width = platform::width_signal();
    Effect::new(move |_| {
        let form = app::state::Form::of_width(width.get());
        if ui.form.get_untracked() != form {
            // a desktop starts with its list panel open; a tablet and a phone with the map
            ui.studio.set(form == app::state::Form::Desktop);
        }
        ui.form.set(form);
        ui.wide.set(form != app::state::Form::Phone);
    });
    let device_dark = platform::dark_signal();
    Effect::new(move |_| {
        let t = ui.theme.get();
        device_dark.track();
        ui.dark.set(ui::theme::apply(t));
        if let Ok(Some(store)) = window().local_storage() {
            let _ = store.set_item(ui::theme::KEY, t.as_str());
        }
    });
    view! {
        <Show when=move || core.persona.get().is_some() fallback=move || view! { <screens::start::Start core=core /> }>
            <screens::shell::Shell core=core ui=ui />
        </Show>
    }
}

#[wasm_bindgen(start)]
pub fn start() {
    // a fault names itself in the console instead of a bare "unreachable"
    std::panic::set_hook(Box::new(|info| web_sys::console::error_1(&format!("Flyer Map: {info}").into())));
    let gallery = window().location().search().is_ok_and(|s| s.contains("baukasten"));
    ui::theme::apply(ui::theme::stored());
    if gallery {
        mount_to_body(|| view! { <screens::gallery::Gallery /> });
    } else {
        mount_to_body(|| view! { <App /> });
    }
    if let Some(splash) = document().get_element_by_id("splash") {
        splash.remove();
    }
}
