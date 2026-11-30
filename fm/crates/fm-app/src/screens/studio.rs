//! The Studio: the Aktion at a glance and its management. Gebiete (by Gruppe, how far each is), Läufe (under way and just ended), people and
//! their access. On a desktop it is a column beside the map; on a phone or tablet a page of its own.
use crate::{
    app::{
        actions,
        state::{Form, Place, StudioTab, Ui},
    },
    core::Core,
    map::layers::gruppe_color,
    model::{
        overview::{self, Progress},
        search, words,
    },
    screens::{nav::tab_name, people::People},
    ui::*,
};
use fm_domain::{Body, GebietId, GruppeId, GruppeIn, LaufStatus};
use leptos::prelude::*;

/// The list of the chosen section under its title: beside the map on a desktop, a page of its own on a phone or tablet (where the team page
/// holds people and access, with a choice between the two). The page's head is the search bar turned into it (Plan 064 N2): back to the
/// map, and the field filters the list (U11). The panel of a desktop has the same field under its title.
#[component]
pub fn Section(core: Core, ui: Ui) -> impl IntoView {
    let phone = Signal::derive(move || ui.form.get() == Form::Phone);
    let title = Signal::derive(move || tab_name(ui.studio_tab.get()));
    // what the page makes new is a plus in its head; it opens a window (design manifest §3)
    let may_invite = Memo::new(move |_| !crate::screens::access::offers(core).is_empty());
    let plus = move || {
        view! {
            <Show when=move || ui.studio_tab.get() == StudioTab::Personen && may_invite.get()>
                <IconButton icon=IconName::Plus label="Einladen" tone=Tone::Tonal on_click=move |()| crate::screens::access::open(ui) />
            </Show>
        }
    };
    let back = move || {
        ui.filter.set(String::new());
        ui.studio.set(false);
    };
    let field = move || {
        view! {
            <input
                type="search"
                placeholder=move || format!("{} durchsuchen", title.get())
                aria-label=move || format!("{} durchsuchen", title.get())
                prop:value=move || ui.filter.get()
                on:input=move |e| ui.filter.set(event_target_value(&e))
                on:keydown=move |e: leptos::ev::KeyboardEvent| {
                    if e.key() == "Escape" {
                        // the first Escape empties the field, the next one goes back to the map
                        if ui.filter.with_untracked(String::is_empty) && phone.get_untracked() {
                            back();
                        } else {
                            ui.filter.set(String::new());
                        }
                    }
                }
            />
            <Show when=move || !ui.filter.with(String::is_empty)>
                <IconButton icon=IconName::Close label="Filter leeren" on_click=move |()| ui.filter.set(String::new()) />
            </Show>
        }
    };
    view! {
        <Show
            when=move || phone.get()
            fallback=move || {
                view! {
                    <header class="section-head">
                        <h2 class="headline grow">{move || title.get()}</h2>
                        {plus()}
                        <IconButton icon=IconName::Close label="Liste schließen" on_click=move |()| back() />
                    </header>
                    <div class="section-filter">
                        <div class="searchbar small">
                            <Icon name=IconName::Search />
                            {field()}
                        </div>
                    </div>
                }
            }
        >
            <div class="page-bar searchbar">
                <IconButton icon=IconName::Back label="Zur Karte" on_click=move |()| back() />
                {field()}
            </div>
            <div class="page-head">
                <h2 class="headline page-title grow">{move || title.get()}</h2>
                {plus()}
            </div>
        </Show>
        <div class="studio-body">
            {move || match ui.studio_tab.get() {
                StudioTab::Gebiete => view! { <Gebiete core=core ui=ui /> }.into_any(),
                StudioTab::Laeufe => view! { <Laeufe core=core ui=ui /> }.into_any(),
                StudioTab::Personen => view! { <People core=core ui=ui /> }.into_any(),
            }}
        </div>
    }
}

/// Nothing in the list fits the words in its field.
#[component]
pub fn NoneFits() -> impl IntoView {
    view! { <p class="body muted search-none">"Nichts gefunden."</p> }
}

fn pick_gebiet(core: Core, ui: Ui, g: &GebietId) {
    // on a phone the list was a page: back to the map, where the sheet opens
    if ui.form.get_untracked() == Form::Phone {
        ui.studio.set(false);
    }
    actions::show_gebiet(core, ui, g);
    ui.show(Place::Gebiet(g.clone()));
}

#[derive(Clone, PartialEq)]
struct Line {
    id: GebietId,
    name: String,
    houses: u32,
    progress: Progress,
}

#[component]
fn Gebiete(core: Core, ui: Ui) -> impl IntoView {
    let groups = Memo::new(move |_| {
        let q = ui.filter.get();
        let world = core.read(|i| i.device.world().clone()).unwrap_or_default();
        let mut heads: Vec<(Option<GruppeId>, String, u8)> =
            world.gruppen.values().filter(|h| !h.deleted).map(|h| (Some(h.value.id.clone()), format!("Gruppe {}", h.value.name), h.value.color)).collect();
        heads.sort_by(|a, b| a.1.cmp(&b.1));
        heads.push((None, "Ohne Gruppe und Abholen".into(), 255));
        heads
            .into_iter()
            .map(|(gid, title, color)| {
                let mut lines: Vec<Line> = world
                    .gebiete
                    .values()
                    .filter(|h| !h.deleted && h.value.gruppe == gid && search::fits(&format!("{} {title}", h.value.name), &q))
                    .map(|h| {
                        let houses = overview::houses(&h.value);
                        let tally = core.peek(|i| i.device.tally(&h.value.id)).unwrap_or_default();
                        Line { id: h.value.id.clone(), name: h.value.name.clone(), houses, progress: Progress::of(&tally, houses) }
                    })
                    .collect();
                lines.sort_by(|a, b| a.name.cmp(&b.name));
                (gid, title, color, lines)
            })
            // a Gruppe shows also before it has a Gebiet (B8: a new one was nowhere to be seen); "Ohne Gruppe" only when it holds some
            .filter(|(gid, title, _, lines)| !lines.is_empty() || (gid.is_some() && search::fits(title, &q)))
            .map(|(gid, title, color, lines)| (title, color, lines, gid))
            .collect::<Vec<_>>()
    });
    let may = Memo::new(move |_| {
        core.read(|i| (crate::app::rights::may_draw(&i.device, crate::core::now()), crate::app::rights::may_run_aktion(&i.device, crate::core::now())))
            .unwrap_or((false, false))
    });
    let naming = RwSignal::new(false);
    let name = RwSignal::new(String::new());
    let color = RwSignal::new(0u8);
    let make = move || {
        let n = name.get_untracked().trim().to_string();
        let body = Body::Gruppe {
            gruppe: GruppeIn { id: GruppeId::new(crate::screens::forms::id_from(&n, crate::core::now())), name: n, color: color.get_untracked(), base_rev: 0 },
        };
        match core.check(&body) {
            Ok(()) => {
                core.act(body);
                naming.set(false);
                ui.note("Gruppe angelegt");
            }
            Err(r) => ui.say(format!("Geht nicht: {}", words::reason(&r))),
        }
    };
    let make = StoredValue::new(make);
    view! {
        <div class="row studio-actions">
            <Show when=move || may.get().0>
                <Button label="Gebiet zeichnen" tone=Tone::Filled icon=IconName::Pen on_click=move |()| crate::screens::topbar::run_cmd(core, ui, crate::model::search::Cmd::NewGebiet) />
            </Show>
            <Show when=move || may.get().1>
                <Button label="Neue Gruppe" tone=Tone::Tonal icon=IconName::Plus on_click=move |()| { name.set(String::new()); naming.set(true); } />
            </Show>
        </div>
        <Show when=move || groups.with(Vec::is_empty)>
            <Show when=move || ui.filter.with(String::is_empty) fallback=NoneFits>
                <Empty icon=IconName::MapPin title="Noch kein Gebiet" text="Gebiete werden auf der Karte gezeichnet. Danach kommen Häuser und Straßen von selbst dazu." />
            </Show>
        </Show>
        // keyed by all it shows: a Gebiet whose houses arrive later (its ground is put together on the background thread) is drawn again
        <For each=move || groups.get() key=|g| (g.0.clone(), g.1, g.2.iter().map(|l| (l.id.clone(), l.name.clone(), l.houses, l.progress.percent())).collect::<Vec<_>>()) let:group>
            <div class="studio-group">
                {match group.3.clone() {
                    // a Gruppe opens its window (P2): name, colour, its Gebiete, delete
                    Some(gid) => view! {
                        <button type="button" class="list-heading row heading-btn state" on:click=move |_| ui.show(Place::Gruppe(gid.clone()))>
                            <span class="swatch" style=format!("background:{}", gruppe_color(group.1))></span>
                            <span class="grow">{group.0.clone()}</span>
                            <Icon name=IconName::Chevron />
                        </button>
                    }
                    .into_any(),
                    None => view! {
                        <h3 class="list-heading row">
                            <span class="swatch" style="background:var(--outline)"></span>
                            {group.0.clone()}
                        </h3>
                    }
                    .into_any(),
                }}
                <Show when={
                    let empty = group.2.is_empty();
                    move || empty
                }>
                    <p class="body muted studio-empty">"Noch kein Gebiet"</p>
                </Show>
                <ul class="list">
                    {group
                        .2
                        .into_iter()
                        .map(|line| {
                            let id = line.id.clone();
                            let on = Signal::derive({
                                let id = id.clone();
                                move || ui.working.get().as_ref() == Some(&id)
                            });
                            view! {
                                <Row headline=line.name.clone() support=format!("{} · {} % fertig", words::houses(line.houses), line.progress.percent()) selected=on on_click=move |()| pick_gebiet(core, ui, &id)>
                                    <Ring value=line.progress.percent() meter=Meter::Done />
                                </Row>
                            }
                        })
                        .collect_view()}
                </ul>
            </div>
        </For>
        <Dialog
            open=naming
            title="Neue Gruppe"
            on_close=move |()| naming.set(false)
            body=move || view! {
                <TextField label="Name" value=name on_input=move |v| name.set(v) max=80u32 on_enter=move |()| make.with_value(|f| f()) />
                <crate::screens::gruppe::ColorChoice color=color />
            }
        >
            <Button label="Abbrechen" tone=Tone::Text on_click=move |()| naming.set(false) />
            <Button label="Anlegen" tone=Tone::Filled disabled=Signal::derive(move || name.with(|n| n.trim().is_empty())) on_click=move |()| make.with_value(|f| f()) />
        </Dialog>
    }
}

#[component]
fn Laeufe(core: Core, ui: Ui) -> impl IntoView {
    let runs = Memo::new(move |_| {
        let q = ui.filter.get();
        core.read(|i| {
            let world = i.device.world();
            let offset = -(js_sys::Date::new_0().get_timezone_offset() as i64);
            let mut v: Vec<_> = world
                .laeufe
                .values()
                .filter_map(|l| {
                    let g = world.gebiet(&l.gebiet)?;
                    let active = l.status == LaufStatus::Active;
                    let when = match l.ended_at {
                        Some(end) => format!("{} bis {}", overview::clock(l.started_at, offset), overview::clock(end, offset)),
                        None => format!("seit {}", overview::clock(l.started_at, offset)),
                    };
                    search::fits(&g.name, &q)
                        .then(|| (l.started_at, active, l.id.clone(), g.name.clone(), format!("{when} · {} · {} Personen", words::houses(l.houses), l.persons)))
                })
                .collect();
            v.sort_by(|a, b| b.1.cmp(&a.1).then(b.0.cmp(&a.0)));
            v
        })
        .unwrap_or_default()
    });
    view! {
        <Show when=move || runs.with(Vec::is_empty)>
            <Show when=move || ui.filter.with(String::is_empty) fallback=NoneFits>
                <Empty icon=IconName::Flag title="Kein Lauf" text="Einen Lauf startest du mit dem Knopf unten rechts." />
            </Show>
        </Show>
        <ul class="list">
            <For each=move || runs.get() key=|r| r.clone() let:run>
                {
                    // a Lauf opens its page (U12); the map is a button on it
                    let id = run.2.clone();
                    let lead = if run.1 { Lead::Primary(IconName::Flag) } else { Lead::Icon(IconName::Check) };
                    view! { <Row headline=run.3.clone() support=run.4.clone() lead=lead on_click=move |()| ui.show(Place::Lauf(id.clone())) /> }
                }
            </For>
        </ul>
    }
}
