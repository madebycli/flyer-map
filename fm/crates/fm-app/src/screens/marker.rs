//! The one button at the bottom (Plan 064 N5): the marker, in the shape of the marking button of v5. A tap opens a small card over it: which
//! Gebiet (only when there are several), then how: with the Lauf under way ("Mitmachen"), a new Lauf ("Lauf starten") or without one ("Ohne
//! Lauf"). Then the button gives way to the bench, and "Fertig" on the bench brings it back. Drawing a new Gebiet is the last line of the
//! card for those who may (and is on the page of the Gebiete and among the commands); there is no second button.
//!
//! Every offer is a hint from the rights the device knows; whether it holds is the server's to decide (`fm_domain::judge::may_join` for
//! being in a Lauf, the rules of `RunStart` for starting one).
use crate::{
    app::{
        actions,
        state::{Place, Ui},
    },
    core::Core,
    model::{
        overview::{self, Progress},
        search,
    },
    ui::*,
};
use fm_domain::{Action, Art, GebietId, LaufId};
use leptos::prelude::*;

/// More Gebiete than this: the card has a field to find one.
const FIELD_FROM: usize = 6;

/// A Gebiet the person may mark in, as the card shows it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Spot {
    id: GebietId,
    name: String,
    percent: u32,
    /// The Lauf under way in it: its id, since when, how many are out, and whether the person may be in it.
    run: Option<(LaufId, String, usize, bool)>,
    may_start: bool,
    /// A Lauf that ended within a day, to go on with (D1): its id and when it began.
    resume: Option<(LaufId, String)>,
}

impl Spot {
    /// What can be chosen for it besides "Ohne Lauf".
    fn has_choice(&self) -> bool {
        self.run.as_ref().is_some_and(|r| r.3) || (self.run.is_none() && (self.may_start || self.resume.is_some()))
    }
}

fn spots(core: Core) -> Vec<Spot> {
    let now = crate::core::now();
    let offset = -(js_sys::Date::new_0().get_timezone_offset() as i64);
    let mut v: Vec<Spot> = core
        .read(|i| {
            let world = i.device.world();
            world
                .gebiete
                .values()
                .filter(|h| !h.deleted && i.device.may(Action::Mark, &h.value.id, now))
                .map(|h| {
                    let g = &h.value;
                    let run = overview::running_in(world, &g.id).map(|l| {
                        let here = i.device.online().iter().filter(|o| o.lauf.as_ref() == Some(&l.id)).count();
                        (l.id.clone(), overview::clock(l.started_at, offset), here.max(usize::from(l.persons)), i.device.may_join(&l.id, now))
                    });
                    let may_start = g.art == Art::Austeilen && i.device.may(Action::StartRun, &g.id, now);
                    let percent = Progress::of(&i.device.tally(&g.id), overview::houses(g)).percent();
                    let resume = (run.is_none() && i.device.may(Action::StartRun, &g.id, now))
                        .then(|| overview::resumable(world, &g.id, now).map(|l| (l.id.clone(), overview::clock(l.started_at, offset))))
                        .flatten();
                    Spot { id: g.id.clone(), name: g.name.clone(), percent, run, may_start, resume }
                })
                .collect()
        })
        .unwrap_or_default();
    // where a Lauf is under way first, then by name
    v.sort_by(|a, b| b.run.is_some().cmp(&a.run.is_some()).then_with(|| search::natural(&a.name, &b.name)));
    v
}

/// Into the Gebiet, marking; out with the Lauf, or with none.
fn go(core: Core, ui: Ui, g: &GebietId, lauf: Option<LaufId>) {
    ui.choosing.set(false);
    ui.close();
    actions::work_in(core, ui, g);
    core.join_lauf(lauf);
}

#[component]
pub fn Marker(core: Core, ui: Ui) -> impl IntoView {
    // the Gebiete with all the card shows are only worked out while the card is open; closed, the button only needs to know whether there
    // is anything to mark
    let any = Memo::new(move |_| {
        core.read(|i| i.device.world().gebiete.values().any(|h| !h.deleted && i.device.may(Action::Mark, &h.value.id, crate::core::now()))).unwrap_or(false)
    });
    // the card keeps its lines until it has folded away into the button (else it shrinks empty: a line at the bottom); then they go
    let filled = RwSignal::new(false);
    Effect::new(move |_| {
        if ui.choosing.get() {
            filled.set(true);
        } else {
            set_timeout(
                move || {
                    if !ui.choosing.get_untracked() {
                        filled.try_set(false);
                    }
                },
                std::time::Duration::from_millis(450),
            );
        }
    });
    let all = Memo::new(move |_| if filled.get() { spots(core) } else { Vec::new() });
    let may_draw = Memo::new(move |_| core.read(|i| crate::app::rights::may_draw(&i.device, crate::core::now())).unwrap_or(false));
    let picked = RwSignal::new(None::<GebietId>);
    let find = RwSignal::new(String::new());
    let spot = Memo::new(move |_| picked.get().and_then(|g| all.with(|a| a.iter().find(|s| s.id == g).cloned())));
    let shown = Memo::new(move |_| {
        let q = find.get();
        all.with(|a| a.iter().filter(|s| search::fits(&s.name, &q)).cloned().collect::<Vec<_>>())
    });
    let open = move || ui.choosing.get();
    // a tap on the button: straight to work when there is nothing to choose, else the card at the first open question
    let press = move |()| {
        if ui.choosing.get_untracked() {
            ui.choosing.set(false);
            return;
        }
        find.set(String::new());
        let now = spots(core);
        let (one, draw) = ((now.len() == 1).then(|| now[0].clone()), may_draw.get_untracked());
        match one {
            Some(s) if !draw && !s.has_choice() => go(core, ui, &s.id, None),
            Some(s) if !draw => {
                picked.set(Some(s.id));
                ui.choosing.set(true);
            }
            _ => {
                picked.set(None);
                ui.choosing.set(true);
            }
        }
    };
    let choose = move |s: Spot| {
        if s.has_choice() {
            picked.set(Some(s.id));
        } else {
            go(core, ui, &s.id, None);
        }
    };
    let several = move || all.with(|a| a.len() > 1) || may_draw.get();
    view! {
        <Show when=move || any.get() || may_draw.get()>
            <div class="workbar idle">
                <span class="grow"></span>
                <div class="marker" class:open=open>
                    <div class="marker-card" role="dialog" aria-label="Markieren" inert=move || (!open()).then_some("")>
                        {move || filled.get().then(|| match spot.get() {
                            None => view! {
                                <header class="marker-head">
                                    <span class="title-s grow">"Gebiet"</span>
                                </header>
                                <Show when=move || all.with(|a| a.len() > FIELD_FROM)>
                                    <div class="searchbar small marker-find">
                                        <Icon name=IconName::Search />
                                        <input type="search" placeholder="Gebiet suchen" aria-label="Gebiet suchen" prop:value=move || find.get() on:input=move |e| find.set(event_target_value(&e)) />
                                    </div>
                                </Show>
                                <ul class="list marker-list">
                                    <For each=move || shown.get() key=|s| s.clone() let:s>
                                        {
                                            let support = match &s.run {
                                                Some((_, since, out, _)) => format!("Lauf seit {since} · {out} unterwegs"),
                                                None => format!("{} % fertig", s.percent),
                                            };
                                            let lead = if s.run.is_some() { Lead::Primary(IconName::Flag) } else { Lead::Icon(IconName::MapPin) };
                                            let s2 = s.clone();
                                            view! {
                                                <Row headline=s.name.clone() support=support lead=lead on_click=move |()| choose(s2.clone())>
                                                    <Ring value=s.percent meter=Meter::Done />
                                                </Row>
                                            }
                                        }
                                    </For>
                                    <Show when=move || may_draw.get()>
                                        <Row
                                            headline="Neues Gebiet zeichnen"
                                            lead=Lead::Icon(IconName::Pen)
                                            on_click=move |()| crate::screens::topbar::run_cmd(core, ui, crate::model::search::Cmd::NewGebiet)
                                        />
                                    </Show>
                                </ul>
                            }
                            .into_any(),
                            Some(s) => {
                                let g = s.id.clone();
                                let (g1, g2, g3) = (g.clone(), g.clone(), g.clone());
                                let join = s.run.as_ref().filter(|r| r.3).map(|r| (r.0.clone(), format!("Lauf seit {} · {} unterwegs", r.1, r.2)));
                                let start = s.run.is_none() && s.may_start;
                                let resume = s.resume.clone();
                                let g4 = g.clone();
                                view! {
                                    <header class="marker-head">
                                        <Show when=several>
                                            <IconButton icon=IconName::Back label="Anderes Gebiet" on_click=move |()| picked.set(None) />
                                        </Show>
                                        <span class="title-s grow">{s.name.clone()}</span>
                                    </header>
                                    <ul class="list marker-list">
                                        {join.map(|(id, line)| view! {
                                            <Row headline="Mitmachen" support=line lead=Lead::Primary(IconName::Flag) on_click=move |()| go(core, ui, &g1, Some(id.clone())) />
                                        })}
                                        {resume.map(|(id, since)| view! {
                                            <Row headline="Weitermachen" support=format!("Lauf von {since}") lead=Lead::Primary(IconName::Repeat) on_click=move |()| {
                                                if crate::screens::gebiet::act_ok(core, ui, fm_domain::Body::RunResume { id: id.clone() }) {
                                                    go(core, ui, &g4, Some(id.clone()));
                                                }
                                            } />
                                        })}
                                        {start.then(|| view! {
                                            <Row
                                                headline="Lauf starten"
                                                lead=Lead::Primary(IconName::Flag)
                                                on_click=move |()| {
                                                    ui.choosing.set(false);
                                                    ui.show(Place::StartLauf { gebiet: g2.clone(), then_mark: true });
                                                }
                                            />
                                        })}
                                        <Row headline="Ohne Lauf" lead=Lead::Icon(IconName::Tap) on_click=move |()| go(core, ui, &g3, None) />
                                    </ul>
                                }
                                .into_any()
                            }
                        })}
                    </div>
                    <button
                        type="button"
                        class="marker-btn state"
                        aria-label="Markieren"
                        title="Markieren"
                        aria-haspopup="dialog"
                        aria-expanded=move || open().to_string()
                        on:click=move |_| press(())
                    >
                        <Icon name=Signal::derive(move || if open() { IconName::Close } else { IconName::Tap }) />
                    </button>
                </div>
            </div>
        </Show>
    }
}

#[cfg(test)]
mod tests {
    use super::Spot;
    use fm_domain::{GebietId, LaufId};

    fn spot(run: Option<bool>, may_start: bool) -> Spot {
        Spot { id: GebietId::new("g"), name: "G".into(), percent: 0, run: run.map(|may| (LaufId::new("l"), "10:00".into(), 2, may)), may_start, resume: None }
    }

    #[test]
    fn a_choice_is_offered_only_where_there_is_one() {
        assert!(spot(Some(true), false).has_choice(), "a Lauf one may be in: Mitmachen");
        assert!(!spot(Some(false), true).has_choice(), "a Lauf one may not be in, and no second one can start in the same Gebiet");
        assert!(spot(None, true).has_choice(), "no Lauf, may start one");
        assert!(!spot(None, false).has_choice(), "nothing to choose: straight to work");
        let ended = Spot { resume: Some((LaufId::new("l"), "9:00".into())), ..spot(None, false) };
        assert!(ended.has_choice(), "a Lauf of today to go on with (D1)");
    }
}
