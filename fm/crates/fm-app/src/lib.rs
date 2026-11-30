//! Flyer Map in the browser. `ui` is the design system (Material 3 Expressive), `screens` are the places of the app, `map` the map. The
//! interface is a view: what may be done and what is true is decided in `fm-client` and `fm-domain`, never here.
pub mod app;
pub mod core;
pub mod diag;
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
    diag::probes::register(core);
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
        <Show when=move || core.running.get() fallback=move || view! { <screens::start::Start core=core /> }>
            <screens::shell::Shell core=core ui=ui />
        </Show>
    }
}

/// After a fault the app cannot go on (the WebAssembly is stopped): a plain page element, made without the app, says so and offers a reload.
/// In a real Aktion every edit the person saw take effect is in the outbox already, so a reload loses none.
fn crashed() {
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else { return };
    if doc.get_element_by_id("crash").is_some() {
        return;
    }
    let Ok(el) = doc.create_element("div") else { return };
    el.set_id("crash");
    let _ = el.set_attribute("role", "alertdialog");
    let _ = el.set_attribute("aria-modal", "true");
    let _ = el.set_attribute("aria-labelledby", "crash-title");
    // only a real Aktion keeps edits on the device; the try-out starts over
    let said = match core::kept_on_device() {
        Some(true) => "Die App muss neu laden. Deine Markierungen sind auf dem Gerät gesichert und gehen danach raus.",
        Some(false) => "Die App muss neu laden. Die Probe-Aktion beginnt danach von vorn.",
        None => "Die App muss neu laden.",
    };
    el.set_inner_html(&format!(
        "<div class=\"crash-card\"><h2 id=\"crash-title\">Etwas ist schiefgelaufen</h2><p>{said}</p><a class=\"btn filled\" href=\"\">Neu laden</a></div>"
    ));
    if let Some(body) = doc.body() {
        let _ = body.append_child(&el);
    }
}

#[wasm_bindgen(start)]
pub fn start() {
    // a fault names itself in the console instead of a bare "unreachable", and the person is told instead of left with a frozen screen
    diag::install();
    std::panic::set_hook(Box::new(|info| {
        web_sys::console::error_1(&format!("Flyer Map: {info}").into());
        // kept for the next page (the panel shows it under "Vorherige Sitzung")
        diag::fault(&info.to_string());
        crashed();
    }));
    if window().location().search().is_ok_and(|s| s.contains("debug")) {
        // the browser checks can see what a fault looks like
        let fault = Closure::<dyn Fn()>::new(|| panic!("asked to fail"));
        let _ = js_sys::Reflect::set(&window(), &"__fmFail".into(), fault.as_ref());
        fault.forget();
        // and the diagnostics report, for a check that fails to say what the device went through
        let report = Closure::<dyn Fn() -> String>::new(|| diag::report(&diag::version(), Vec::new()));
        let _ = js_sys::Reflect::set(&window(), &"__fmDiag".into(), report.as_ref());
        report.forget();
    }
    let gallery = window().location().search().is_ok_and(|s| s.contains("baukasten"));
    ui::theme::apply(ui::theme::stored());
    ui::theme::apply_accent(ui::theme::stored_accent());
    if gallery {
        mount_to_body(|| view! { <screens::gallery::Gallery /> });
    } else {
        mount_to_body(|| view! { <App /> });
    }
    if let Some(splash) = document().get_element_by_id("splash") {
        splash.remove();
    }
}
