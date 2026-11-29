//! Where one goes in the app. A desktop has a navigation rail at the side (the lists open beside the map); a phone and a tablet have the
//! global menu (the places are pages of their own).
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

/// The global menu of a phone or tablet: one round button at the bottom that morphs into a card of the places (owner, 2026-11-29: the
/// menu button of v5 instead of a tab bar; the map keeps the screen). A tile opens its place as a page of its own; a tap on the map, the
/// button again or Escape closes the card.
#[component]
pub fn GlobalMenu(ui: Ui) -> impl IntoView {
    let go = move |tab: StudioTab| {
        ui.menu.set(false);
        ui.close();
        ui.studio_tab.set(tab);
        ui.studio.set(true);
    };
    let place = move |p: Place| {
        ui.menu.set(false);
        ui.studio.set(false);
        ui.show(p);
    };
    let tile = move |icon: IconName, label: &'static str, run: Callback<()>| {
        view! {
            <button type="button" class="gmenu-tile state" role="menuitem" on:click=move |_| run.run(())>
                <span class="gmenu-icon"><Icon name=icon /></span>
                <span class="gmenu-label">{label}</span>
            </button>
        }
    };
    view! {
        <div class="gmenu" class:open=move || ui.menu.get()>
            <div class="gmenu-card" role="menu" aria-label="Menü" inert=move || (!ui.menu.get()).then_some("")>
                {tile(tab_icon(StudioTab::Gebiete), "Gebiete", Callback::new(move |()| go(StudioTab::Gebiete)))}
                {tile(tab_icon(StudioTab::Laeufe), "Läufe", Callback::new(move |()| go(StudioTab::Laeufe)))}
                {tile(tab_icon(StudioTab::Personen), "Team", Callback::new(move |()| go(StudioTab::Personen)))}
                {tile(IconName::Link, "Einladen", Callback::new(move |()| go(StudioTab::Zugaenge)))}
                {tile(IconName::Settings, "Einstellungen", Callback::new(move |()| place(Place::Settings)))}
                {tile(IconName::Help, "Hilfe", Callback::new(move |()| place(Place::Help)))}
            </div>
            <button
                type="button"
                class="gmenu-btn state"
                aria-label="Menü"
                aria-haspopup="menu"
                aria-expanded=move || ui.menu.get().to_string()
                on:click=move |_| ui.menu.update(|m| *m = !*m)
            >
                <Icon name=Signal::derive(move || if ui.menu.get() { IconName::Close } else { IconName::Grid }) />
            </button>
        </div>
    }
}
