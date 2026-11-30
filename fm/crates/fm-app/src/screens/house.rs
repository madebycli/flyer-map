//! The sheet of a house: its address, its status in three big buttons, and the notes on it (a flag in one tap, or a few words).
use crate::{
    app::{actions, state::Ui},
    core::Core,
    model::words,
    ui::*,
};
use fm_domain::{note::Flag, Action, GebietId, Key, NoteId, Notiz, Status};
use leptos::prelude::*;

use crate::screens::notes::flag_icon;

#[component]
pub fn HouseSheet(core: Core, ui: Ui, gebiet: GebietId, key: Key) -> impl IntoView {
    let (g, k) = (gebiet.clone(), key.clone());
    let status = Memo::new(move |_| core.read(|i| i.device.status(&g, &k)).unwrap_or(Status::Open));
    let g = gebiet.clone();
    let may = Memo::new(move |_| {
        core.read(|i| (i.device.may(Action::Mark, &g, crate::core::now()), i.device.may(Action::Annotate, &g, crate::core::now()))).unwrap_or((false, false))
    });
    let (g, k2) = (gebiet.clone(), key.clone());
    let notes = Memo::new(move |_| {
        core.read(|i| {
            i.device
                .sheet(&g)
                .map(|s| s.notes.values().filter(|n| n.key == k2 && !n.deleted && n.pin.is_none()).cloned().collect::<Vec<Notiz>>())
                .unwrap_or_default()
        })
        .unwrap_or_default()
    });
    let texts = move || notes.with(|n| n.iter().filter(|x| !x.text.is_empty()).cloned().collect::<Vec<Notiz>>());
    let text = RwSignal::new(String::new());
    let (g, k3) = (gebiet.clone(), key.clone());
    let save_note = move |flag: Option<Flag>, words_: String, id: Option<NoteId>, deleted: bool| match core.note(id, &g, &k3, flag, &words_, None, deleted) {
        Ok(_) => {
            if !deleted && flag.is_none() {
                text.set(String::new());
            }
        }
        Err(reason) => ui.say(format!("Geht nicht: {}", words::reason(&reason))),
    };
    let save_note = StoredValue::new(save_note);
    let (g, k4) = (gebiet.clone(), key.clone());
    let set = move |s: Status| actions::set_house(core, ui, &g, &k4, s);
    let set = StoredValue::new(set);
    let big = move |s: Status, label: &'static str, icon: IconName, tone: Tone| {
        view! {
            <Button
                label=label
                icon=icon
                tone=tone
                size=Size::M
                pressed=Signal::derive(move || status.get() == s)
                disabled=Signal::derive(move || !may.get().0)
                on_click=move |()| set.with_value(|f| f(s))
            />
        }
    };
    view! {
        <div class="stack">
            <p class="body muted">{move || format!("Jetzt: {}", words::status(status.get()))}</p>
            <ButtonGroup label="Status">
                {big(Status::Completed, "Erledigt", IconName::Check, Tone::Done)}
                {big(Status::Later, "Später", IconName::Later, Tone::Later)}
                {big(Status::NotDeliverable, "Geht nicht", IconName::Blocked, Tone::Nope)}
            </ButtonGroup>
            <Show when=move || !may.get().0>
                <Banner icon=IconName::Eye text="Nur ansehen: hier darfst du nichts markieren." kind=BannerKind::Quiet />
            </Show>
            <h3 class="title" hidden=move || !may.get().1 && notes.with(Vec::is_empty)>"Hinweise"</h3>
            // the hints as a list of switches (design manifest §2: no row of five chips); who may only look sees those given
            <ul class="list" aria-label="Hinweise" hidden=move || !may.get().1>
                {Flag::OFFERED
                    .into_iter()
                    .map(|flag| {
                        let on = Signal::derive(move || notes.with(|n| n.iter().any(|x| x.flag == Some(flag))));
                        view! {
                            <li>
                                <button
                                    type="button"
                                    class="list-item state pick-row"
                                    role="checkbox"
                                    aria-checked=move || on.get().to_string()
                                    on:click=move |_| {
                                        let old = notes.with_untracked(|n| n.iter().find(|x| x.flag == Some(flag)).map(|x| x.id.clone()));
                                        save_note.with_value(|f| match old {
                                            Some(id) => f(Some(flag), String::new(), Some(id), true),
                                            None => f(Some(flag), String::new(), None, false),
                                        })
                                    }
                                >
                                    <span class="check-box" aria-hidden="true"><Icon name=IconName::Check /></span>
                                    <span class="list-lead"><Icon name=flag_icon(flag) /></span>
                                    <span class="list-text"><span class="list-headline">{words::flag(flag)}</span></span>
                                </button>
                            </li>
                        }
                    })
                    .collect_view()}
            </ul>
            <Show when=move || !may.get().1>
                <ul class="list" aria-label="Hinweise">
                    {move || notes.get().into_iter().filter_map(|n| n.flag).map(|f| view! { <Row headline=words::flag(f) lead=Lead::Icon(flag_icon(f)) /> }).collect_view()}
                </ul>
            </Show>
            <ul class="list">
                <For each=texts key=|n| (n.id.clone(), n.rev.clone()) let:note>
                    {
                        let id = note.id.clone();
                        view! {
                            <Row headline=note.text.clone() support=note.flag.map(words::flag).unwrap_or("Notiz").to_string() lead=Lead::Icon(note.flag.map(flag_icon).unwrap_or(IconName::Message))>
                                <IconButton icon=IconName::Trash label="Notiz löschen" on_click=move |()| save_note.with_value(|f| f(None, String::new(), Some(id.clone()), true)) />
                            </Row>
                        }
                    }
                </For>
            </ul>
            <crate::screens::pins::Pins core=core ui=ui gebiet=gebiet.clone() key=key.clone() />
            <Show when=move || may.get().1>
                <TextField
                    label="Notiz"
                    value=text
                    on_input=move |v| text.set(v)
                    placeholder="z. B. Briefkasten im Hof"
                    max=500u32
                    on_enter=move |()| save_note.with_value(|f| f(None, text.get_untracked(), None, false))
                />
                <Button label="Notiz speichern" tone=Tone::Tonal icon=IconName::Send disabled=Signal::derive(move || text.with(|t| t.trim().is_empty())) on_click=move |()| save_note.with_value(|f| f(None, text.get_untracked(), None, false)) />
            </Show>
        </div>
    }
}
