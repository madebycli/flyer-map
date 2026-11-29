//! The start panel (Plan 064 N1): what the empty search bar of a phone or tablet unfolds into. The places of the app in one row, the Läufe
//! under way, and the Gebiete the person marks in. Typing turns it into the search; a tap on the map or Escape folds it back. There is no
//! menu button: the bar on top is the way everywhere (owner, 2026-11-29: no bar at the bottom, no floating dock).
use crate::{
    app::{
        actions,
        state::{Place, StudioTab, Ui},
    },
    core::Core,
    model::{overview::Progress, search, words},
    screens::{
        live::Run,
        nav::{tab_icon, tab_name},
        topbar::open_studio,
    },
    ui::*,
};
use fm_domain::{Action, GebietId};
use leptos::prelude::*;

/// How many Gebiete the panel lists; the rest is one tap away on the page of the Gebiete.
const GEBIETE: usize = 4;

fn leave(ui: Ui) {
    ui.searching.set(false);
    ui.search.set(String::new());
}

fn to_gebiet(core: Core, ui: Ui, g: &GebietId) {
    leave(ui);
    actions::show_gebiet(core, ui, g);
    ui.show(Place::Gebiet(g.clone()));
}

#[component]
pub fn Startfeld(core: Core, ui: Ui, runs: Memo<Vec<Run>>) -> impl IntoView {
    let manage = Memo::new(move |_| core.read(|i| crate::app::rights::may_manage_people(&i.device, crate::core::now())).unwrap_or(false));
    let mine = Memo::new(move |_| {
        let mut v: Vec<(GebietId, String, fm_domain::Tally)> = core
            .read(|i| {
                let now = crate::core::now();
                let world = i.device.world();
                world
                    .gebiete
                    .values()
                    .filter(|h| !h.deleted && i.device.may(Action::Mark, &h.value.id, now))
                    .map(|h| (h.value.id.clone(), h.value.name.clone(), i.device.tally(&h.value.id)))
                    .collect()
            })
            .unwrap_or_default();
        v.sort_by(|a, b| search::natural(&a.1, &b.1));
        v.truncate(GEBIETE);
        // the houses come from the Gebiet's ground, which is not read while the core is (it borrows it to open a Gebiet)
        v.into_iter()
            .map(|(id, name, tally)| {
                let houses = core.ground(&id).map_or(0, |gr| gr.field.houses.len() as u32);
                let p = Progress::of(&tally, houses).percent();
                (id, name, format!("{} · {p} % fertig", words::houses(houses)), p)
            })
            .collect::<Vec<_>>()
    });
    let place = move |tab: StudioTab, icon: IconName, label: &'static str| {
        view! {
            <button
                type="button"
                class="start-place state"
                on:click=move |_| {
                    leave(ui);
                    ui.close();
                    open_studio(ui, tab);
                }
            >
                <span class="start-icon"><Icon name=icon /></span>
                <span class="start-label">{label}</span>
            </button>
        }
    };
    view! {
        <div class="search-results startfeld" role="region" aria-label="Start">
            <nav class="start-places" aria-label="Orte">
                {place(StudioTab::Gebiete, tab_icon(StudioTab::Gebiete), tab_name(StudioTab::Gebiete))}
                {place(StudioTab::Laeufe, tab_icon(StudioTab::Laeufe), tab_name(StudioTab::Laeufe))}
                {place(StudioTab::Personen, tab_icon(StudioTab::Personen), "Team")}
                <Show when=move || manage.get()>{place(StudioTab::Zugaenge, IconName::Link, "Einladen")}</Show>
            </nav>
            <Show when=move || !runs.with(Vec::is_empty)>
                <h3 class="list-heading">"Gerade unterwegs"</h3>
                <ul class="list" aria-label="Gerade unterwegs">
                    <For each=move || runs.get() key=|r| r.gebiet.clone() let:run>
                        {
                            let g = run.gebiet.clone();
                            view! {
                                <Row
                                    headline=run.name.clone()
                                    support=format!("{} unterwegs · {}", run.out, words::houses(run.houses))
                                    lead=Lead::Primary(IconName::Flag)
                                    on_click=move |()| to_gebiet(core, ui, &g)
                                />
                            }
                        }
                    </For>
                </ul>
            </Show>
            <Show when=move || !mine.with(Vec::is_empty)>
                <h3 class="list-heading">"Gebiete"</h3>
                <ul class="list" aria-label="Gebiete">
                    <For each=move || mine.get() key=|m| m.clone() let:line>
                        {
                            let g = line.0.clone();
                            view! {
                                <Row headline=line.1.clone() support=line.2.clone() on_click=move |()| to_gebiet(core, ui, &g)>
                                    <Ring value=line.3 meter=Meter::Done />
                                </Row>
                            }
                        }
                    </For>
                </ul>
            </Show>
        </div>
    }
}
