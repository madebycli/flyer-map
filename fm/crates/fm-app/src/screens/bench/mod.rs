//! The bench: the one bar while working on the map. Folded it is a small pill (how far, the status, the tool, a step back, done) and the
//! map keeps the screen. The status or the tool unfold it into one row of choices, in place, and it folds back as soon as one is taken.
//! A finger can also press the status or the tool, slide onto a choice and let go: one gesture instead of two taps. While a finger works
//! on the map the bench steps out of the way.
mod draw;
mod options;
mod pick;
mod walk;

use crate::{
    app::{
        actions,
        state::{Picker, Tool, Ui},
    },
    core::Core,
    model::words,
    ui::*,
};
pub use draw::DrawBench;
use fm_domain::{Action, Status};
use leptos::prelude::*;
use pick::{pick_code, take, trigger, Pick, Slide};

pub const TOOLS: [Tool; 5] = [Tool::Tap, Tool::Brush, Tool::Walk, Tool::Lasso, Tool::Look];
/// What the tools set; "Offen" takes a mark back (a house marked by mistake).
pub const PAINTS: [Status; 4] = [Status::Completed, Status::Later, Status::NotDeliverable, Status::Open];

pub fn tool_icon(tool: Tool) -> IconName {
    match tool {
        Tool::Look => IconName::Eye,
        Tool::Tap => IconName::Tap,
        Tool::Brush => IconName::Brush,
        Tool::Walk => IconName::Route,
        Tool::Lasso => IconName::Lasso,
    }
}

pub fn tool_name(tool: Tool) -> &'static str {
    match tool {
        Tool::Look => "Ansehen",
        Tool::Tap => "Tippen",
        Tool::Brush => "Wischen",
        Tool::Walk => "Strecke",
        Tool::Lasso => "Lasso",
    }
}

/// The key that chooses a tool on a keyboard.
pub fn tool_key(tool: Tool) -> &'static str {
    match tool {
        Tool::Look => "A",
        Tool::Tap => "T",
        Tool::Brush => "W",
        Tool::Walk => "S",
        Tool::Lasso => "L",
    }
}

pub fn status_icon(status: Status) -> IconName {
    match status {
        Status::Completed => IconName::Check,
        Status::Later => IconName::Later,
        Status::NotDeliverable => IconName::Blocked,
        Status::Open => IconName::Open,
    }
}

/// The colour family of a status (the classes `done`, `later`, `nope`).
pub fn status_class(status: Status) -> &'static str {
    match status {
        Status::Completed => "done",
        Status::Later => "later",
        Status::NotDeliverable => "nope",
        Status::Open => "open",
    }
}

pub(crate) fn status_key(status: Status) -> &'static str {
    match status {
        Status::Completed => "1",
        Status::Later => "2",
        Status::NotDeliverable => "3",
        Status::Open => "4",
    }
}

#[component]
pub fn Bench(core: Core, ui: Ui) -> impl IntoView {
    let may_mark = Signal::derive(move || {
        let g = ui.working.get();
        core.read(|i| g.as_ref().is_some_and(|g| i.device.may(Action::Mark, g, crate::core::now()))).unwrap_or(false)
    });
    let name = Memo::new(move |_| {
        let g = ui.working.get();
        core.read(|i| g.as_ref().and_then(|g| i.device.world().gebiet(g).map(|x| x.name.clone()))).flatten().unwrap_or_default()
    });
    let progress = Memo::new(move |_| {
        let Some(g) = ui.working.get() else { return 0 };
        let houses = core.ground(&g).map_or(0, |gr| gr.field.houses.len() as u32);
        core.read(|i| crate::model::overview::Progress::of(&i.device.tally(&g), houses).percent()).unwrap_or(0)
    });
    let slide = StoredValue::new(None::<Slide>);
    let hover = RwSignal::new(None::<String>);
    let open = move |p: Option<Picker>| move || ui.picker.get() == p;
    let inert = move |p: Option<Picker>| move || (ui.picker.get() != p).then_some("");
    let desktop = move || ui.form.get_untracked() == crate::app::state::Form::Desktop;

    let option = move |pick: Pick| {
        let code = pick_code(pick);
        let (icon, label, class, hint) = match pick {
            Pick::Paint(s) => (status_icon(s), words::status(s), format!("state bench-opt {}", status_class(s)), status_key(s)),
            Pick::Tool(t) => (tool_icon(t), tool_name(t), "state bench-opt tool".to_string(), tool_key(t)),
        };
        let chosen = move || match pick {
            Pick::Paint(s) => ui.paint.get() == s,
            Pick::Tool(t) => ui.tool.get() == t,
        };
        let c2 = code.clone();
        view! {
            <button
                type="button"
                class=class
                data-pick=code
                class:hover=move || hover.get().as_deref() == Some(c2.as_str())
                role="radio"
                aria-checked=move || chosen().to_string()
                title=move || if desktop() { format!("{label} ({hint})") } else { label.to_string() }
                on:click=move |_| take(ui, pick)
            >
                <Icon name=icon />
                <span>{label}</span>
            </button>
        }
    };

    view! {
        <div class="bench-dock">
            // outside the bench: it is seen even while the bench has stepped away
            <Flash ui=ui />
            <walk::WalkPill core=core ui=ui />
            <options::ToolOptions ui=ui />
            <div
                class="bench"
                class:away=move || ui.gesture.get() && ui.picker.get().is_none()
                class:unfolded=move || ui.picker.get().is_some()
                role="toolbar"
                aria-label="Markieren"
            >
                <div class="fold" class:open=open(None) inert=inert(None)>
                    <div class="fold-in">
                        <button
                            type="button"
                            class="state bench-btn bench-ring"
                            aria-label=move || format!("{}, {} % erledigt", name.get(), progress.get())
                            title=move || name.get()
                            on:click=move |_| {
                                if let Some(g) = ui.working.get_untracked() {
                                    ui.show(crate::app::state::Place::Gebiet(g));
                                }
                            }
                        >
                            <Ring value=progress meter=Meter::Done />
                        </button>
                        <Show when=move || may_mark.get()>
                            <button
                                type="button"
                                class=move || format!("state bench-btn bench-paint {}", status_class(ui.paint.get()))
                                aria-label=move || format!("Status: {}", words::status(ui.paint.get()))
                                aria-haspopup="true"
                                aria-expanded=move || (ui.picker.get() == Some(Picker::Status)).to_string()
                                title=move || words::status(ui.paint.get())
                                {..trigger(ui, Picker::Status, slide, hover)}
                            >
                                <Icon name=Signal::derive(move || status_icon(ui.paint.get())) />
                            </button>
                            <button
                                type="button"
                                class="state bench-btn bench-tool"
                                class:armed=move || ui.walk.with(|w| !w.is_empty())
                                aria-label=move || format!("Werkzeug: {}", tool_name(ui.tool.get()))
                                aria-haspopup="true"
                                aria-expanded=move || (ui.picker.get() == Some(Picker::Tool)).to_string()
                                title=move || tool_name(ui.tool.get())
                                {..trigger(ui, Picker::Tool, slide, hover)}
                            >
                                <Icon name=Signal::derive(move || tool_icon(ui.tool.get())) />
                            </button>
                            <button
                                type="button"
                                class="state bench-btn"
                                aria-label="Zurück"
                                title=move || if desktop() { "Zurück (Strg+Z)" } else { "Zurück" }
                                disabled=move || ui.undo.with(Vec::is_empty)
                                on:click=move |_| actions::undo(core, ui)
                            >
                                <Icon name=IconName::Undo />
                            </button>
                        </Show>
                        <button type="button" class="state bench-btn" aria-label="Fertig" title="Fertig" on:click=move |_| actions::stop_working(core, ui)>
                            <Icon name=IconName::Exit />
                        </button>
                    </div>
                </div>
                <Show when=move || may_mark.get()>
                    <div class="fold" class:open=open(Some(Picker::Status)) inert=inert(Some(Picker::Status))>
                        <div class="fold-in" role="radiogroup" aria-label="Status">
                            {PAINTS.map(|s| option(Pick::Paint(s))).collect_view()}
                        </div>
                    </div>
                    <div class="fold" class:open=open(Some(Picker::Tool)) inert=inert(Some(Picker::Tool))>
                        <div class="fold-in" role="radiogroup" aria-label="Werkzeug">
                            {TOOLS.map(|t| option(Pick::Tool(t))).collect_view()}
                        </div>
                    </div>
                </Show>
            </div>
        </div>
    }
}

/// What just happened, as a word that rises over the bench and fades.
#[component]
pub(super) fn Flash(ui: Ui) -> impl IntoView {
    move || {
        ui.flash.get().map(|f| {
            let class = format!("bench-flash {}", if f.quiet { "plain quiet" } else { f.status.map_or("plain", status_class) });
            let icon = if f.quiet { IconName::Check } else { f.status.map_or(IconName::Undo, status_icon) };
            view! {
                <span class=class aria-live="polite" data-seq=f.seq>
                    <Icon name=icon />
                    <span>{f.text}</span>
                </span>
            }
        })
    }
}
