//! The app once it runs: the map over the whole screen, the search bar and the live strip on top, the rail at the side, the marking bar and
//! the mode button at the bottom; the Studio as a column on a wide screen; one sheet at a time, at the object it is about.
use super::{
    controls::{DrawBar, IdleBar, Rail, WorkBar},
    forms::{SaveDrawing, StartLauf},
    gebiet::GebietSheet,
    house::HouseSheet,
    settings::{Help, Settings},
    studio::Studio,
    topbar::TopBar,
};
use crate::{
    app::{
        actions,
        state::{Camera, Place, Ui},
    },
    core::{snack_of, Core},
    map::MapView,
    ui::*,
};
use leptos::prelude::*;

fn title(core: Core, place: &Place) -> String {
    match place {
        Place::Gebiet(g) | Place::StartLauf(g) => {
            let name = core.read(|i| i.device.world().gebiet(g).map(|x| x.name.clone())).flatten().unwrap_or_else(|| "Gebiet".into());
            if matches!(place, Place::StartLauf(_)) {
                format!("Lauf in {name}")
            } else {
                name
            }
        }
        Place::House(g, k) => {
            core.ground(g).and_then(|gr| gr.field.houses.iter().find(|h| &h.key == k).map(|h| gr.field.address(h))).unwrap_or_else(|| "Haus".into())
        }
        Place::Studio => "Studio".into(),
        Place::Settings => "Einstellungen".into(),
        Place::Help => "Hilfe".into(),
        Place::SaveDrawing => "Neues Gebiet".into(),
    }
}

#[component]
pub fn Shell(core: Core, ui: Ui) -> impl IntoView {
    // the device's clock: it sends on its beat, and the try-out server stores on its own
    let pulse = set_interval_with_handle(move || core.pulse(), std::time::Duration::from_millis(250)).ok();
    on_cleanup(move || {
        if let Some(h) = pulse {
            h.clear();
        }
    });
    Effect::new(move |_| {
        if let Some((_, heard)) = core.heard.get() {
            ui.snack.set(Some(snack_of(&heard)));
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
    // Escape closes what is on top
    let keys = window_event_listener(leptos::ev::keydown, move |e| {
        if e.key() == "Escape" {
            if ui.drawing.with_untracked(Option::is_some) && ui.place.with_untracked(Option::is_none) {
                ui.drawing.set(None);
            } else {
                ui.close();
            }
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
    let studio_col = move || ui.wide.get() && ui.studio.get();
    view! {
        <div class="shell" class:with-studio=studio_col class:with-sheet=move || open.get() && ui.wide.get() class:working=move || ui.working.with(Option::is_some)>
            <MapView core=core ui=ui on_tap=on_tap on_stroke=on_stroke />
            <Show when=studio_col>
                <aside class="studio-col" aria-label="Studio">
                    <Studio core=core ui=ui />
                </aside>
            </Show>
            <TopBar core=core ui=ui />
            <Rail core=core ui=ui />
            {move || {
                if ui.drawing.with(Option::is_some) {
                    view! { <DrawBar ui=ui /> }.into_any()
                } else if ui.working.with(Option::is_some) {
                    view! { <WorkBar core=core ui=ui /> }.into_any()
                } else {
                    view! { <IdleBar core=core ui=ui /> }.into_any()
                }
            }}
            <Show when=move || ui.working.with(Option::is_some) && !ui.drawing.with(Option::is_some)>
                <WorkingChip core=core ui=ui />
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
                Place::House(g, k) => view! { <HouseSheet core=core ui=ui gebiet=g key=k /> }.into_any(),
                Place::Studio => view! { <Studio core=core ui=ui /> }.into_any(),
                Place::Settings => view! { <Settings core=core ui=ui /> }.into_any(),
                Place::Help => view! { <Help /> }.into_any(),
                Place::SaveDrawing => view! { <SaveDrawing core=core ui=ui /> }.into_any(),
                Place::StartLauf(g) => view! { <StartLauf core=core ui=ui gebiet=g /> }.into_any(),
            };
            let back = match place {
                Place::StartLauf(g) => Some(Callback::new(move |()| ui.show(Place::Gebiet(g.clone())))),
                Place::Help => Some(Callback::new(move |()| ui.show(Place::Settings))),
                _ => None,
            };
            match back {
                Some(back) => view! { <Sheet open=true title=heading on_close=move |()| ui.close() on_back=back side=side end=true>{body}</Sheet> }.into_any(),
                None => view! { <Sheet open=true title=heading on_close=move |()| ui.close() side=side end=true>{body}</Sheet> }.into_any(),
            }
        }}
        <Snackbar snack=ui.snack />
    }
}

/// Which Gebiet one is working in, and the way out of it.
#[component]
fn WorkingChip(core: Core, ui: Ui) -> impl IntoView {
    let name = Memo::new(move |_| {
        let g = ui.working.get();
        core.read(|i| g.as_ref().and_then(|g| i.device.world().gebiet(g).map(|x| x.name.clone()))).flatten().unwrap_or_default()
    });
    let progress = Memo::new(move |_| {
        let Some(g) = ui.working.get() else { return 0 };
        let houses = core.ground(&g).map_or(0, |gr| gr.field.houses.len() as u32);
        core.read(|i| crate::model::overview::Progress::of(&i.device.tally(&g), houses).percent()).unwrap_or(0)
    });
    view! {
        <div class="working-chip">
            <button type="button" class="working-name state" on:click=move |_| {
                if let Some(g) = ui.working.get_untracked() {
                    ui.show(Place::Gebiet(g));
                }
            }>
                <Ring value=progress meter=Meter::Done />
                <span class="title-s">{move || name.get()}</span>
            </button>
            <IconButton icon=IconName::Close label="Gebiet verlassen" on_click=move |()| actions::stop_working(core, ui) />
        </div>
    }
}
