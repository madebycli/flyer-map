//! The Studio: the Aktion at a glance and its management. Gebiete (by Gruppe, how far each is), Läufe (under way and just ended), people and
//! their access. On a wide screen it is a column beside the map; on a phone a sheet.
use crate::{
    app::{
        actions,
        state::{Form, Place, StudioTab, Ui},
    },
    core::Core,
    map::layers::{gruppe_color, GRUPPE_COLORS},
    model::{
        overview::{self, Progress},
        words,
    },
    screens::{
        nav::tab_name,
        people::{Access, People},
    },
    ui::*,
};
use fm_domain::{Body, GebietId, GruppeId, GruppeIn, LaufStatus};
use leptos::prelude::*;

/// The list of the chosen section under its title: beside the map on a tablet or desktop, a page of its own on a phone (where the team page
/// holds people and access, with a choice between the two).
#[component]
pub fn Section(core: Core, ui: Ui) -> impl IntoView {
    let phone = Signal::derive(move || ui.form.get() == Form::Phone);
    let team = Signal::derive(move || matches!(ui.studio_tab.get(), StudioTab::Personen | StudioTab::Zugaenge));
    view! {
        <header class="section-head">
            <h2 class="headline grow">{move || if phone.get() && team.get() { "Team" } else { tab_name(ui.studio_tab.get()) }}</h2>
            // a page on a phone goes back to the map; the list beside the map on a desktop closes
            <IconButton
                icon=IconName::Close
                label=Signal::derive(move || if phone.get() { "Zur Karte".to_string() } else { "Liste schließen".to_string() })
                on_click=move |()| ui.studio.set(false)
            />
        </header>
        <Show when=move || phone.get() && team.get()>
            <div class="section-choice">
                <Choice
                    label="Team"
                    tonal=true
                    options=vec![(StudioTab::Personen, "Personen", Some(IconName::Users)), (StudioTab::Zugaenge, "Einladen", Some(IconName::Link))]
                    value=ui.studio_tab
                    on_change=move |t| ui.studio_tab.set(t)
                />
            </div>
        </Show>
        <div class="studio-body">
            {move || match ui.studio_tab.get() {
                StudioTab::Gebiete => view! { <Gebiete core=core ui=ui /> }.into_any(),
                StudioTab::Laeufe => view! { <Laeufe core=core ui=ui /> }.into_any(),
                StudioTab::Personen => view! { <People core=core ui=ui /> }.into_any(),
                StudioTab::Zugaenge => view! { <Access core=core ui=ui /> }.into_any(),
            }}
        </div>
    }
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
                    .filter(|h| !h.deleted && h.value.gruppe == gid)
                    .map(|h| {
                        let houses = core.ground(&h.value.id).map_or(0, |g| g.field.houses.len() as u32);
                        let tally = core.peek(|i| i.device.tally(&h.value.id)).unwrap_or_default();
                        Line { id: h.value.id.clone(), name: h.value.name.clone(), houses, progress: Progress::of(&tally, houses) }
                    })
                    .collect();
                lines.sort_by(|a, b| a.name.cmp(&b.name));
                (title, color, lines)
            })
            .filter(|(_, _, lines)| !lines.is_empty())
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
                ui.say("Gruppe angelegt");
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
            <Empty icon=IconName::MapPin title="Noch kein Gebiet" text="Gebiete werden auf der Karte gezeichnet. Danach kommen Häuser und Straßen von selbst dazu." />
        </Show>
        <For each=move || groups.get() key=|g| (g.0.clone(), g.2.len()) let:group>
            <div class="studio-group">
                <h3 class="list-heading row">
                    <span class="swatch" style=format!("background:{}", if group.1 == 255 { "var(--outline)" } else { gruppe_color(group.1) })></span>
                    {group.0.clone()}
                </h3>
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
                <div class="swatches" role="radiogroup" aria-label="Farbe">
                    {(0..GRUPPE_COLORS.len() as u8)
                        .map(|c| view! {
                            <button type="button" role="radio" class="swatch-pick" aria-label=format!("Farbe {}", c + 1) aria-checked=move || (color.get() == c).to_string() style=format!("--c:{}", gruppe_color(c)) on:click=move |_| color.set(c)></button>
                        })
                        .collect_view()}
                </div>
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
                    Some((l.started_at, active, l.gebiet.clone(), g.name.clone(), format!("{when} · {} · {} Personen", words::houses(l.houses), l.persons)))
                })
                .collect();
            v.sort_by(|a, b| b.1.cmp(&a.1).then(b.0.cmp(&a.0)));
            v
        })
        .unwrap_or_default()
    });
    view! {
        <Show when=move || runs.with(Vec::is_empty)>
            <Empty icon=IconName::Flag title="Kein Lauf" text="Einen Lauf startest du im Blatt eines Gebiets. Dann sehen alle, wer unterwegs ist." />
        </Show>
        <ul class="list">
            <For each=move || runs.get() key=|r| (r.0, r.2.clone(), r.1) let:run>
                {
                    let g = run.2.clone();
                    let lead = if run.1 { Lead::Primary(IconName::Flag) } else { Lead::Icon(IconName::Check) };
                    view! { <Row headline=run.3.clone() support=run.4.clone() lead=lead on_click=move |()| pick_gebiet(core, ui, &g) /> }
                }
            </For>
        </ul>
    }
}
