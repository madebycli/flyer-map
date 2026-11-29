//! The controls over the map: the rail at the side (zoom, where I am, north when turned). The bottom has the marker button (`marker.rs`)
//! or, while working or drawing, the bench (`bench/`).
use crate::{
    app::state::{Camera, Locate, Ui},
    ui::*,
};
use leptos::prelude::*;

/// The buttons of the map, right under the search: closer, farther, where I am; the compass only while the map is turned (Plan 064 N6).
/// Showing every Gebiet is a command of the search ("Alle Gebiete zeigen").
#[component]
pub fn Rail(core: crate::core::Core, ui: Ui) -> impl IntoView {
    view! {
        <div class="rail">
            <Toolbar kind=ToolbarKind::Upright label="Karte">
                // on a phone too: one hand holds the phone, the thumb zooms (owner, 2026-11-29)
                <IconButton icon=IconName::Plus label="Näher" on_click=move |()| ui.camera.set(Some(Camera::ZoomIn)) />
                <IconButton icon=IconName::Minus label="Weiter weg" on_click=move |()| ui.camera.set(Some(Camera::ZoomOut)) />
                <ToolbarSep />
                // every Gebiet in view (owner, 2026-11-29: the focus over all of them is wanted back on the map)
                <IconButton icon=IconName::Fit label="Alle Gebiete zeigen" on_click=move |()| crate::screens::topbar::run_cmd(core, ui, crate::model::search::Cmd::ShowAll) />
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
                <Show when=move || ui.rotated.get()>
                    <IconButton icon=IconName::Compass label="Norden oben" on_click=move |()| ui.camera.set(Some(Camera::North)) />
                </Show>
            </Toolbar>
        </div>
    }
}
