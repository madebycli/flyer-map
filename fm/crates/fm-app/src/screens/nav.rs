//! Where one goes in the app. A desktop has a navigation rail at the side (the lists open beside the map); a phone and a tablet go from the
//! search bar (the start panel, `startfeld.rs`; the places are pages of their own).
use crate::{
    app::state::{Place, StudioTab, Ui},
    ui::*,
};
use leptos::prelude::*;

pub fn tab_name(tab: StudioTab) -> &'static str {
    match tab {
        StudioTab::Gebiete => "Gebiete",
        StudioTab::Laeufe => "Läufe",
        StudioTab::Personen => "Team",
    }
}

pub fn tab_icon(tab: StudioTab) -> IconName {
    match tab {
        StudioTab::Gebiete => IconName::MapPin,
        StudioTab::Laeufe => IconName::Flag,
        StudioTab::Personen => IconName::Users,
    }
}

#[component]
fn NavItem(#[prop(into)] icon: IconName, label: &'static str, #[prop(into)] on: Signal<bool>, #[prop(into)] on_click: Callback<()>) -> impl IntoView {
    view! {
        <button type="button" class="nav-item" aria-current=move || on.get().then_some("page") on:click=move |_| on_click.run(())>
            <span class="nav-pill state"><Icon name=icon /></span>
            <span class="nav-label">{label}</span>
        </button>
    }
}

/// The rail of a tablet or desktop. Choosing the section that is open closes its panel (the map gets the room).
#[component]
pub fn NavRail(ui: Ui) -> impl IntoView {
    let item = move |tab: StudioTab| {
        let on = Signal::derive(move || ui.studio.get() && ui.studio_tab.get() == tab);
        view! {
            <NavItem
                icon=tab_icon(tab)
                label=tab_name(tab)
                on=on
                on_click=move |()| {
                    if on.get_untracked() {
                        ui.studio.set(false);
                    } else {
                        crate::screens::topbar::open_studio(ui, tab);
                    }
                }
            />
        }
    };
    view! {
        <nav class="rail-nav" aria-label="Bereiche">
            <span class="rail-mark" aria-hidden="true"><Icon name=IconName::MapPin /></span>
            {item(StudioTab::Gebiete)}
            {item(StudioTab::Laeufe)}
            {item(StudioTab::Personen)}
            <span class="grow"></span>
            <NavItem icon=IconName::Chart label="Diagnose" on=Signal::derive(move || ui.place.get() == Some(Place::Diagnose)) on_click=move |()| ui.show(Place::Diagnose) />
            <NavItem icon=IconName::Help label="Hilfe" on=Signal::derive(move || ui.place.get() == Some(Place::Help)) on_click=move |()| ui.show(Place::Help) />
            <NavItem icon=IconName::Settings label="Einstellungen" on=Signal::derive(move || ui.place.get() == Some(Place::Settings)) on_click=move |()| ui.show(Place::Settings) />
        </nav>
    }
}
