//! The page of a Lauf (Plan 064 P6, U12): which Gebiet, since when and how long, how many houses and people, who set how many. Who may
//! run it changes how many are counted and who may join, hands on a link to join (an invitation as a member of this Gebiet), and ends it.
//! Every offer is a hint from the rights; what happens is the server's to decide.
use crate::{
    app::{
        actions,
        state::{Place, Ui},
    },
    core::Core,
    model::{lauf, overview, words},
    screens::gebiet::act,
    ui::*,
};
use fm_domain::{Action, Body, GebietId, Join, LaufId, LaufStatus};
use fm_protocol::PeopleAsk;
use fm_rights::{may_grant, Role, Scope};
use leptos::prelude::*;

#[derive(Clone, PartialEq)]
struct Seen {
    gebiet: GebietId,
    name: String,
    active: bool,
    when: String,
    houses: u32,
    persons: u16,
    online: usize,
    join: Join,
    who: Vec<(String, u32)>,
    /// The marks of the Gebiet are on the device (else who did how much is not known yet).
    held: bool,
    may_run: bool,
    may_join: bool,
    may_link: bool,
    /// Ended within a day, nothing else runs in its Gebiet, and the person may start one: it can be gone on with (D1).
    may_resume: bool,
    working_here: bool,
}

fn seen(core: Core, ui: Ui, id: &LaufId) -> Option<Seen> {
    core.rev.track();
    let working = ui.working.get();
    let names: Vec<(String, String)> = core.people(PeopleAsk::List).map(|p| p.people.into_iter().map(|x| (x.principal, x.name)).collect()).unwrap_or_default();
    core.read(|i| {
        let world = i.device.world();
        let l = world.laeufe.get(id)?;
        let g = world.gebiet(&l.gebiet)?;
        let now = crate::core::now();
        let offset = -(js_sys::Date::new_0().get_timezone_offset() as i64);
        let active = l.status == LaufStatus::Active;
        let end = l.ended_at.unwrap_or(now);
        let when = match l.ended_at {
            Some(e) => format!("{} bis {} · {}", overview::clock(l.started_at, offset), overview::clock(e, offset), lauf::duration(l.started_at, end)),
            None => format!("seit {} · {}", overview::clock(l.started_at, offset), lauf::duration(l.started_at, end)),
        };
        let me = i.device.me().principal.clone();
        let sheet = i.device.sheet(&l.gebiet);
        let held = sheet.is_some();
        let who = sheet
            .map(|s| lauf::who_did(&s, l, now))
            .unwrap_or_default()
            .into_iter()
            .map(|(p, n)| {
                let name = if p == me {
                    "Du".to_string()
                } else {
                    names.iter().find(|(q, _)| *q == p).map_or_else(|| "Jemand aus dem Team".to_string(), |(_, n)| n.clone())
                };
                (name, n)
            })
            .collect();
        let frame = i.device.aktion();
        let scope = Scope::Gebiet { org: frame.org.clone(), aktion: frame.aktion.clone(), gebiet: l.gebiet.clone() };
        Some(Seen {
            gebiet: l.gebiet.clone(),
            name: g.name.clone(),
            active,
            when,
            houses: l.houses,
            persons: l.persons,
            online: i.device.online().iter().filter(|o| o.lauf.as_ref() == Some(id)).count(),
            join: l.join,
            who,
            held,
            may_run: active && i.device.may(Action::StartRun, &l.gebiet, now),
            may_join: active && i.device.may_join(id, now),
            may_resume: !active
                && i.device.may(Action::StartRun, &l.gebiet, now)
                && overview::running_in(world, &l.gebiet).is_none()
                && overview::resumable(world, &l.gebiet, now).is_some_and(|r| &r.id == id),
            may_link: active && may_grant(&i.device.me().access, now, Role::Member, &scope).is_allowed(),
            working_here: working.as_ref() == Some(&l.gebiet),
        })
    })
    .flatten()
}

/// A link to join: an invitation as a member of this Gebiet (helpers only collect, `fm_rights::Role::works_in`), handed on by the share
/// sheet (or copied).
fn share_link(core: Core, ui: Ui, gebiet: &GebietId, name: String) {
    let Some(scope) = core.peek(|i| {
        let frame = i.device.aktion();
        Scope::Gebiet { org: frame.org.clone(), aktion: frame.aktion.clone(), gebiet: gebiet.clone() }
    }) else {
        return;
    };
    let before: Vec<String> = core.people(PeopleAsk::List).map(|p| p.invites.into_iter().map(|i| i.id).collect()).unwrap_or_default();
    match core.people(PeopleAsk::Invite { role: Role::Member, scope, label: "Link zum Lauf".into() }) {
        // the new invitation is the one that was not there before (the try-out answers at once; a real Aktion a moment later, see `follow`)
        Ok(p) => match p.invites.into_iter().find(|i| !before.contains(&i.id) && !i.code.is_empty()) {
            Some(inv) => {
                let url = crate::platform::join_link(&fm_protocol::display_code(&inv.code));
                crate::platform::share(url, format!("Mitmachen in {name}"), move |how| match how.as_str() {
                    "copied" => ui.note("Link kopiert"),
                    "shared" => {}
                    _ => ui.say("Der Link ließ sich nicht teilen."),
                });
            }
            None => ui.note("Link wird erstellt …"),
        },
        Err(r) => ui.say(format!("Geht nicht: {}", words::reason(&r))),
    }
}

#[component]
pub fn LaufSheet(core: Core, ui: Ui, lauf: LaufId) -> impl IntoView {
    let id = lauf.clone();
    let info = Memo::new(move |_| seen(core, ui, &id));
    // who did how much is in the marks of the Gebiet: the page holds them while it is open (unless the person works there anyway)
    let gebiet = core.peek(|i| i.device.world().laeufe.get(&lauf).map(|l| l.gebiet.clone())).flatten();
    if let Some(g) = gebiet {
        let held = core.peek(|i| i.device.opened().contains(&g)).unwrap_or(false);
        if !held {
            core.open(&g);
            on_cleanup(move || {
                if ui.working.get_untracked().as_ref() != Some(&g) {
                    core.close(&g);
                }
            });
        }
    }
    let ending = RwSignal::new(false);
    let lauf_id = StoredValue::new(lauf.clone());
    let id = lauf.clone();
    view! {
        {move || {
            let Some(s) = info.get() else {
                return view! { <Empty icon=IconName::Flag title="Nicht mehr da" text="Diesen Lauf gibt es nicht mehr, oder du siehst ihn nicht." /> }.into_any();
            };
            let id = id.clone();
            let (g1, g2, g3) = (s.gebiet.clone(), s.gebiet.clone(), s.gebiet.clone());
            let (i1, i2, i3) = (id.clone(), id.clone(), id.clone());
            let persons = s.persons;
            let name = s.name.clone();
            view! {
                <div class="stack lauf-sheet">
                    <div class="row">
                        {s.active.then(|| view! { <span class="live-dot" aria-hidden="true"></span> })}
                        <p class="body muted grow">{format!("{} · {}", s.name, s.when)}</p>
                    </div>
                    <div class="stats" role="list">
                        <div class="stat" role="listitem"><span class="stat-n">{s.houses}</span><span class="stat-l">"Häuser"</span></div>
                        <div class="stat" role="listitem"><span class="stat-n">{s.persons}</span><span class="stat-l">"Personen"</span></div>
                        <div class="stat" role="listitem"><span class="stat-n">{s.online}</span><span class="stat-l">"gerade online"</span></div>
                    </div>
                    <h3 class="list-heading">"Wer hat wie viel"</h3>
                    {if !s.held {
                        view! { <div class="row"><Loading size=LoadingSize::Small /><span class="body muted">"Wird geladen …"</span></div> }.into_any()
                    } else if s.who.is_empty() {
                        view! { <p class="body muted">"In diesem Lauf ist noch nichts markiert."</p> }.into_any()
                    } else {
                        view! {
                            <ul class="list" aria-label="Wer hat wie viel">
                                {s.who.iter().map(|(who, n)| view! {
                                    <li class="list-item">
                                        <Avatar name=who.clone() />
                                        <span class="list-text"><span class="list-headline">{who.clone()}</span></span>
                                        <span class="list-trail tabular">{words::houses(*n)}</span>
                                    </li>
                                }).collect_view()}
                            </ul>
                        }
                        .into_any()
                    }}
                    <Show when=move || s.may_run>
                        <div class="row">
                            <span class="label grow">"Personen gezählt"</span>
                            <IconButton icon=IconName::Minus label="Eine Person weniger" tone=Tone::Tonal disabled=persons <= 1 on_click={
                                let id = i1.clone();
                                move |()| act(core, ui, Body::RunUpdate { id: id.clone(), persons: Some(persons - 1), join: None }, "")
                            } />
                            <span class="title tabular">{persons}</span>
                            <IconButton icon=IconName::Plus label="Eine Person mehr" tone=Tone::Tonal on_click={
                                let id = i2.clone();
                                move |()| act(core, ui, Body::RunUpdate { id: id.clone(), persons: Some(persons + 1), join: None }, "")
                            } />
                        </div>
                        <Choice
                            label="Wer darf mitmachen"
                            tonal=true
                            options=vec![(Join::Team, "Die Gruppe", Some(IconName::Users)), (Join::Closed, "Nur ich", Some(IconName::Lock)), (Join::Link, "Mit Link", Some(IconName::Link))]
                            value=Signal::derive(move || s.join)
                            on_change={
                                let id = i3.clone();
                                move |j| act(core, ui, Body::RunUpdate { id: id.clone(), persons: None, join: Some(j) }, "")
                            }
                        />
                    </Show>
                    <div class="stack">
                        <Show when=move || s.may_resume>
                            <Button label="Fortsetzen" tone=Tone::Filled size=Size::M block=true icon=IconName::Repeat on_click=move |()| act(core, ui, Body::RunResume { id: lauf_id.get_value() }, "Lauf geht weiter") />
                        </Show>
                        <Show when=move || s.may_join && !s.working_here>
                            <Button label="Mitmachen" tone=Tone::Filled size=Size::M block=true icon=IconName::Tap on_click={
                                let (g, id) = (g1.clone(), id.clone());
                                move |()| {
                                    ui.close();
                                    actions::work_in(core, ui, &g);
                                    core.join_lauf(Some(id.clone()));
                                }
                            } />
                        </Show>
                        <ButtonGroup>
                            <Button label="Auf der Karte" tone=Tone::Tonal icon=IconName::MapPin on_click={
                                let g = g2.clone();
                                move |()| {
                                    actions::show_gebiet(core, ui, &g);
                                    ui.show(Place::Gebiet(g.clone()));
                                }
                            } />
                            <Show when=move || s.may_link && s.join == Join::Link>
                                <Button label="Link teilen" tone=Tone::Tonal icon=IconName::Link on_click={
                                    let (g, name) = (g3.clone(), name.clone());
                                    move |()| share_link(core, ui, &g, name.clone())
                                } />
                            </Show>
                            <Show when=move || s.may_run>
                                <Button label="Lauf beenden" tone=Tone::Danger on_click=move |()| ending.set(true) />
                            </Show>
                        </ButtonGroup>
                    </div>
                </div>
            }
            .into_any()
        }}
        // outside the part that is drawn anew with every mark (it would close)
        <Dialog open=ending title="Lauf beenden?" text="Danach zählt nichts mehr zu diesem Lauf. Die Markierungen bleiben." on_close=move |()| ending.set(false)>
            <Button label="Abbrechen" tone=Tone::Text on_click=move |()| ending.set(false) />
            <Button label="Beenden" tone=Tone::Danger on_click=move |()| {
                ending.set(false);
                act(core, ui, Body::RunEnd { id: lauf_id.get_value() }, "Lauf beendet");
            } />
        </Dialog>
    }
}
