//! The sheet of a Gebiet: how far it is, who is out there, and what can be done with it (work in it, start or end a Lauf, take it over,
//! rename or delete it). Every offer is a hint from the rights; what happens is the device's and the server's to decide.
use crate::{
    app::{
        actions,
        state::{Place, Ui},
    },
    core::Core,
    model::{
        overview::{self, Progress},
        words,
    },
    ui::*,
};
use fm_domain::{Action, Art, Body, GebietId, GebietIn, Join, LaufId};
use leptos::prelude::*;

#[derive(Clone, PartialEq)]
struct Seen {
    name: String,
    line: String,
    art: Art,
    rev: u64,
    progress: Progress,
    run: Option<(LaufId, u64, u16, u32, Join)>,
    out_there: usize,
    collected_by_me: Option<bool>,
    may_read: bool,
    may_mark: bool,
    may_run: bool,
    may_draw: bool,
    may_collect: bool,
    working: bool,
    /// Its map is pinned (else its houses are not known yet).
    mapped: bool,
}

fn seen(core: Core, ui: Ui, g: &GebietId) -> Option<Seen> {
    let houses = core.ground(g).map_or(0, |gr| gr.field.houses.len() as u32);
    let working = ui.working.get().as_ref() == Some(g);
    core.read(|i| {
        let world = i.device.world();
        let gebiet = world.gebiet(g)?;
        let now = crate::core::now();
        let run = overview::running_in(world, g).map(|l| (l.id.clone(), l.started_at, l.persons, l.houses, l.join));
        let out_there = run.as_ref().map_or(0, |(id, ..)| i.device.online().iter().filter(|o| o.lauf.as_ref() == Some(id)).count());
        Some(Seen {
            name: gebiet.name.clone(),
            line: overview::gebiet_line(world, gebiet, houses),
            art: gebiet.art,
            rev: gebiet.rev,
            progress: Progress::of(&i.device.tally(g), houses),
            run,
            out_there,
            collected_by_me: gebiet.collected.as_ref().map(|c| c.by == i.device.me().principal),
            may_read: i.device.may(Action::Read, g, now),
            may_mark: i.device.may(Action::Mark, g, now),
            may_run: i.device.may(Action::StartRun, g, now),
            may_draw: i.device.may(Action::DrawArea, g, now),
            may_collect: i.device.may(Action::Collect, g, now) && world.gebiete.values().all(|h| h.deleted || h.value.parent.as_ref() != Some(g)),
            working,
            mapped: gebiet.map.is_some(),
        })
    })
    .flatten()
}

pub(crate) fn act(core: Core, ui: Ui, body: Body, done: &'static str) {
    match core.check(&body) {
        Ok(()) => {
            core.act(body);
            // quietly, and not at all where the sheet shows it already
            if !done.is_empty() {
                ui.note(done);
            }
        }
        Err(reason) => ui.say(format!("Geht nicht: {}", words::reason(&reason))),
    }
}

#[component]
pub fn GebietSheet(core: Core, ui: Ui, gebiet: GebietId) -> impl IntoView {
    let g = gebiet.clone();
    let info = Memo::new(move |_| seen(core, ui, &g));
    let renaming = RwSignal::new(false);
    let deleting = RwSignal::new(false);
    let new_name = RwSignal::new(String::new());
    let g = gebiet.clone();
    let rename = move || {
        let Some(gb) = core.peek(|i| i.device.world().gebiet(&g).cloned()).flatten() else { return };
        let body = Body::Gebiet {
            gebiet: GebietIn {
                id: gb.id,
                art: gb.art,
                gruppe: gb.gruppe,
                parent: gb.parent,
                name: new_name.get_untracked().trim().to_string(),
                ring: gb.ring,
                base_rev: gb.rev,
            },
        };
        act(core, ui, body, "Umbenannt");
        renaming.set(false);
    };
    let g = gebiet.clone();
    let delete = move || {
        let rev = info.with_untracked(|i| i.as_ref().map_or(0, |i| i.rev));
        act(core, ui, Body::GebietRemove { id: g.clone(), base_rev: rev }, "Gelöscht");
        deleting.set(false);
        if ui.working.get_untracked().as_ref() == Some(&g) {
            actions::stop_working(core, ui);
        }
        ui.close();
    };
    let rename = StoredValue::new(rename);
    let delete = StoredValue::new(delete);
    let g = gebiet.clone();
    view! {
        {move || {
            let Some(s) = info.get() else {
                return view! { <Empty icon=IconName::MapPin title="Nicht mehr da" text="Dieses Gebiet gibt es nicht mehr, oder du siehst es nicht mehr." /> }.into_any();
            };
            let g = g.clone();
            let (g1, g2, g3, g4, g5) = (g.clone(), g.clone(), g.clone(), g.clone(), g.clone());
            if !s.may_read {
                // an outline of another Gruppe: nothing in it is the person's to see or do
                return view! {
                    <div class="stack">
                        <p class="body muted">{s.line.clone()}</p>
                        <Banner icon=IconName::Lock text="Dieses Gebiet gehört einer anderen Gruppe. Du siehst nur seinen Umriss." kind=BannerKind::Quiet />
                    </div>
                }
                .into_any();
            }
            let meter = if s.progress.percent() >= 100 { Meter::Done } else { Meter::Primary };
            let name = s.name.clone();
            let (mapped, may_draw) = (s.mapped, s.may_draw);
            let prepare = move |()| {
                ui.note("Die Häuser werden ermittelt …");
                core.prepare_map(
                    &g5,
                    move |done: Result<u32, fm_domain::Reason>| match done {
                        Ok(n) => ui.note(format!("Karte bereit · {}", words::houses(n))),
                        Err(r) => ui.say(format!("Geht nicht: {}", words::reason(&r))),
                    },
                )
            };
            view! {
                <div class="stack gebiet-sheet">
                    <p class="body muted">{s.line.clone()}</p>
                    <div class="row">
                        <Progress value=s.progress.percent() label="Fortschritt" meter=meter thick=true />
                        <span class="title tabular">{format!("{} %", s.progress.percent())}</span>
                    </div>
                    <div class="stats four" data-row="" role="list">
                        <div class="stat done" role="listitem"><span class="stat-n">{s.progress.done}</span><span class="stat-l">"erledigt"</span></div>
                        <div class="stat later" role="listitem"><span class="stat-n">{s.progress.later}</span><span class="stat-l">"später"</span></div>
                        <div class="stat nope" role="listitem"><span class="stat-n">{s.progress.nope}</span><span class="stat-l">"geht nicht"</span></div>
                        <div class="stat" role="listitem"><span class="stat-n">{s.progress.open()}</span><span class="stat-l">"offen"</span></div>
                    </div>
                    {s.run.clone().map(|(id, started, persons, houses, _)| {
                        let id2 = id.clone();
                        let offset = -(js_sys::Date::new_0().get_timezone_offset() as i64);
                        view! {
                            <div class="card primary stack">
                                <div class="row">
                                    <span class="live-dot" aria-hidden="true"></span>
                                    <p class="label grow">{format!("Lauf seit {}", overview::clock(started, offset))}</p>
                                </div>
                                <p class="headline">{format!("{} in diesem Lauf", words::houses(houses))}</p>
                                <p class="body">{format!("{persons} Personen gezählt · {} gerade online", s.out_there)}</p>
                                <Button label="Lauf ansehen" tone=Tone::Text icon=IconName::Chart on_click={
                                    let id = id.clone();
                                    move |()| ui.show(Place::Lauf(id.clone()))
                                } />
                                <Show when=move || s.may_run>
                                    <div class="row">
                                        <IconButton icon=IconName::Minus label="Eine Person weniger" tone=Tone::Tonal disabled=persons <= 1 on_click={
                                            let id = id.clone();
                                            move |()| act(core, ui, Body::RunUpdate { id: id.clone(), persons: Some(persons - 1), join: None }, "")
                                        } />
                                        <IconButton icon=IconName::Plus label="Eine Person mehr" tone=Tone::Tonal on_click={
                                            let id = id.clone();
                                            move |()| act(core, ui, Body::RunUpdate { id: id.clone(), persons: Some(persons + 1), join: None }, "")
                                        } />
                                        <span class="grow"></span>
                                        <Button label="Lauf beenden" tone=Tone::Danger on_click={
                                            let id = id2.clone();
                                            move |()| act(core, ui, Body::RunEnd { id: id.clone() }, "Lauf beendet")
                                        } />
                                    </div>
                                </Show>
                            </div>
                        }
                    })}
                    {(!mapped).then(|| {
                        let text = if may_draw { "Die Häuser dieses Gebiets sind noch nicht ermittelt." } else { "Die Häuser dieses Gebiets ermittelt das Gerät der Leitung." };
                        view! {
                            <Banner icon=IconName::Download text=text kind=BannerKind::Quiet>
                                {may_draw.then(|| view! { <Button label="Jetzt ermitteln" tone=Tone::Text on_click=prepare /> })}
                            </Banner>
                        }
                    })}
                    <div class="stack">
                        {if s.working {
                            view! { <Button label="Fertig hier" tone=Tone::Tonal size=Size::M block=true icon=IconName::Exit on_click=move |()| { actions::stop_working(core, ui); ui.close(); } /> }.into_any()
                        } else {
                            let label = if s.may_mark { "Hier verteilen" } else { "Häuser ansehen" };
                            view! { <Button label=label tone=Tone::Filled size=Size::M block=true icon=IconName::Tap on_click=move |()| { actions::work_in(core, ui, &g1); ui.close(); } /> }.into_any()
                        }}
                        <ButtonGroup>
                            <Show when=move || s.may_run && s.run.is_none() && s.art == Art::Austeilen>
                                <Button label="Lauf starten" tone=Tone::Tonal icon=IconName::Flag on_click={ let g = g2.clone(); move |()| ui.show(Place::StartLauf { gebiet: g.clone(), then_mark: false }) } />
                            </Show>
                            <Show when=move || s.may_collect && s.collected_by_me.is_none() && s.art == Art::Abholen>
                                <Button label="Übernehmen" tone=Tone::Tonal icon=IconName::Hand on_click={ let g = g3.clone(); move |()| act(core, ui, Body::Collect { gebiet: g.clone() }, "Übernommen") } />
                            </Show>
                            <Show when=move || s.collected_by_me == Some(true)>
                                <Button label="Zurückgeben" tone=Tone::Tonal icon=IconName::Undo on_click={ let g = g4.clone(); move |()| act(core, ui, Body::Release { gebiet: g.clone() }, "Zurückgegeben") } />
                            </Show>
                            <Show when=move || s.may_draw>
                                <Button label="Umbenennen" tone=Tone::Outlined icon=IconName::Pen on_click={ let n = name.clone(); move |()| { new_name.set(n.clone()); renaming.set(true); } } />
                                <IconButton icon=IconName::Trash label="Löschen" tone=Tone::Outlined on_click=move |()| deleting.set(true) />
                            </Show>
                        </ButtonGroup>
                    </div>
                </div>
            }
            .into_any()
        }}
        <Dialog
            open=renaming
            title="Gebiet umbenennen"
            on_close=move |()| renaming.set(false)
            body=move || view! { <TextField label="Name" value=new_name on_input=move |v| new_name.set(v) max=80u32 on_enter=move |()| rename.with_value(|f| f()) /> }
        >
            <Button label="Abbrechen" tone=Tone::Text on_click=move |()| renaming.set(false) />
            <Button label="Speichern" tone=Tone::Filled on_click=move |()| rename.with_value(|f| f()) />
        </Dialog>
        <Dialog
            open=deleting
            title="Gebiet löschen?"
            text="Das Gebiet verschwindet für alle. Seine Markierungen bleiben erhalten, bis die Leitung sie aufräumt."
            on_close=move |()| deleting.set(false)
        >
            <Button label="Abbrechen" tone=Tone::Text on_click=move |()| deleting.set(false) />
            <Button label="Löschen" tone=Tone::Danger on_click=move |()| delete.with_value(|f| f()) />
        </Dialog>
    }
}
