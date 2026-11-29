//! Inviting (Plan 064 P5, U8): which role, for which place, then a code to hand on: as a link (the share sheet of the phone) or as the
//! code itself. Only the roles and places `fm_rights::may_grant` allows are offered; whether it holds is the directory's to decide. The open
//! invitations are listed below, newest first, each to hand on again (while its code is known on this device) or to withdraw.
use crate::{
    app::state::Ui,
    core::Core,
    model::{search::fits, words},
    screens::people::{ask, follow, gruppe_namer, scope_words},
    ui::*,
};
use fm_protocol::{display_code, Invite, PeopleAsk, Person};
use fm_rights::{may_grant, Role, Scope};
use leptos::prelude::*;

/// The roles and places the person may invite to: every pair `may_grant` allows, by role.
fn offers(core: Core) -> Vec<(Role, Vec<Scope>)> {
    core.peek(|i| {
        let frame = i.device.aktion();
        let mut scopes = vec![Scope::Aktion { org: frame.org.clone(), aktion: frame.aktion.clone() }];
        scopes.extend(i.device.world().gruppen.values().filter(|h| !h.deleted).map(|h| Scope::Gruppe {
            org: frame.org.clone(),
            aktion: frame.aktion.clone(),
            gruppe: h.value.id.clone(),
        }));
        let now = crate::core::now();
        [Role::Admin, Role::Lead, Role::Member, Role::Helper, Role::Viewer]
            .into_iter()
            .map(|role| (role, scopes.iter().filter(|s| may_grant(&i.device.me().access, now, role, s).is_allowed()).cloned().collect::<Vec<_>>()))
            .filter(|(_, s)| !s.is_empty())
            .collect()
    })
    .unwrap_or_default()
}

/// Hand an invitation on: the link (share sheet, or copied), or only the code (copied).
fn hand_on(ui: Ui, code: &str, link: bool) {
    let shown = display_code(code);
    let (text, title) = if link { (crate::platform::join_link(&shown), "Einladung zur Flyer Map".to_string()) } else { (shown, String::new()) };
    let copy_only = !link;
    crate::platform::share(text, title, move |how| match how.as_str() {
        "copied" => ui.note(if copy_only { "Code kopiert" } else { "Link kopiert" }),
        "shared" => {}
        _ => ui.say("Ließ sich nicht teilen. Den Code kannst du auch abschreiben."),
    });
}

#[component]
pub fn Access(core: Core, ui: Ui) -> impl IntoView {
    let list = RwSignal::new(Vec::<Person>::new());
    let invites = RwSignal::new(Vec::<Invite>::new());
    follow(core, list, invites);
    let offers = StoredValue::new(offers(core));
    let namer = StoredValue::new_local(gruppe_namer(core));
    let may = offers.with_value(|o| !o.is_empty());
    // the role chosen, and the place for it; a member is what is asked for most
    let role = RwSignal::new(offers.with_value(|o| o.iter().find(|(r, _)| *r == Role::Member).or(o.first()).map(|(r, _)| *r)).unwrap_or(Role::Member));
    let place = RwSignal::new(0usize);
    let places = Memo::new(move |_| {
        let r = role.get();
        offers.with_value(|o| o.iter().find(|(x, _)| *x == r).map(|(_, s)| s.clone()).unwrap_or_default())
    });
    // the invitation just made: its code is shown large until the next one
    let fresh = RwSignal::new(None::<Invite>);
    let make = move |()| {
        let Some(scope) = places.with_untracked(|p| p.get(place.get_untracked()).cloned()) else { return };
        let before: Vec<String> = invites.with_untracked(|l| l.iter().map(|i| i.id.clone()).collect());
        ask(core, ui, list, invites, PeopleAsk::Invite { role: role.get_untracked(), scope }, "");
        fresh.set(invites.with_untracked(|l| l.iter().find(|i| !before.contains(&i.id) && !i.code.is_empty()).cloned()));
    };
    let shown = move || {
        let q = ui.filter.get();
        let mut v: Vec<Invite> =
            invites.get().into_iter().filter(|i| fits(&format!("{} {}", words::role(i.role), namer.with_value(|f| scope_words(&i.scope, f))), &q)).collect();
        v.sort_by_key(|i| std::cmp::Reverse(i.not_after));
        v
    };
    view! {
        <Show when=move || may fallback=|| view! { <Banner icon=IconName::Lock text="Einladen dürfen Leitung und Gruppenleitung." kind=BannerKind::Quiet /> }>
            <section class="card stack invite-card" aria-label="Jemanden einladen">
                <h3 class="title">"Jemanden einladen"</h3>
                <p class="body muted">"Wer den Code bekommt, tritt mit dieser Rolle bei. Ein Code gilt eine Woche."</p>
                <ul class="list invite-roles" role="radiogroup" aria-label="Rolle">
                    {offers
                        .get_value()
                        .into_iter()
                        .map(|(r, _)| {
                            let chosen = move || role.get() == r;
                            view! {
                                <li>
                                    <button
                                        type="button"
                                        class="list-item two state invite-role"
                                        role="radio"
                                        aria-checked=move || chosen().to_string()
                                        on:click=move |_| {
                                            role.set(r);
                                            place.set(0);
                                        }
                                    >
                                        <span class="radio-dot" aria-hidden="true"></span>
                                        <span class="list-text">
                                            <span class="list-headline">{words::role(r)}</span>
                                            <span class="list-support">{words::role_does(r)}</span>
                                        </span>
                                    </button>
                                </li>
                            }
                        })
                        .collect_view()}
                </ul>
                <Show when=move || places.with(|p| p.len() > 1)>
                    <div class="stack tight">
                        <span class="label">"Für"</span>
                        <div class="chips" role="radiogroup" aria-label="Für">
                            {move || places
                                .get()
                                .into_iter()
                                .enumerate()
                                .map(|(n, s)| {
                                    let label = namer.with_value(|f| scope_words(&s, f));
                                    view! { <Chip label=label selected=Signal::derive(move || place.get() == n) on_click=move |()| place.set(n) /> }
                                })
                                .collect_view()}
                        </div>
                    </div>
                </Show>
                <Button label="Code erzeugen" tone=Tone::Filled icon=IconName::Plus on_click=make />
            </section>
            {move || fresh.get().map(|inv| {
                let (c1, c2) = (inv.code.clone(), inv.code.clone());
                let what = format!("{} · {}", words::role(inv.role), namer.with_value(|f| scope_words(&inv.scope, f)));
                view! {
                    <section class="card primary stack invite-fresh" aria-label="Neue Einladung">
                        <span class="label">{what}</span>
                        <p class="invite-code code-text" aria-label="Einladungscode">{display_code(&inv.code)}</p>
                        <p class="body-s">"Der Code ist nur jetzt zu sehen. Gib ihn weiter oder teile den Link."</p>
                        <ButtonGroup>
                            <Button label="Link teilen" tone=Tone::Filled icon=IconName::Link on_click=move |()| hand_on(ui, &c1, true) />
                            <Button label="Code kopieren" tone=Tone::Tonal icon=IconName::Clipboard on_click=move |()| hand_on(ui, &c2, false) />
                        </ButtonGroup>
                    </section>
                }
            })}
        </Show>
        <Show when=move || !invites.with(Vec::is_empty)>
            <h3 class="list-heading">"Offene Einladungen"</h3>
        </Show>
        <ul class="list" aria-label="Offene Einladungen">
            <For each=shown key=|i| (i.id.clone(), i.code.clone()) let:invite>
                {
                    let id = invite.id.clone();
                    let code = invite.code.clone();
                    let offset = -(js_sys::Date::new_0().get_timezone_offset() as i64);
                    let what = format!("{} · bis {}", namer.with_value(|f| scope_words(&invite.scope, f)), crate::model::overview::date(invite.not_after, offset));
                    view! {
                        <li class="list-item two">
                            <span class="list-lead primary"><Icon name=IconName::Link /></span>
                            <span class="list-text">
                                <span class="list-headline">{words::role(invite.role)}</span>
                                <span class="list-support">{what}</span>
                            </span>
                            <span class="list-trail">
                                {(!code.is_empty()).then(|| {
                                    let code = code.clone();
                                    view! { <IconButton icon=IconName::Send label="Einladung teilen" on_click=move |()| hand_on(ui, &code, true) /> }
                                })}
                                <IconButton icon=IconName::Trash label="Einladung zurückziehen" on_click=move |()| {
                                    if fresh.with_untracked(|f| f.as_ref().is_some_and(|f| f.id == id)) {
                                        fresh.set(None);
                                    }
                                    ask(core, ui, list, invites, PeopleAsk::Withdraw { id: id.clone() }, "Zurückgezogen")
                                } />
                            </span>
                        </li>
                    }
                }
            </For>
        </ul>
    }
}
