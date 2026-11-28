//! Where one goes in the app. A tablet and a desktop have a navigation rail at the side (the lists open beside the map); a phone has a
//! navigation bar at the bottom (the lists are pages of their own, the map is one of the places).
use crate::{
    app::state::{Place, StudioTab, Ui},
    ui::*,
};
use leptos::prelude::*;

pub fn tab_name(tab: StudioTab) -> &'static str {
    match tab {
        StudioTab::Gebiete => "Gebiete",
        StudioTab::Laeufe => "Läufe",
        StudioTab::Personen => "Personen",
        StudioTab::Zugaenge => "Zugänge",
    }
}

pub fn tab_icon(tab: StudioTab) -> IconName {
    match tab {
        StudioTab::Gebiete => IconName::MapPin,
        StudioTab::Laeufe => IconName::Flag,
        StudioTab::Personen => IconName::Users,
        StudioTab::Zugaenge => IconName::Shield,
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
                        ui.studio_tab.set(tab);
                        ui.studio.set(true);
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
            {item(StudioTab::Zugaenge)}
            <span class="grow"></span>
            <NavItem icon=IconName::Help label="Hilfe" on=Signal::derive(move || ui.place.get() == Some(Place::Help)) on_click=move |()| ui.show(Place::Help) />
            <NavItem icon=IconName::Settings label="Einstellungen" on=Signal::derive(move || ui.place.get() == Some(Place::Settings)) on_click=move |()| ui.show(Place::Settings) />
        </nav>
    }
}

/// The bar of a phone: the map and the three lists.
#[component]
pub fn NavBar(ui: Ui) -> impl IntoView {
    let go = move |tab: Option<StudioTab>| {
        ui.close();
        match tab {
            None => ui.studio.set(false),
            Some(t) => {
                ui.studio_tab.set(t);
                ui.studio.set(true);
            }
        }
    };
    let on = move |tab: Option<StudioTab>| {
        Signal::derive(move || match tab {
            None => !ui.studio.get(),
            // the team page holds people and access
            Some(StudioTab::Personen) => ui.studio.get() && matches!(ui.studio_tab.get(), StudioTab::Personen | StudioTab::Zugaenge),
            Some(t) => ui.studio.get() && ui.studio_tab.get() == t,
        })
    };
    view! {
        <nav class="bar-nav" aria-label="Bereiche">
            <NavItem icon=IconName::Compass label="Karte" on=on(None) on_click=move |()| go(None) />
            <NavItem icon=IconName::MapPin label="Gebiete" on=on(Some(StudioTab::Gebiete)) on_click=move |()| go(Some(StudioTab::Gebiete)) />
            <NavItem icon=IconName::Flag label="Läufe" on=on(Some(StudioTab::Laeufe)) on_click=move |()| go(Some(StudioTab::Laeufe)) />
            <NavItem icon=IconName::Users label="Team" on=on(Some(StudioTab::Personen)) on_click=move |()| go(Some(StudioTab::Personen)) />
        </nav>
    }
}
