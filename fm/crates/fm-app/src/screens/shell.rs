//! The app once it runs, in the layout of its screen (`Form`): a phone or tablet has the map, the search bar on top as the way to every
//! place (each a page of its own, Plan 064 N) and one button at the bottom; a desktop a navigation rail, a list panel that stays, the map,
//! and details in a column at the end. One sheet at a time, at the object it is about.
use super::{
    bench::{Bench, DrawBench},
    controls::Rail,
    forms::{SaveDrawing, StartLauf},
    gebiet::GebietSheet,
    house::HouseSheet,
    marker::Marker,
    nav::NavRail,
    settings::{Help, Settings},
    studio::Section,
    topbar::TopBar,
};
use crate::{
    app::{
        actions,
        state::{Camera, Form, Place, Tool, Ui},
    },
    core::{snack_of, Core, Heard},
    map::MapView,
    ui::*,
};
use fm_domain::Status;
use leptos::prelude::*;

fn title(core: Core, place: &Place) -> String {
    match place {
        Place::Gebiet(g) | Place::StartLauf { gebiet: g, .. } => {
            let name = core.read(|i| i.device.world().gebiet(g).map(|x| x.name.clone())).flatten().unwrap_or_else(|| "Gebiet".into());
            if matches!(place, Place::StartLauf { .. }) {
                format!("Lauf in {name}")
            } else {
                name
            }
        }
        Place::House(g, k) => {
            core.ground(g).and_then(|gr| gr.field.houses.iter().find(|h| &h.key == k).map(|h| gr.field.address(h))).unwrap_or_else(|| "Haus".into())
        }
        Place::Lauf(id) => core
            .read(|i| {
                let w = i.device.world();
                w.laeufe.get(id).and_then(|l| w.gebiet(&l.gebiet)).map(|g| format!("Lauf in {}", g.name))
            })
            .flatten()
            .unwrap_or_else(|| "Lauf".into()),
        Place::Settings => "Einstellungen".into(),
        Place::Help => "Hilfe".into(),
        Place::Diagnose => "Diagnose".into(),
        Place::Notes(_) => "Hinweise".into(),
        Place::Gruppe(g) => core.read(|i| i.device.world().gruppe(g).map(|x| format!("Gruppe {}", x.name))).flatten().unwrap_or_else(|| "Gruppe".into()),
        Place::Invite => "Einladen".into(),
        Place::SaveDrawing => "Neues Gebiet".into(),
    }
}

#[component]
pub fn Shell(core: Core, ui: Ui) -> impl IntoView {
    // a new outline of a Gebiet ends with the drawing (P4)
    crate::app::reshape::watch(ui);
    // the screen stays on while marking, as long as that is wanted (P1, as v5)
    Effect::new(move |_| crate::platform::keep_awake(ui.awake.get() && ui.working.with(Option::is_some)));
    // diagnose mode (`?diag=1` or kept on): the readout on the map, and with `?diag=1` the panel once at the start (as v5)
    let diag_mode = crate::diag::mode();
    if web_sys::window().and_then(|w| w.location().search().ok()).is_some_and(|s| s.contains("diag=1")) {
        ui.show(Place::Diagnose);
    }
    // the device's clock: it sends on its beat, and the try-out server stores on its own
    let pulse = set_interval_with_handle(move || core.pulse(), std::time::Duration::from_millis(250)).ok();
    on_cleanup(move || {
        if let Some(h) = pulse {
            h.clear();
        }
    });
    Effect::new(move |_| {
        if let Some((_, heard)) = core.heard.get() {
            // what went well is said quietly; a message is for what went wrong (Plan 064 U9)
            match heard {
                Heard::Done(text) => ui.note(text),
                other => ui.snack.set(Some(snack_of(&other))),
            }
        }
    });
    // the first time the world is there: show all of it
    let shown = StoredValue::new(false);
    Effect::new(move |_| {
        if shown.get_value() {
            return;
        }
        let rings: Vec<[f64; 2]> =
            core.read(|i| i.device.world().gebiete.values().filter(|h| !h.deleted).flat_map(|h| h.value.ring.clone()).collect()).unwrap_or_default();
        let b = fm_field::geo::Bounds::of(&rings);
        if !b.is_empty() {
            shown.set_value(true);
            ui.camera.set(Some(Camera::Fit([b.min[0], b.min[1], b.max[0], b.max[1]])));
        }
    });
    // the keys of a desktop: Escape closes what is on top (and lets a Strecke go), Enter sets a Strecke; while working, 1 2 3 choose the status, A T W S L the tool, Ctrl+Z goes back
    let keys = window_event_listener(leptos::ev::keydown, move |e| {
        let typing = e
            .target()
            .and_then(|t| wasm_bindgen::JsCast::dyn_into::<web_sys::Element>(t).ok())
            .is_some_and(|el| matches!(el.tag_name().as_str(), "INPUT" | "TEXTAREA"));
        let key = e.key();
        if key == "Escape" {
            // a field handles its own Escape (the search folds, a filter empties)
            if typing {
                return;
            }
            if ui.searching.get_untracked() {
                ui.searching.set(false);
                ui.search.set(String::new());
            } else if ui.choosing.get_untracked() {
                ui.choosing.set(false);
            } else if ui.picker.with_untracked(Option::is_some) {
                ui.pick(None);
            } else if ui.walk.with_untracked(|w| !w.is_empty()) && ui.place.with_untracked(Option::is_none) {
                ui.walk.set(Vec::new());
            } else if ui.drawing.with_untracked(Option::is_some) && ui.place.with_untracked(Option::is_none) {
                ui.drawing.set(None);
            } else if ui.place.with_untracked(Option::is_none) && ui.studio.get_untracked() && ui.form.get_untracked() == Form::Phone {
                ui.studio.set(false);
            } else if ui.bare.get_untracked() && ui.place.with_untracked(Option::is_none) {
                ui.bare.set(false);
            } else {
                ui.close();
            }
            return;
        }
        if typing || ui.working.with_untracked(Option::is_none) || e.alt_key() {
            return;
        }
        if (e.ctrl_key() || e.meta_key()) && key.eq_ignore_ascii_case("z") {
            e.prevent_default();
            actions::undo(core, ui);
            return;
        }
        if e.ctrl_key() || e.meta_key() {
            return;
        }
        // Enter sets a Strecke being put together
        if key == "Enter" && ui.walk.with_untracked(|w| !w.is_empty()) && ui.place.with_untracked(Option::is_none) {
            e.prevent_default();
            crate::app::walk::apply(core, ui);
            return;
        }
        let status = match key.as_str() {
            "1" => Some(Status::Completed),
            "2" => Some(Status::Later),
            "3" => Some(Status::NotDeliverable),
            "4" => Some(Status::Open),
            _ => None,
        };
        if let Some(s) = status {
            ui.paint.set(s);
            if ui.tool.get_untracked() == Tool::Look {
                ui.tool.set(Tool::Tap);
            }
            ui.pick(None);
            return;
        }
        let tool = match key.to_ascii_lowercase().as_str() {
            "a" => Some(Tool::Look),
            "t" => Some(Tool::Tap),
            "w" => Some(Tool::Brush),
            "s" => Some(Tool::Walk),
            "l" => Some(Tool::Lasso),
            _ => None,
        };
        if let Some(t) = tool {
            ui.tool.set(t);
            ui.walk.set(Vec::new());
            ui.pick(None);
        }
    });
    on_cleanup(move || keys.remove());

    let on_tap = move |(at, m): ([f64; 2], f64)| actions::tap(core, ui, at, m);
    let on_stroke = move |line: Vec<[f64; 2]>| {
        let m = crate::map::view_scale();
        actions::stroke(core, ui, line, m);
    };
    let open = Signal::derive(move || ui.place.with(Option::is_some));
    let sheet_side = Signal::derive(move || ui.wide.get());
    let phone = Signal::derive(move || ui.form.get() == Form::Phone);
    let busy = Signal::derive(move || ui.working.with(Option::is_some) || ui.drawing.with(Option::is_some));
    view! {
        <div
            class=move || format!("shell {}", ui.form.get().class())
            class:with-list=move || ui.studio.get() && !phone.get()
            class:with-sheet=move || open.get() && !phone.get()
            class:working=move || ui.working.with(Option::is_some)
            class:left-hand=move || ui.left_hand.get()
            class:bare=move || ui.bare.get()
            class:moving=move || ui.gesture.get() && ui.working.with(Option::is_none)
        >
            <MapView core=core ui=ui on_tap=on_tap on_stroke=on_stroke />
            <Show when=move || !phone.get()>
                <NavRail ui=ui />
                <Show when=move || ui.studio.get()>
                    <aside class="panel" aria-label="Liste">
                        <Section core=core ui=ui />
                    </aside>
                </Show>
            </Show>
            <TopBar core=core ui=ui />
            <Rail core=core ui=ui />
            {move || {
                if ui.drawing.with(Option::is_some) {
                    view! { <DrawBench core=core ui=ui /> }.into_any()
                } else if ui.working.with(Option::is_some) {
                    view! { <Bench core=core ui=ui /> }.into_any()
                } else {
                    view! { <Marker core=core ui=ui /> }.into_any()
                }
            }}
            <Show when=move || phone.get() && ui.studio.get() && !busy.get()>
                <div class="page">
                    <Section core=core ui=ui />
                </div>
            </Show>
        </div>
        <Show when=move || !sheet_side.get()>
            <Scrim open=Signal::derive(move || open.get() && !matches!(ui.place.get(), Some(Place::House(..)))) on_close=move |()| ui.close() />
        </Show>
        {move || {
            let place = ui.place.get();
            let side = sheet_side.get();
            let Some(place) = place else {
                return view! { <Sheet open=false title="" on_close=move |()| ui.close() side=side end=true>""</Sheet> }.into_any();
            };
            let heading = Signal::derive({
                let place = place.clone();
                move || title(core, &place)
            });
            let body = match place.clone() {
                Place::Gebiet(g) => view! { <GebietSheet core=core ui=ui gebiet=g /> }.into_any(),
                Place::Lauf(l) => view! { <crate::screens::lauf::LaufSheet core=core ui=ui lauf=l /> }.into_any(),
                Place::House(g, k) => view! { <HouseSheet core=core ui=ui gebiet=g key=k /> }.into_any(),
                Place::Settings => view! { <Settings core=core ui=ui /> }.into_any(),
                Place::Help => view! { <Help /> }.into_any(),
                Place::Diagnose => view! { <crate::screens::diag::Diagnose core=core ui=ui /> }.into_any(),
                Place::Notes(g) => view! { <crate::screens::notes::NotesSheet core=core ui=ui gebiet=g /> }.into_any(),
                Place::Gruppe(g) => view! { <crate::screens::gruppe::GruppeSheet core=core ui=ui gruppe=g /> }.into_any(),
                Place::Invite => view! { <crate::screens::access::InviteSheet core=core ui=ui /> }.into_any(),
                Place::SaveDrawing => view! { <SaveDrawing core=core ui=ui /> }.into_any(),
                Place::StartLauf { gebiet, then_mark } => view! { <StartLauf core=core ui=ui gebiet=gebiet then_mark=then_mark /> }.into_any(),
            };
            let back = match place {
                Place::StartLauf { gebiet, then_mark: false } => Some(Callback::new(move |()| ui.show(Place::Gebiet(gebiet.clone())))),
                Place::Help | Place::Diagnose => Some(Callback::new(move |()| ui.show(Place::Settings))),
                Place::Notes(g) => Some(Callback::new(move |()| ui.show(Place::Gebiet(g.clone())))),
                _ => None,
            };
            match back {
                Some(back) => view! { <Sheet open=true title=heading on_close=move |()| ui.close() on_back=back side=side end=true>{body}</Sheet> }.into_any(),
                None => view! { <Sheet open=true title=heading on_close=move |()| ui.close() side=side end=true>{body}</Sheet> }.into_any(),
            }
        }}
        <Snackbar snack=ui.snack />
        <Note noted=ui.noted />
        {diag_mode.then(|| view! { <crate::screens::diag::Readout core=core ui=ui /> })}
    }
}
