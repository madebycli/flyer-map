//! The top of the screen: the search bar, which is also where commands are given, and the live strip of the Läufe under way.
use crate::{
    app::{
        actions,
        state::{Camera, Place, StudioTab, Ui},
    },
    core::Core,
    model::{
        overview,
        search::{self, Cmd, Entry, Kind, Target},
    },
    ui::*,
};
use fm_protocol::PeopleAsk;
use leptos::prelude::*;

fn entries(core: Core) -> Vec<Entry> {
    let now = crate::core::now();
    let mut out = Vec::new();
    let world_and_more = core.read(|i| {
        let world = i.device.world().clone();
        let draw = crate::app::rights::may_draw(&i.device, now);
        let manage = crate::app::rights::may_manage_people(&i.device, now);
        (world, draw, manage)
    });
    let Some((world, draw, manage)) = world_and_more else { return out };
    let cmd = |title: &str, also: &str, c: Cmd| Entry::new(Kind::Command, title, "", Target::Cmd(c)).also(also);
    if draw {
        out.push(cmd("Neues Gebiet zeichnen", "anlegen erstellen umriss", Cmd::NewGebiet));
    }
    out.push(cmd("Liste der Gebiete", "übersicht gebiete studio verwalten", Cmd::Studio));
    if manage {
        out.push(cmd("Leute einladen", "einladung code zugang personen", Cmd::People));
    }
    out.push(cmd("Einstellungen", "vibration design", Cmd::Settings));
    out.push(cmd("Hilfe", "anleitung erklärung wie", Cmd::Help));
    out.push(cmd("Dunkles Design", "dunkel nacht dark", Cmd::Dark));
    out.push(cmd("Helles Design", "hell tag light", Cmd::Light));
    out.push(cmd("Alle Gebiete zeigen", "übersicht karte alles", Cmd::ShowAll));
    out.push(cmd("Aktion verlassen", "abmelden rolle wechseln probe beenden", Cmd::Leave));
    for h in world.gebiete.values().filter(|h| !h.deleted) {
        let g = &h.value;
        let houses = core.ground(&g.id).map_or(0, |gr| gr.field.houses.len() as u32);
        out.push(Entry::new(Kind::Gebiet, g.name.clone(), overview::gebiet_line(&world, g, houses), Target::Gebiet(g.id.clone())));
        if let Some(ground) = core.ground(&g.id) {
            for house in &ground.field.houses {
                out.push(Entry::new(Kind::Street, ground.field.address(house), g.name.clone(), Target::House(g.id.clone(), house.key.clone())));
            }
        }
    }
    for l in overview::running(&world) {
        if let Some(g) = world.gebiet(&l.gebiet) {
            out.push(Entry::new(
                Kind::Lauf,
                format!("Lauf in {}", g.name),
                format!("{} · {} Personen", crate::model::words::houses(l.houses), l.persons),
                Target::Lauf(l.gebiet.clone()),
            ));
        }
    }
    if let Ok(list) = core.people(PeopleAsk::List) {
        for p in list.people {
            out.push(Entry::new(Kind::Person, p.name, "Person", Target::Person(p.principal)));
        }
    }
    out
}

fn kind_icon(kind: Kind) -> IconName {
    match kind {
        Kind::Command => IconName::Chevron,
        Kind::Gebiet => IconName::MapPin,
        Kind::Lauf => IconName::Flag,
        Kind::Street => IconName::House,
        Kind::Person => IconName::Users,
    }
}

pub fn run_cmd(core: Core, ui: Ui, cmd: Cmd) {
    match cmd {
        Cmd::NewGebiet => {
            actions::stop_working(core, ui);
            ui.close();
            ui.drawing.set(Some(Vec::new()));
        }
        Cmd::Studio => open_studio(ui, StudioTab::Gebiete),
        Cmd::People => open_studio(ui, StudioTab::Zugaenge),
        Cmd::Settings => ui.show(Place::Settings),
        Cmd::Help => ui.show(Place::Help),
        Cmd::Dark => ui.theme.set(Theme::Dark),
        Cmd::Light => ui.theme.set(Theme::Light),
        Cmd::ShowAll => {
            let rings: Vec<[f64; 2]> =
                core.peek(|i| i.device.world().gebiete.values().filter(|h| !h.deleted).flat_map(|h| h.value.ring.clone()).collect()).unwrap_or_default();
            let b = fm_field::geo::Bounds::of(&rings);
            if !b.is_empty() {
                ui.camera.set(Some(Camera::Fit([b.min[0], b.min[1], b.max[0], b.max[1]])));
            }
        }
        Cmd::Leave => {
            ui.close();
            ui.working.set(None);
            core.stop();
        }
    }
}

pub fn open_studio(ui: Ui, tab: StudioTab) {
    ui.studio_tab.set(tab);
    ui.studio.set(true);
}

fn pick(core: Core, ui: Ui, target: Target) {
    ui.searching.set(false);
    ui.search.set(String::new());
    match target {
        Target::Gebiet(g) | Target::Lauf(g) => {
            actions::show_gebiet(core, ui, &g);
            ui.show(Place::Gebiet(g));
        }
        Target::House(g, key) => {
            if ui.working.get_untracked().as_ref() != Some(&g) {
                actions::work_in(core, ui, &g);
            }
            if let Some(at) = core.ground(&g).and_then(|gr| gr.field.houses.iter().find(|h| h.key == key).map(|h| h.at)) {
                let d = 0.0006;
                ui.camera.set(Some(Camera::Fit([at[0] - d, at[1] - d, at[0] + d, at[1] + d])));
            }
            ui.selected.set(Some(key.clone()));
            ui.show(Place::House(g, key));
        }
        Target::Person(_) => open_studio(ui, StudioTab::Personen),
        Target::Cmd(cmd) => run_cmd(core, ui, cmd),
    }
}

#[component]
pub fn TopBar(core: Core, ui: Ui) -> impl IntoView {
    let all = Memo::new(move |_| if ui.searching.get() { entries(core) } else { Vec::new() });
    let found = Memo::new(move |_| {
        let q = ui.search.get();
        all.with(|all| {
            if q.trim().is_empty() {
                all.iter().filter(|e| e.kind == Kind::Command).take(6).cloned().collect::<Vec<_>>()
            } else {
                search::find(all, &q, 8).into_iter().cloned().collect()
            }
        })
    });
    let me = Memo::new(move |_| core.read(|i| i.device.me().principal.clone()).unwrap_or_default());
    let my_name = Memo::new(move |_| {
        let me = me.get();
        core.people(PeopleAsk::List).ok().and_then(|p| p.people.into_iter().find(|x| x.principal == me).map(|x| x.name)).unwrap_or_default()
    });
    view! {
        <div class="top">
            <div class="searchbar" class:open=move || ui.searching.get()>
                <Icon name=IconName::Search />
                <input
                    type="search"
                    placeholder="Suchen oder Befehl"
                    aria-label="Suchen oder Befehl"
                    prop:value=move || ui.search.get()
                    on:focus=move |_| ui.searching.set(true)
                    on:click=move |_| ui.searching.set(true)
                    on:input=move |e| {
                        ui.searching.set(true);
                        ui.search.set(event_target_value(&e))
                    }
                    on:keydown=move |e: leptos::ev::KeyboardEvent| match e.key().as_str() {
                        "Enter" => {
                            if let Some(first) = found.with_untracked(|f| f.first().cloned()) {
                                pick(core, ui, first.target)
                            }
                        }
                        "Escape" => {
                            ui.searching.set(false);
                            ui.search.set(String::new());
                        }
                        _ => {}
                    }
                />
                <Show
                    when=move || ui.searching.get()
                    fallback=move || {
                        view! {
                            <button type="button" class="avatar-btn state" aria-label="Konto und Einstellungen" title="Konto und Einstellungen" on:click=move |_| ui.show(Place::Settings)>
                                <Avatar name=my_name />
                            </button>
                        }
                    }
                >
                    <IconButton
                        icon=IconName::Close
                        label="Suche schließen"
                        on_click=move |()| {
                            ui.searching.set(false);
                            ui.search.set(String::new());
                        }
                    />
                </Show>
            </div>
            <Show when=move || ui.searching.get()>
                <div class="search-results">
                    <Show when=move || found.with(Vec::is_empty) && !ui.search.with(String::is_empty)>
                        <p class="body muted search-none">"Nichts gefunden. Versuch es mit einem Straßennamen oder einem Gebiet."</p>
                    </Show>
                    <ul class="list">
                        <For each=move || found.get() key=|e| format!("{:?}{}", e.target, e.title) let:entry>
                            {
                                let target = entry.target.clone();
                                view! {
                                    <Row headline=entry.title.clone() support=entry.sub.clone() lead=Lead::Icon(kind_icon(entry.kind)) on_click=move |()| pick(core, ui, target.clone()) />
                                }
                            }
                        </For>
                    </ul>
                </div>
            </Show>
            <LiveStrip core=core ui=ui />
        </div>
    }
}

/// Who is out now: one chip per Lauf under way. A tap shows its Gebiet.
#[component]
fn LiveStrip(core: Core, ui: Ui) -> impl IntoView {
    let runs = Memo::new(move |_| {
        core.read(|i| {
            let world = i.device.world();
            overview::running(world)
                .into_iter()
                .filter_map(|l| {
                    let g = world.gebiet(&l.gebiet)?;
                    let here = i.device.online().iter().filter(|o| o.lauf.as_ref() == Some(&l.id)).count();
                    Some((l.gebiet.clone(), g.name.clone(), here.max(usize::from(l.persons)), l.houses))
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
    });
    // working or drawing on a phone the map has the room: who else is out is in the Gebiet's sheet
    let working_phone = move || (ui.working.with(Option::is_some) || ui.drawing.with(Option::is_some)) && ui.form.get() == crate::app::state::Form::Phone;
    let may_see = move || !runs.with(Vec::is_empty) && !ui.searching.get() && !working_phone();
    view! {
        <Show when=may_see>
            <div class="live" role="list" aria-label="Läufe gerade">
                <For each=move || runs.get() key=|r| r.0.clone() let:run>
                    {
                        let g = run.0.clone();
                        view! {
                            <button
                                type="button"
                                role="listitem"
                                class="live-chip state"
                                on:click=move |_| {
                                    actions::show_gebiet(core, ui, &g);
                                    ui.show(Place::Gebiet(g.clone()));
                                }
                            >
                                <span class="live-dot" aria-hidden="true"></span>
                                <span class="live-name">{run.1.clone()}</span>
                                <span class="live-meta">{format!("{} unterwegs", run.2)}</span>
                            </button>
                        }
                    }
                </For>
            </div>
        </Show>
    }
}
