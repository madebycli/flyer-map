//! People and access in the Studio: who is in the Aktion (and online), their rights where the person may see them, and invitations.
use crate::{
    app::state::Ui,
    core::Core,
    model::{search::fits, words},
    ui::*,
};
use fm_protocol::{PeopleAsk, Person};
use fm_rights::{may_grant, Grant, Scope};
use leptos::prelude::*;

pub(crate) fn scope_words(scope: &Scope, name: impl Fn(&str) -> Option<String>) -> String {
    match scope {
        Scope::Organisation { .. } => "ganze Organisation".into(),
        Scope::Aktion { .. } => "ganze Aktion".into(),
        Scope::Gruppe { gruppe, .. } => format!("Gruppe {}", name(gruppe.as_str()).unwrap_or_else(|| gruppe.to_string())),
        Scope::Gebiet { gebiet, .. } => format!("Gebiet {}", name(gebiet.as_str()).unwrap_or_else(|| gebiet.to_string())),
    }
}

/// The names of the Gruppen and Gebiete, by id (for the places of rights and invitations).
pub(crate) fn gruppe_namer(core: Core) -> impl Fn(&str) -> Option<String> {
    let names: Vec<(String, String)> = core
        .peek(|i| {
            let w = i.device.world();
            w.gruppen
                .values()
                .map(|h| (h.value.id.to_string(), h.value.name.clone()))
                .chain(w.gebiete.values().map(|h| (h.value.id.to_string(), h.value.name.clone())))
                .collect()
        })
        .unwrap_or_default();
    move |id| names.iter().find(|(g, _)| g == id).map(|(_, n)| n.clone())
}

/// The people and invitations as the core has them, kept up to date: on the real Aktion the directory answers later, and someone may join
/// while the list is open (Plan 064 B9: a person who joined by invitation was missing until the app was loaded again). Opening the list asks
/// the directory again; so does somebody coming online who is not in it.
pub(crate) fn follow(core: Core, list: RwSignal<Vec<Person>>, invites: RwSignal<Vec<fm_protocol::Invite>>) {
    core.refresh_people();
    Effect::new(move |_| {
        core.rev.track();
        if let Ok(p) = core.people(PeopleAsk::List) {
            if list.with_untracked(|l| l != &p.people) {
                list.set(p.people);
            }
            if invites.with_untracked(|i| i != &p.invites) {
                invites.set(p.invites);
            }
        }
    });
    let online = Memo::new(move |_| core.read(|i| i.device.online().iter().map(|o| o.principal.clone()).collect::<Vec<_>>()).unwrap_or_default());
    Effect::new(move |_| {
        let stranger = online.with(|o| o.iter().any(|p| list.with_untracked(|l| !l.iter().any(|x| &x.principal == p))));
        if stranger {
            core.refresh_people();
        }
    });
}

pub(crate) fn ask(core: Core, ui: Ui, list: RwSignal<Vec<Person>>, invites: RwSignal<Vec<fm_protocol::Invite>>, what: PeopleAsk, done: &'static str) {
    match core.people(what) {
        Ok(p) => {
            list.set(p.people);
            invites.set(p.invites);
            if !done.is_empty() {
                ui.note(done);
            }
        }
        Err(r) => ui.say(format!("Geht nicht: {}", words::reason(&r))),
    }
}

/// The marks of every Gebiet the person may see, held while the team page is open (for what the team did, P7); those not worked in are let
/// go again when it closes.
fn hold_all(core: Core, ui: Ui) {
    let ids: Vec<fm_domain::GebietId> = core
        .peek(|i| {
            let now = crate::core::now();
            i.device
                .world()
                .gebiete
                .values()
                .filter(|h| !h.deleted && i.device.may(fm_domain::Action::Read, &h.value.id, now))
                .map(|h| h.value.id.clone())
                .collect()
        })
        .unwrap_or_default();
    let fresh: Vec<_> = ids.into_iter().filter(|g| !core.peek(|i| i.device.opened().contains(g)).unwrap_or(true)).collect();
    for g in &fresh {
        core.open(g);
    }
    on_cleanup(move || {
        for g in &fresh {
            if ui.working.get_untracked().as_ref() != Some(g) {
                core.close(g);
            }
        }
    });
}

/// What the team did today, from the marks held (P7): per person, and the latest changes.
fn activity(core: Core) -> (std::collections::BTreeMap<String, crate::model::activity::Day>, Vec<crate::model::activity::Change>) {
    let offset = -(js_sys::Date::new_0().get_timezone_offset() as i64);
    let since = crate::model::activity::start_of_day(crate::core::now(), offset);
    core.read(|i| {
        let ids: Vec<_> = i.device.opened().into_iter().cloned().collect();
        let sheets: Vec<(fm_domain::GebietId, fm_domain::Sheet)> = ids.into_iter().filter_map(|g| i.device.sheet(&g).map(|s| (g, s))).collect();
        (crate::model::activity::days(sheets.iter().map(|(_, s)| s), since), crate::model::activity::latest(sheets.iter().map(|(g, s)| (g, s)), 8))
    })
    .unwrap_or_default()
}

#[component]
pub fn People(core: Core, ui: Ui) -> impl IntoView {
    let list = RwSignal::new(Vec::<Person>::new());
    let invites = RwSignal::new(Vec::new());
    follow(core, list, invites);
    hold_all(core, ui);
    let today = Memo::new(move |_| activity(core));
    let online = Memo::new(move |_| core.read(|i| i.device.online().iter().map(|o| o.principal.clone()).collect::<Vec<_>>()).unwrap_or_default());
    let me = core.peek(|i| i.device.me().principal.clone()).unwrap_or_default();
    let me2 = StoredValue::new(me.clone());
    let taking = RwSignal::new(None::<(String, String, Grant)>);
    let namer = StoredValue::new_local(gruppe_namer(core));
    // the field over the list filters it by name and role (Plan 064 U11)
    let shown = move || {
        let q = ui.filter.get();
        list.get()
            .into_iter()
            .filter(|p| fits(&format!("{} {}", p.name, p.grants.iter().map(|g| words::role(g.role)).collect::<Vec<_>>().join(" ")), &q))
            .collect::<Vec<_>>()
    };
    view! {
        <Show when=move || shown().is_empty() && !ui.filter.with(String::is_empty)>
            <crate::screens::studio::NoneFits />
        </Show>
        <ul class="list">
            <For each=shown key=|p| (p.principal.clone(), p.grants.len()) let:person>
                {
                    let principal = person.principal.clone();
                    let is_me = principal == me;
                    let role = person.grants.iter().map(|g| g.role).min();
                    let what = match role {
                        Some(r) => format!("{} · {}", words::role(r), namer.with_value(|n| scope_words(&person.grants[0].scope, n))),
                        None => "in der Aktion".to_string(),
                    };
                    let p3 = principal.clone();
                    let what = Signal::derive(move || {
                        let done = today.with(|t| t.0.get(&p3).map_or(0, |d| d.houses));
                        if done > 0 { format!("heute {} · {what}", words::houses(done)) } else { what.clone() }
                    });
                    let p2 = principal.clone();
                    let here = Signal::derive(move || online.with(|o| o.contains(&p2)));
                    let grant = person.grants.first().cloned();
                    let name = person.name.clone();
                    let may_take = !is_me && grant.as_ref().is_some_and(|g| core.peek(|i| may_grant(&i.device.me().access, crate::core::now(), g.role, &g.scope).is_allowed()).unwrap_or(false));
                    view! {
                        <li class="list-item two">
                            <Avatar name=person.name.clone() />
                            <span class="list-text">
                                <span class="list-headline">{format!("{}{}", person.name, if is_me { " (du)" } else { "" })}</span>
                                <span class="list-support">{what}</span>
                            </span>
                            <span class="list-trail">
                                <Show when=move || here.get()>
                                    <span class="online-dot" title="gerade online"></span>
                                </Show>
                                <Show when=move || may_take>
                                    <IconButton icon=IconName::Trash label="Zugang entziehen" on_click={
                                        let (principal, name, grant) = (principal.clone(), name.clone(), grant.clone());
                                        move |()| if let Some(g) = grant.clone() { taking.set(Some((principal.clone(), name.clone(), g))) }
                                    } />
                                </Show>
                            </span>
                        </li>
                    }
                }
            </For>
        </ul>
        <crate::screens::access::OpenInvites core=core ui=ui list=list invites=invites />
        // what happened lately, while the field does not look for someone
        <Show when=move || today.with(|t| !t.1.is_empty()) && ui.filter.with(String::is_empty)>
            <h3 class="list-heading">"Zuletzt"</h3>
            <ul class="list" aria-label="Zuletzt">
                {move || {
                    let names: Vec<(String, String)> = list.with(|l| l.iter().map(|p| (p.principal.clone(), p.name.clone())).collect());
                    let me = me2.get_value();
                    let offset = -(js_sys::Date::new_0().get_timezone_offset() as i64);
                    today
                        .get()
                        .1
                        .into_iter()
                        .map(|c| {
                            let who = if c.by == me { "du".to_string() } else { names.iter().find(|(p, _)| *p == c.by).map_or_else(|| "jemand".to_string(), |(_, n)| n.clone()) };
                            let gebiet = core.peek(|i| i.device.world().gebiet(&c.gebiet).map(|g| g.name.clone())).flatten().unwrap_or_default();
                            let address = core
                                .ground(&c.gebiet)
                                .and_then(|gr| gr.field.houses.iter().find(|h| h.key == c.key).map(|h| gr.field.address(h)))
                                .unwrap_or_else(|| "Haus".into());
                            view! {
                                <Row
                                    headline=address
                                    support=format!("{} · {} · {who} · {}", words::status(c.status), gebiet, crate::model::overview::clock(c.at, offset))
                                    lead=Lead::Icon(crate::screens::bench::status_icon(c.status))
                                />
                            }
                        })
                        .collect_view()
                }}
            </ul>
        </Show>
        <Dialog
            open=Signal::derive(move || taking.with(Option::is_some))
            title="Zugang entziehen?"
            text=Signal::derive(move || taking.with(|t| t.as_ref().map(|(_, n, g)| format!("{n} verliert die Rolle „{}“ und wird sofort getrennt.", words::role(g.role))).unwrap_or_default()))
            on_close=move |()| taking.set(None)
        >
            <Button label="Abbrechen" tone=Tone::Text on_click=move |()| taking.set(None) />
            <Button label="Entziehen" tone=Tone::Danger on_click=move |()| {
                if let Some((principal, _, grant)) = taking.get_untracked() {
                    ask(core, ui, list, invites, PeopleAsk::Revoke { principal, grant }, "Zugang entzogen");
                }
                taking.set(None);
            } />
        </Dialog>
    }
}
