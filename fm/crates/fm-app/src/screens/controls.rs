//! The controls over the map: the rail at the side (zoom, north, everything) and, while nothing is being worked on, the way to draw a
//! Gebiet. Working and drawing have the bench (`bench.rs`).
use crate::{
    app::state::{Camera, Locate, Ui},
    core::Core,
    ui::*,
};
use leptos::prelude::*;

#[component]
pub fn Rail(core: Core, ui: Ui) -> impl IntoView {
    let all = move |()| {
        let rings: Vec<[f64; 2]> =
            core.peek(|i| i.device.world().gebiete.values().filter(|h| !h.deleted).flat_map(|h| h.value.ring.clone()).collect()).unwrap_or_default();
        let b = fm_field::geo::Bounds::of(&rings);
        if !b.is_empty() {
            ui.camera.set(Some(Camera::Fit([b.min[0], b.min[1], b.max[0], b.max[1]])));
        }
    };
    view! {
        <div class="rail">
            <Toolbar kind=ToolbarKind::Upright label="Karte">
                // a phone zooms with two fingers
                <Show when=move || ui.form.get() != crate::app::state::Form::Phone>
                    <IconButton icon=IconName::Plus label="Näher" on_click=move |()| ui.camera.set(Some(Camera::ZoomIn)) />
                    <IconButton icon=IconName::Minus label="Weiter weg" on_click=move |()| ui.camera.set(Some(Camera::ZoomOut)) />
                    <ToolbarSep />
                </Show>
                <IconButton
                    icon=Signal::derive(move || if ui.locate.get() == Locate::Following { IconName::Located } else { IconName::Locate })
                    label=Signal::derive(move || {
                        match ui.locate.get() {
                            Locate::Off => "Mein Standort",
                            Locate::Seeking => "Standort wird gesucht …",
                            Locate::Shown => "Zum Standort",
                            Locate::Following => "Standort ausblenden",
                        }
                        .to_string()
                    })
                    pressed=Signal::derive(move || matches!(ui.locate.get(), Locate::Following | Locate::Seeking))
                    on_click=move |()| crate::app::locate::tap(ui)
                />
                <IconButton icon=IconName::Compass label="Norden oben" on_click=move |()| ui.camera.set(Some(Camera::North)) />
                <IconButton icon=IconName::Fit label="Alle Gebiete zeigen" on_click=all />
            </Toolbar>
        </div>
    }
}

/// The bottom of the screen while not working in a Gebiet: drawing a new one, for those who may.
#[component]
pub fn IdleBar(core: Core, ui: Ui) -> impl IntoView {
    let may_draw = Signal::derive(move || core.read(|i| crate::app::rights::may_draw(&i.device, crate::core::now())).unwrap_or(false));
    view! {
        <div class="workbar idle">
            <span class="grow"></span>
            // where the list of Gebiete is open, it offers it already
            <Show when=move || may_draw.get() && !(ui.studio.get() && ui.studio_tab.get() == crate::app::state::StudioTab::Gebiete)>
                <Fab
                    icon=IconName::Pen
                    label="Gebiet zeichnen"
                    tone=FabTone::Primary
                    extended=true
                    on_click=move |()| {
                        ui.close();
                        ui.drawing.set(Some(Vec::new()));
                    }
                />
            </Show>
        </div>
    }
}
