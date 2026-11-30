//! The notes of a Gebiet (Plan 064 P8, as v5): every hint, note and Sonder-Marker in it as one list, newest first, filtered by kind; a tap
//! shows the house.
//! "Nochmal" is a task: ticked off, it is gone. A note on the whole Gebiet is written here. The marks and notes of the Gebiet are fetched
//! while the window is open (like the page of a Lauf).
use crate::{
    app::state::{Place, Ui},
    core::Core,
    model::{overview, words},
    ui::*,
};
use fm_domain::{note::Flag, Action, EntityKind, GebietId, Key, Notiz};
use leptos::prelude::*;

pub fn flag_icon(flag: Flag) -> IconName {
    match flag {
        Flag::Locked => IconName::Lock,
        Flag::Nope => IconName::NoAds,
        Flag::Full => IconName::Mailbox,
        Flag::Again => IconName::Repeat,
        Flag::Info => IconName::Info,
        Flag::Dog => IconName::Paw,
        Flag::Danger => IconName::Warning,
    }
}

/// The key of a note on the whole Gebiet.
pub fn gebiet_key(g: &GebietId) -> Key {
    Key::new(format!("a:{}", g.as_str()))
}

/// The kind of a note as the filter names it.
fn kind_of(n: &Notiz) -> &'static str {
    if n.pin.is_some() {
        "pin"
    } else {
        n.flag.map_or("notiz", |f| f.as_str())
    }
}

/// Where a note sits, in words: the address of its house, the name of its street, or the Gebiet.
fn place_of(core: Core, g: &GebietId, key: &Key) -> String {
    let ground = core.ground(g);
    match key.kind() {
        Some(EntityKind::House) => {
            ground.and_then(|gr| gr.field.houses.iter().find(|h| &h.key == key).map(|h| gr.field.address(h))).unwrap_or_else(|| "Haus".into())
        }
        Some(EntityKind::Segment) => {
            ground.and_then(|gr| gr.field.streets.iter().find(|s| &s.key == key).map(|s| s.name.clone())).unwrap_or_else(|| "Straße".into())
        }
        _ => "ganzes Gebiet".into(),
    }
}

#[component]
pub fn NotesSheet(core: Core, ui: Ui, gebiet: GebietId) -> impl IntoView {
    // the marks and notes of the Gebiet while the window is open (unless the person works there anyway)
    let held = core.peek(|i| i.device.opened().contains(&gebiet)).unwrap_or(false);
    if !held {
        core.open(&gebiet);
        let g = gebiet.clone();
        on_cleanup(move || {
            if ui.working.get_untracked().as_ref() != Some(&g) {
                core.close(&g);
            }
        });
    }
    let g = StoredValue::new(gebiet);
    let kind = RwSignal::new(String::new());
    let text = RwSignal::new(String::new());
    let me = core.peek(|i| i.device.me().principal.clone()).unwrap_or_default();
    let may = Memo::new(move |_| core.read(|i| i.device.may(Action::Annotate, &g.get_value(), crate::core::now())).unwrap_or(false));
    let notes = Memo::new(move |_| {
        let mut v: Vec<Notiz> =
            core.read(|i| i.device.sheet(&g.get_value()).map(|s| s.notes.values().filter(|n| !n.deleted).cloned().collect())).flatten().unwrap_or_default();
        v.sort_by(|a, b| b.rev.cmp(&a.rev));
        v
    });
    let loaded = Memo::new(move |_| core.read(|i| i.device.sheet(&g.get_value()).is_some()).unwrap_or(false));
    let shown = move || {
        let k = kind.get();
        notes.get().into_iter().filter(|n| k.is_empty() || kind_of(n) == k).collect::<Vec<_>>()
    };
    let write = move || {
        let t = text.get_untracked();
        if t.trim().is_empty() {
            return;
        }
        match core.note(None, &g.get_value(), &gebiet_key(&g.get_value()), None, t.trim(), None, false) {
            Ok(_) => text.set(String::new()),
            Err(r) => ui.say(format!("Geht nicht: {}", words::reason(&r))),
        }
    };
    let offset = -(js_sys::Date::new_0().get_timezone_offset() as i64);
    view! {
        <div class="stack notes-sheet">
            <label class="select-field">
                <span class="label">"Art"</span>
                <select aria-label="Art" on:change=move |e| kind.set(event_target_value(&e))>
                    <option value="">"Alle"</option>
                    {Flag::OFFERED.into_iter().map(|f| view! { <option value=f.as_str()>{words::flag(f)}</option> }).collect_view()}
                    <option value="notiz">"Notiz"</option>
                    <option value="pin">"Sonder-Marker"</option>
                </select>
            </label>
            {move || {
                if !loaded.get() {
                    return view! { <div class="row"><Loading size=LoadingSize::Small /><span class="body muted">"Wird geladen …"</span></div> }.into_any();
                }
                let list = shown();
                if list.is_empty() {
                    return view! { <p class="body muted">"Keine Hinweise"</p> }.into_any();
                }
                view! {
                    <ul class="list" aria-label="Hinweise">
                        {list
                            .into_iter()
                            .map(|n| {
                                let gid = g.get_value();
                                let place = place_of(core, &gid, &n.key);
                                let headline = match &n.pin {
                                    Some(pin) => pin.title.clone(),
                                    None if n.text.is_empty() => n.flag.map_or("Notiz", words::flag).to_string(),
                                    None => n.text.clone(),
                                };
                                let place = match &n.pin {
                                    Some(pin) => format!("{} · {place}", pin.status.label()),
                                    None => place,
                                };
                                let when = n.rev.decode().map(|c| format!(" · {}", overview::clock(c.wall, offset))).unwrap_or_default();
                                let who = if n.by == me { " · du" } else { "" };
                                let support = format!("{place}{when}{who}");
                                let key = n.key.clone();
                                let task = n.flag == Some(Flag::Again);
                                let (id, flag) = (n.id.clone(), n.flag);
                                view! {
                                    <li class="list-item two">
                                        <span class="list-lead"><Icon name=if n.pin.is_some() { IconName::MapPin } else { n.flag.map_or(IconName::Message, flag_icon) } /></span>
                                        <button type="button" class="list-text state note-open" on:click=move |_| {
                                            if key.kind() == Some(EntityKind::House) {
                                                ui.selected.set(Some(key.clone()));
                                                ui.show(Place::House(gid.clone(), key.clone()));
                                            }
                                        }>
                                            <span class="list-headline">{headline}</span>
                                            <span class="list-support">{support}</span>
                                        </button>
                                        {(task && may.get_untracked()).then(|| view! {
                                            <IconButton icon=IconName::Check label="Erledigt" on_click=move |()| {
                                                let _ = core.note(Some(id.clone()), &g.get_value(), &n.key, flag, "", None, true);
                                            } />
                                        })}
                                    </li>
                                }
                            })
                            .collect_view()}
                    </ul>
                }
                .into_any()
            }}
            <Show when=move || may.get()>
                <TextField label="Notiz zum Gebiet" value=text on_input=move |v| text.set(v) max=500u32 on_enter=move |()| write() />
                <Button label="Speichern" tone=Tone::Tonal icon=IconName::Send disabled=Signal::derive(move || text.with(|t| t.trim().is_empty())) on_click=move |()| write() />
            </Show>
        </div>
    }
}
