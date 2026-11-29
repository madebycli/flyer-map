//! People and access in the Studio: who is in the Aktion (and online), their rights where the person may see them, and invitations.
use crate::{
    app::state::Ui,
    core::Core,
    model::{search::fits, words},
    ui::*,
};
use fm_domain::GruppeId;
use fm_protocol::{PeopleAsk, Person};
use fm_rights::{may_grant, Grant, Role, Scope};
use leptos::prelude::*;

fn scope_words(scope: &Scope, gruppe_name: impl Fn(&GruppeId) -> Option<String>) -> String {
    match scope {
        Scope::Organisation { .. } => "ganze Organisation".into(),
        Scope::Aktion { .. } => "ganze Aktion".into(),
        Scope::Gruppe { gruppe, .. } => format!("Gruppe {}", gruppe_name(gruppe).unwrap_or_else(|| gruppe.to_string())),
        Scope::Gebiet { gebiet, .. } => format!("Gebiet {gebiet}"),
    }
}

fn gruppe_namer(core: Core) -> impl Fn(&GruppeId) -> Option<String> {
    let names: Vec<(GruppeId, String)> =
        core.peek(|i| i.device.world().gruppen.values().map(|h| (h.value.id.clone(), h.value.name.clone())).collect()).unwrap_or_default();
    move |id| names.iter().find(|(g, _)| g == id).map(|(_, n)| n.clone())
}

/// The people and invitations as the core has them, kept up to date: on the real Aktion the directory answers later, and someone may join
/// while the list is open (Plan 064 B9: a person who joined by invitation was missing until the app was loaded again). Opening the list asks
/// the directory again; so does somebody coming online who is not in it.
fn follow(core: Core, list: RwSignal<Vec<Person>>, invites: RwSignal<Vec<fm_protocol::Invite>>) {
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

fn ask(core: Core, ui: Ui, list: RwSignal<Vec<Person>>, invites: RwSignal<Vec<fm_protocol::Invite>>, what: PeopleAsk, done: &'static str) {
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

#[component]
pub fn People(core: Core, ui: Ui) -> impl IntoView {
    let list = RwSignal::new(Vec::<Person>::new());
    let invites = RwSignal::new(Vec::new());
    follow(core, list, invites);
    let online = Memo::new(move |_| core.read(|i| i.device.online().iter().map(|o| o.principal.clone()).collect::<Vec<_>>()).unwrap_or_default());
    let me = core.peek(|i| i.device.me().principal.clone()).unwrap_or_default();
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

/// The roles and places the person may invite to: every pair `may_grant` allows.
fn offers(core: Core) -> Vec<(Role, Scope)> {
    core.peek(|i| {
        let frame = i.device.aktion();
        let mut scopes = vec![Scope::Aktion { org: frame.org.clone(), aktion: frame.aktion.clone() }];
        scopes.extend(i.device.world().gruppen.values().filter(|h| !h.deleted).map(|h| Scope::Gruppe {
            org: frame.org.clone(),
            aktion: frame.aktion.clone(),
            gruppe: h.value.id.clone(),
        }));
        let now = crate::core::now();
        let mut out = Vec::new();
        for role in [Role::Admin, Role::Lead, Role::Member, Role::Helper, Role::Viewer] {
            for scope in &scopes {
                if may_grant(&i.device.me().access, now, role, scope).is_allowed() {
                    out.push((role, scope.clone()));
                }
            }
        }
        out
    })
    .unwrap_or_default()
}

#[component]
pub fn Access(core: Core, ui: Ui) -> impl IntoView {
    let list = RwSignal::new(Vec::<Person>::new());
    let invites = RwSignal::new(Vec::new());
    follow(core, list, invites);
    let offers = offers(core);
    let namer = StoredValue::new_local(gruppe_namer(core));
    let chosen = RwSignal::new(0usize);
    let may = !offers.is_empty();
    let labels: Vec<(usize, String, Option<IconName>)> = offers
        .iter()
        .enumerate()
        .map(|(n, (role, scope))| (n, format!("{} · {}", words::role(*role), namer.with_value(|f| scope_words(scope, f))), None))
        .collect();
    let offers = StoredValue::new(offers);
    view! {
        <Show when=move || may fallback=|| view! { <Banner icon=IconName::Lock text="Einladen dürfen Leitung und Gruppenleitung." kind=BannerKind::Quiet /> }>
            <div class="card stack">
                <h3 class="title">"Jemanden einladen"</h3>
                <p class="body muted">"Wer den Code bekommt, tritt mit dieser Rolle bei. Ein Code gilt eine Woche."</p>
                <div class="offer-list" role="radiogroup" aria-label="Rolle">
                    {labels
                        .clone()
                        .into_iter()
                        .map(|(n, label, _)| {
                            let fit = label.clone();
                            view! {
                                <Show when=move || fits(&fit, &ui.filter.get()) || chosen.get() == n>
                                    <Chip label=label.clone() selected=Signal::derive(move || chosen.get() == n) on_click=move |()| chosen.set(n) />
                                </Show>
                            }
                        })
                        .collect_view()}
                </div>
                <Button label="Code erzeugen" tone=Tone::Filled icon=IconName::Plus on_click=move |()| {
                    if let Some((role, scope)) = offers.with_value(|o| o.get(chosen.get_untracked()).cloned()) {
                        ask(core, ui, list, invites, PeopleAsk::Invite { role, scope }, "Einladung erstellt");
                    }
                } />
            </div>
        </Show>
        <ul class="list">
            <For
                each=move || {
                    let q = ui.filter.get();
                    invites.get().into_iter().filter(|i| fits(&format!("{} {}", words::role(i.role), namer.with_value(|f| scope_words(&i.scope, f))), &q)).collect::<Vec<_>>()
                }
                key=|i| i.id.clone()
                let:invite
            >
                {
                    let id = invite.id.clone();
                    let what = format!("{} · {} · bis {}", words::role(invite.role), namer.with_value(|f| scope_words(&invite.scope, f)), crate::model::overview::date(invite.not_after, -(js_sys::Date::new_0().get_timezone_offset() as i64)));
                    view! {
                        <li class="list-item two">
                            <span class="list-lead primary"><Icon name=IconName::Link /></span>
                            <span class="list-text">
                                <span class="list-headline code-text">
                                    {if invite.code.is_empty() { "Code nur beim Erzeugen sichtbar".to_string() } else { fm_protocol::display_code(&invite.code) }}
                                </span>
                                <span class="list-support">{what}</span>
                            </span>
                            <IconButton icon=IconName::Trash label="Einladung zurückziehen" on_click=move |()| ask(core, ui, list, invites, PeopleAsk::Withdraw { id: id.clone() }, "Zurückgezogen") />
                        </li>
                    }
                }
            </For>
        </ul>
    }
}
