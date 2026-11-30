//! Inviting (Plan 064 P5, design manifest §2, §3): the open invitations are a section of the team list; a new one is made in a window of
//! its own (the plus of the team page): first the role, then where (only places the role fits, as a list), then the code in the same
//! window, to share as a link or copy. Only what `fm_rights::may_grant` allows is offered; the directory decides.
use crate::{
    app::state::{Place, Ui},
    core::Core,
    model::{search::fits, words},
    screens::people::{ask, gruppe_namer, scope_words},
    ui::*,
};
use fm_protocol::{display_code, Invite, PeopleAsk, Person};
use fm_rights::{may_grant, Role, Scope};
use leptos::prelude::*;

/// The roles and places the person may invite to: every pair `may_grant` allows, by role.
pub fn offers(core: Core) -> Vec<(Role, Vec<Scope>)> {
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
pub fn hand_on(ui: Ui, code: &str, link: bool) {
    let shown = display_code(code);
    let (text, title) = if link { (crate::platform::join_link(&shown), "Einladung zur Flyer Map".to_string()) } else { (shown, String::new()) };
    let copy_only = !link;
    crate::platform::share(text, title, move |how| match how.as_str() {
        "copied" => ui.note(if copy_only { "Code kopiert" } else { "Link kopiert" }),
        "shared" => {}
        _ => ui.say("Ließ sich nicht teilen."),
    });
}

/// The open invitations, as a section of the team list.
#[component]
pub fn OpenInvites(core: Core, ui: Ui, list: RwSignal<Vec<Person>>, invites: RwSignal<Vec<Invite>>) -> impl IntoView {
    let namer = StoredValue::new_local(gruppe_namer(core));
    let shown = move || {
        let q = ui.filter.get();
        let mut v: Vec<Invite> = invites
            .get()
            .into_iter()
            .filter(|i| fits(&format!("{} {} {}", i.label, words::role(i.role), namer.with_value(|f| scope_words(&i.scope, f))), &q))
            .collect();
        v.sort_by_key(|i| std::cmp::Reverse(i.not_after));
        v
    };
    let offset = -(js_sys::Date::new_0().get_timezone_offset() as i64);
    // the window to change one: its name, and from now on how long it holds
    let changing: RwSignal<Option<(String, String)>> = RwSignal::new(None);
    let name = RwSignal::new(String::new());
    let days: RwSignal<Option<u32>> = RwSignal::new(None);
    Effect::new(move |_| {
        if let Some((_, l)) = changing.get() {
            name.set(l);
            days.set(None);
        }
    });
    let save = move || {
        let Some((id, _)) = changing.get_untracked() else { return };
        changing.set(None);
        ask(core, ui, list, invites, PeopleAsk::Change { id, label: name.get_untracked().trim().to_string(), valid_days: days.get_untracked() }, "Geändert");
    };
    const HOLDS: [(Option<u32>, &str); 5] = [(None, "Wie bisher"), (Some(1), "1 Tag"), (Some(3), "3 Tage"), (Some(7), "1 Woche"), (Some(28), "4 Wochen")];
    view! {
        <Dialog
            open=Signal::derive(move || changing.with(Option::is_some))
            title="Einladung ändern"
            on_close=move |()| changing.set(None)
            body=move || view! {
                <TextField label="Name" value=name on_input=move |v| name.set(v) max=60u32 on_enter=move |()| save() />
                <ul class="list dialog-list" role="radiogroup" aria-label="Gültig ab jetzt">
                    {HOLDS.into_iter().map(|(d, l)| radio_row(l.to_string(), None, Signal::derive(move || days.get() == d), move || days.set(d))).collect_view()}
                </ul>
            }
        >
            <Button label="Abbrechen" tone=Tone::Text on_click=move |()| changing.set(None) />
            <Button label="Speichern" tone=Tone::Filled on_click=move |()| save() />
        </Dialog>
        <Show when=move || !invites.with(Vec::is_empty)>
            <h3 class="list-heading">"Offene Einladungen"</h3>
        </Show>
        <ul class="list" aria-label="Offene Einladungen">
            <For each=shown key=|i| (i.id.clone(), i.code.clone(), i.label.clone(), i.not_after) let:invite>
                {
                    let id = invite.id.clone();
                    let code = invite.code.clone();
                    let place = namer.with_value(|f| scope_words(&invite.scope, f));
                    let until = crate::model::overview::date(invite.not_after, offset);
                    // with a name, the name leads and the role goes into the second line
                    let (headline, support) = if invite.label.is_empty() {
                        (words::role(invite.role).to_string(), format!("{place} · bis {until}"))
                    } else {
                        (invite.label.clone(), format!("{} · {place} · bis {until}", words::role(invite.role)))
                    };
                    let (cid, clabel) = (invite.id.clone(), invite.label.clone());
                    view! {
                        <li class="list-item two">
                            <span class="list-lead primary"><Icon name=IconName::Link /></span>
                            <button type="button" class="list-text state invite-open" aria-label=format!("Einladung ändern: {headline}") on:click=move |_| {
                                changing.set(Some((cid.clone(), clabel.clone())));
                            }>
                                <span class="list-headline">{headline.clone()}</span>
                                <span class="list-support">{support}</span>
                            </button>
                            <span class="list-trail">
                                {(!code.is_empty()).then(|| {
                                    let code = code.clone();
                                    view! { <IconButton icon=IconName::Send label="Einladung teilen" on_click=move |()| hand_on(ui, &code, true) /> }
                                })}
                                <IconButton icon=IconName::Trash label="Einladung zurückziehen" on_click=move |()| ask(core, ui, list, invites, PeopleAsk::Withdraw { id: id.clone() }, "Zurückgezogen") />
                            </span>
                        </li>
                    }
                }
            </For>
        </ul>
    }
}

/// A choice as a full row of a list: a round mark, the words, maybe a second line.
fn radio_row(label: String, support: Option<String>, chosen: Signal<bool>, pick: impl Fn() + 'static) -> impl IntoView {
    let two = support.is_some();
    view! {
        <li>
            <button type="button" class="list-item state pick-row" class:two=two role="radio" aria-checked=move || chosen.get().to_string() on:click=move |_| pick()>
                <span class="radio-dot" aria-hidden="true"></span>
                <span class="list-text">
                    <span class="list-headline">{label}</span>
                    {support.map(|s| view! { <span class="list-support">{s}</span> })}
                </span>
            </button>
        </li>
    }
}

/// The window to invite someone (`Place::Invite`).
#[component]
pub fn InviteSheet(core: Core, ui: Ui) -> impl IntoView {
    let offers = StoredValue::new(offers(core));
    let namer = StoredValue::new_local(gruppe_namer(core));
    let role = RwSignal::new(offers.with_value(|o| o.iter().find(|(r, _)| *r == Role::Member).or(o.first()).map(|(r, _)| *r)).unwrap_or(Role::Member));
    let place = RwSignal::new(0usize);
    let places = Memo::new(move |_| {
        let r = role.get();
        offers.with_value(|o| o.iter().find(|(x, _)| *x == r).map(|(_, s)| s.clone()).unwrap_or_default())
    });
    let find = RwSignal::new(String::new());
    let label = RwSignal::new(String::new());
    let made = RwSignal::new(None::<Invite>);
    let (list, invites) = (RwSignal::new(Vec::<Person>::new()), RwSignal::new(Vec::<Invite>::new()));
    if let Ok(p) = core.people(PeopleAsk::List) {
        invites.set(p.invites);
    }
    let make = move |()| {
        let Some(scope) = places.with_untracked(|p| p.get(place.get_untracked()).cloned()) else { return };
        let before: Vec<String> = invites.with_untracked(|l| l.iter().map(|i| i.id.clone()).collect());
        ask(core, ui, list, invites, PeopleAsk::Invite { role: role.get_untracked(), scope, label: label.get_untracked().trim().to_string() }, "");
        made.set(invites.with_untracked(|l| l.iter().find(|i| !before.contains(&i.id) && !i.code.is_empty()).cloned()));
    };
    view! {
        {move || match made.get() {
            Some(inv) => {
                let (c1, c2) = (inv.code.clone(), inv.code.clone());
                let what = format!("{} · {}", words::role(inv.role), namer.with_value(|f| scope_words(&inv.scope, f)));
                view! {
                    <div class="stack invite-made">
                        <span class="label">{what}</span>
                        <p class="invite-code code-text" aria-label="Einladungscode">{display_code(&inv.code)}</p>
                        <div class="button-row">
                            <Button label="Link teilen" tone=Tone::Filled icon=IconName::Link on_click=move |()| hand_on(ui, &c1, true) />
                            <Button label="Code kopieren" tone=Tone::Tonal icon=IconName::Clipboard on_click=move |()| hand_on(ui, &c2, false) />
                        </div>
                        <Button label="Fertig" tone=Tone::Text on_click=move |()| ui.close() />
                    </div>
                }
                .into_any()
            }
            None => view! {
                <div class="stack">
                    <h3 class="list-heading">"Rolle"</h3>
                    <ul class="list" role="radiogroup" aria-label="Rolle">
                        {offers
                            .get_value()
                            .into_iter()
                            .map(|(r, _)| radio_row(words::role(r).to_string(), Some(words::role_does(r).to_string()), Signal::derive(move || role.get() == r), move || {
                                role.set(r);
                                place.set(0);
                            }))
                            .collect_view()}
                    </ul>
                    <Show when=move || places.with(|p| p.len() > 1)>
                        <h3 class="list-heading">"Für"</h3>
                        <Show when=move || places.with(|p| p.len() >= 8)>
                            <div class="searchbar small">
                                <Icon name=IconName::Search />
                                <input type="search" placeholder="Gruppe suchen" aria-label="Gruppe suchen" prop:value=move || find.get() on:input=move |e| find.set(event_target_value(&e)) />
                            </div>
                        </Show>
                        <ul class="list" role="radiogroup" aria-label="Für">
                            {move || places
                                .get()
                                .into_iter()
                                .enumerate()
                                .filter(|(_, s)| namer.with_value(|f| fits(&scope_words(s, f), &find.get())))
                                .map(|(n, s)| radio_row(namer.with_value(|f| scope_words(&s, f)), None, Signal::derive(move || place.get() == n), move || place.set(n)))
                                .collect_view()}
                        </ul>
                    </Show>
                    <TextField label="Name" value=label on_input=move |v| label.set(v) max=60u32 />
                    <Button label="Code erstellen" tone=Tone::Filled size=Size::M block=true icon=IconName::Plus on_click=make />
                </div>
            }
            .into_any(),
        }}
    }
}

/// Open the window to invite someone, over the team page.
pub fn open(ui: Ui) {
    ui.show(Place::Invite);
}
