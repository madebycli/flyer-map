//! Sonder-Marker (Plan 064 P8, as v5): something to fetch at a house, with a title, a hint and how it stands (open, collected, again,
//! not there). It rides on a note of the house and never counts as progress. Set in a window; a tap on one opens its window: its status as a
//! list, and delete.
use crate::{app::state::Ui, core::Core, map::layers::pin_color, model::words, ui::*};
use fm_domain::{
    note::{Pin, PinStatus},
    Action, GebietId, Key, NoteId, Notiz,
};
use leptos::prelude::*;

/// "Altpapier" over "Offen · Hinterhof".
pub fn pin_support(note: &Notiz) -> String {
    let status = note.pin.as_ref().map_or("", |p| p.status.label());
    if note.text.is_empty() {
        status.to_string()
    } else {
        format!("{status} · {}", note.text)
    }
}

#[component]
pub fn Pins(core: Core, ui: Ui, gebiet: GebietId, key: Key) -> impl IntoView {
    let (g, k) = (StoredValue::new(gebiet), StoredValue::new(key));
    let may = Memo::new(move |_| core.read(|i| i.device.may(Action::Annotate, &g.get_value(), crate::core::now())).unwrap_or(false));
    let pins = Memo::new(move |_| {
        core.read(|i| {
            i.device
                .sheet(&g.get_value())
                .map(|s| s.notes.values().filter(|n| n.key == k.get_value() && !n.deleted && n.pin.is_some()).cloned().collect::<Vec<Notiz>>())
        })
        .flatten()
        .unwrap_or_default()
    });
    let (adding, title, hint) = (RwSignal::new(false), RwSignal::new(String::new()), RwSignal::new(String::new()));
    let open: RwSignal<Option<NoteId>> = RwSignal::new(None);
    let shown = Memo::new(move |_| open.get().and_then(|id| pins.with(|p| p.iter().find(|n| n.id == id).cloned())));
    let save = move |id: Option<NoteId>, pin: Pin, text: String, deleted: bool| match core.note(
        id,
        &g.get_value(),
        &k.get_value(),
        None,
        &text,
        Some(&pin),
        deleted,
    ) {
        Ok(_) => true,
        Err(r) => {
            ui.say(format!("Geht nicht: {}", words::reason(&r)));
            false
        }
    };
    let add = move || {
        let pin = Pin { title: title.get_untracked(), status: PinStatus::Open };
        if save(None, pin, hint.get_untracked(), false) {
            adding.set(false);
            ui.note("Sonder-Marker gesetzt");
        }
    };
    let set = move |status: PinStatus| {
        if let Some(n) = shown.get_untracked() {
            let pin = Pin { status, ..n.pin.clone().unwrap_or(Pin { title: String::new(), status }) };
            save(Some(n.id.clone()), pin, n.text.clone(), false);
        }
    };
    let delete = move || {
        if let Some(n) = shown.get_untracked() {
            if save(Some(n.id.clone()), n.pin.clone().unwrap_or(Pin { title: String::new(), status: PinStatus::Open }), String::new(), true) {
                open.set(None);
            }
        }
    };
    view! {
        <h3 class="list-heading" hidden=move || !may.get() && pins.with(Vec::is_empty)>"Sonder-Marker"</h3>
        <ul class="list" aria-label="Sonder-Marker">
            {move || pins
                .get()
                .into_iter()
                .map(|n| {
                    let id = n.id.clone();
                    let title = n.pin.as_ref().map(|p| p.title.clone()).unwrap_or_default();
                    view! { <Row headline=title support=pin_support(&n) lead=Lead::Icon(IconName::MapPin) on_click=move |()| open.set(Some(id.clone())) /> }
                })
                .collect_view()}
            <Show when=move || may.get()>
                <Row headline="Sonder-Marker setzen" lead=Lead::Icon(IconName::Plus) on_click=move |()| {
                    title.set(String::new());
                    hint.set(String::new());
                    adding.set(true);
                } />
            </Show>
        </ul>
        <Dialog
            open=adding
            title="Sonder-Marker"
            on_close=move |()| adding.set(false)
            body=move || view! {
                <TextField label="Titel" value=title on_input=move |v| title.set(v) max=160u32 on_enter=move |()| add() />
                <TextField label="Hinweis" value=hint on_input=move |v| hint.set(v) max=500u32 on_enter=move |()| add() />
            }
        >
            <Button label="Abbrechen" tone=Tone::Text on_click=move |()| adding.set(false) />
            <Button label="Setzen" tone=Tone::Filled disabled=Signal::derive(move || title.with(|t| t.trim().is_empty())) on_click=move |()| add() />
        </Dialog>
        <Dialog
            open=Signal::derive(move || shown.with(Option::is_some))
            title=Signal::derive(move || shown.with(|n| n.as_ref().and_then(|n| n.pin.as_ref()).map(|p| p.title.clone()).unwrap_or_default()))
            on_close=move |()| open.set(None)
            body=move || view! {
                <Show when=move || shown.with(|n| n.as_ref().is_some_and(|n| !n.text.is_empty()))>
                    <p class="body">{move || shown.with(|n| n.as_ref().map(|n| n.text.clone()).unwrap_or_default())}</p>
                </Show>
                <ul class="list dialog-list" role="radiogroup" aria-label="Status">
                    {PinStatus::ALL
                        .into_iter()
                        .map(|s| {
                            let on = move || shown.with(|n| n.as_ref().and_then(|n| n.pin.as_ref()).is_some_and(|p| p.status == s));
                            view! {
                                <li>
                                    <button type="button" class="list-item state pick-row" role="radio" aria-checked=move || on().to_string() disabled=move || !may.get() on:click=move |_| set(s)>
                                        <span class="radio-dot" aria-hidden="true"></span>
                                        <span class="swatch" style=format!("background:{}", pin_color(s))></span>
                                        <span class="list-text"><span class="list-headline">{s.label()}</span></span>
                                    </button>
                                </li>
                            }
                        })
                        .collect_view()}
                </ul>
            }
        >
            <Show when=move || may.get()>
                <Button label="Löschen" tone=Tone::Danger on_click=move |()| delete() />
            </Show>
            <Button label="Fertig" tone=Tone::Filled on_click=move |()| open.set(None) />
        </Dialog>
    }
}
