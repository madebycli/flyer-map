//! Things that come over the content (style/21-sheet.css): the sheet (from below on a phone, at the side on a wide screen), the dialog,
//! the menu and the snackbar. All of them stay in the document and are shown by the class `open`, so they can move in and out.
use super::{
    button::{IconButton, Tone},
    icon::{Icon, IconName},
};
use leptos::{ev, prelude::*};
use wasm_bindgen::JsCast;

/// How far down (px) a sheet must be dragged to close.
const CLOSE_AFTER: f64 = 96.0;

/// Whether a drag that ended `dy` px below its start closes the sheet.
pub fn drag_closes(dy: f64) -> bool {
    dy > CLOSE_AFTER
}

/// The veil behind a sheet or dialog; a tap on it closes.
#[component]
pub fn Scrim(#[prop(into)] open: Signal<bool>, #[prop(into)] on_close: Callback<()>) -> impl IntoView {
    view! { <div class="scrim" class:open=move || open.get() on:click=move |_| on_close.run(())></div> }
}

/// A sheet. On a phone it rises from below and can be dragged down by its handle; with `side` it stands at the side from 900 px.
#[component]
pub fn Sheet(
    #[prop(into)] open: Signal<bool>,
    #[prop(into)] title: Signal<String>,
    #[prop(into)] on_close: Callback<()>,
    /// One level down: an arrow back to the sheet above.
    #[prop(optional, into)]
    on_back: Option<Callback<()>>,
    #[prop(optional)] side: bool,
    /// At the end edge instead of the start edge (only with `side`).
    #[prop(optional)]
    end: bool,
    /// Buttons that stay at the bottom while the body scrolls.
    #[prop(optional, into)]
    foot: Option<ViewFn>,
    /// Buttons between the title and the close button.
    #[prop(optional, into)]
    actions: Option<ViewFn>,
    children: Children,
) -> impl IntoView {
    let drag = RwSignal::new(None::<(f64, f64)>);
    let on_down = move |e: ev::PointerEvent| {
        drag.set(Some((f64::from(e.client_y()), 0.0)));
        if let Some(target) = e.current_target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) {
            let _ = target.set_pointer_capture(e.pointer_id());
        }
    };
    let on_move = move |e: ev::PointerEvent| {
        if let Some((y, _)) = drag.get_untracked() {
            drag.set(Some((y, (f64::from(e.client_y()) - y).max(0.0))));
        }
    };
    let on_up = move |_: ev::PointerEvent| {
        if let Some((_, dy)) = drag.get_untracked() {
            drag.set(None);
            if drag_closes(dy) {
                on_close.run(());
            }
        }
    };
    let class = format!("sheet{}{}", if side { " side" } else { "" }, if end { " end" } else { "" });
    view! {
        <section
            class=class
            class:open=move || open.get()
            class:dragging=move || drag.get().is_some()
            style=move || drag.get().map(|(_, dy)| format!("--drag:{dy}px"))
            aria-label=move || title.get()
            aria-hidden=move || (!open.get()).to_string()
            inert=move || !open.get()
        >
            <div class="sheet-handle" on:pointerdown=on_down on:pointermove=on_move on:pointerup=on_up on:pointercancel=move |_| drag.set(None)></div>
            <header class="sheet-head">
                {on_back.map(|back| view! { <IconButton icon=IconName::Back label="Zurück" on_click=back /> })}
                <h2>{move || title.get()}</h2>
                {actions.map(|a| a.run())}
                <IconButton icon=IconName::Close label="Schließen" tone=Tone::Tonal on_click=on_close />
            </header>
            <div class="sheet-body">{children()}</div>
            {foot.map(|f| view! { <footer class="sheet-foot">{f.run()}</footer> })}
        </section>
    }
}

/// A question that must be answered before anything else. Children are the buttons. It is put straight into the page (a portal), not where
/// it is written: a sheet moves with `transform`, and anything `position: fixed` inside it would be placed in the sheet instead of the middle
/// of the screen (and stick out of a side sheet on a wide screen).
#[component]
pub fn Dialog(
    #[prop(into)] open: Signal<bool>,
    #[prop(into)] title: Signal<String>,
    #[prop(optional, into)] text: Option<Signal<String>>,
    #[prop(into)] on_close: Callback<()>,
    /// What stands between the text and the buttons (a field).
    #[prop(optional, into)]
    body: Option<ViewFn>,
    children: Children,
) -> impl IntoView {
    let made = view! {
        <Scrim open=open on_close=on_close />
        <div
            class="dialog"
            class:open=move || open.get()
            role="alertdialog"
            aria-modal="true"
            aria-label=move || title.get()
            inert=move || !open.get()
            on:keydown=move |e: ev::KeyboardEvent| {
                if e.key() == "Escape" {
                    on_close.run(())
                }
            }
        >
            <h2>{move || title.get()}</h2>
            {text.map(|t| view! { <p>{move || t.get()}</p> })}
            {body.map(|b| b.run())}
            <div class="dialog-actions">{children()}</div>
        </div>
    }
    .into_any();
    let made = StoredValue::new_local(Some(made));
    view! { <leptos::portal::Portal>{move || made.try_update_value(Option::take).flatten()}</leptos::portal::Portal> }
}

/// One line of a [`Menu`].
#[derive(Clone)]
pub struct MenuItem {
    pub icon: IconName,
    pub label: &'static str,
    pub danger: bool,
    pub on_pick: Callback<()>,
}

impl MenuItem {
    pub fn new(icon: IconName, label: &'static str, on_pick: impl Into<Callback<()>>) -> MenuItem {
        MenuItem { icon, label, danger: false, on_pick: on_pick.into() }
    }

    pub fn danger(mut self) -> MenuItem {
        self.danger = true;
        self
    }
}

/// A short list that grows out of what opened it. Put it into an element with `position: relative`; `origin` is the corner it grows from
/// and hangs at (for example "top right").
#[component]
pub fn Menu(open: RwSignal<bool>, items: Vec<MenuItem>, #[prop(default = "top right")] origin: &'static str) -> impl IntoView {
    let place =
        origin.split_whitespace().map(|side| format!("{side}:0;")).collect::<String>().replace("top:0;", "top:100%;").replace("bottom:0;", "bottom:100%;");
    view! {
        <div class="menu-scrim" hidden=move || !open.get() on:click=move |_| open.set(false)></div>
        <div class="menu" class:open=move || open.get() role="menu" style=format!("--origin:{origin};{place}") inert=move || !open.get()>
            {items
                .into_iter()
                .map(|item| {
                    view! {
                        <button
                            type="button"
                            role="menuitem"
                            class=if item.danger { "menu-item state danger" } else { "menu-item state" }
                            on:click=move |_| {
                                open.set(false);
                                item.on_pick.run(())
                            }
                        >
                            <Icon name=item.icon />
                            <span>{item.label}</span>
                        </button>
                    }
                })
                .collect_view()}
        </div>
    }
}

/// What a snackbar says, and the one thing that can be done about it.
#[derive(Clone)]
pub struct Snack {
    pub text: String,
    pub action: Option<(&'static str, Callback<()>)>,
}

impl Snack {
    pub fn say(text: impl Into<String>) -> Snack {
        Snack { text: text.into(), action: None }
    }
}

/// One line about something that just happened. It leaves by itself after a while, or when it is closed.
#[component]
pub fn Snackbar(snack: RwSignal<Option<Snack>>) -> impl IntoView {
    // the last words stay while it moves out
    let shown = RwSignal::new(None::<Snack>);
    let turn = StoredValue::new(0u32);
    Effect::new(move |_| {
        if let Some(now) = snack.get() {
            let long = now.action.is_some();
            shown.set(Some(now));
            turn.update_value(|t| *t += 1);
            let mine = turn.get_value();
            set_timeout(
                move || {
                    // the screen may have moved on meanwhile (and taken this bar with it): then there is nothing to close
                    if turn.try_get_value() == Some(mine) {
                        snack.try_set(None);
                    }
                },
                std::time::Duration::from_millis(if long { 7000 } else { 4000 }),
            );
        }
    });
    view! {
        <div class="snackbar" class:open=move || snack.get().is_some() role="status" aria-live="polite">
            <span class="grow">{move || shown.get().map(|s| s.text)}</span>
            {move || {
                shown
                    .get()
                    .and_then(|s| s.action)
                    .map(|(label, run)| {
                        view! {
                            <button
                                type="button"
                                class="btn state text"
                                on:click=move |_| {
                                    snack.set(None);
                                    run.run(())
                                }
                            >
                                {label}
                            </button>
                        }
                    })
            }}
            <IconButton icon=IconName::Close label="Schließen" on_click=move |()| snack.set(None) />
        </div>
    }
}

/// A quiet word about something that went well: a small light bubble that leaves by itself after a moment. Nothing to close, nothing to
/// press; what went wrong is a [`Snackbar`].
#[component]
pub fn Note(noted: RwSignal<Option<(u32, String)>>) -> impl IntoView {
    let shown = RwSignal::new(String::new());
    let open = RwSignal::new(false);
    Effect::new(move |_| {
        let Some((seq, text)) = noted.get() else { return };
        // no words: taken back, gone at once
        if text.is_empty() {
            open.set(false);
            return;
        }
        shown.set(text);
        open.set(true);
        set_timeout(
            move || {
                if noted.try_with_untracked(|n| n.as_ref().map(|n| n.0)) == Some(Some(seq)) {
                    open.try_set(false);
                }
            },
            std::time::Duration::from_millis(2600),
        );
    });
    view! { <div class="note" class:open=move || open.get() role="status" aria-live="polite">{move || shown.get()}</div> }
}

#[cfg(test)]
mod tests {
    use super::drag_closes;

    #[test]
    fn a_short_pull_does_not_close_a_sheet() {
        assert!(!drag_closes(0.0));
        assert!(!drag_closes(96.0));
        assert!(drag_closes(97.0));
    }
}
