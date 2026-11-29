//! Strecke (as in v5): street pieces are tapped one after another, the app shows the way between them along the streets with their houses,
//! and this pill over the bench says how many houses that is. "Setzen" gives them the chosen status in one step (taken back as one),
//! "Verwerfen" lets the Strecke go.
use super::{status_class, status_icon};
use crate::{
    app::{
        state::{Tool, Ui},
        walk,
    },
    core::Core,
    ui::*,
};
use leptos::prelude::*;

#[component]
pub(super) fn WalkPill(core: Core, ui: Ui) -> impl IntoView {
    let plan = Memo::new(move |_| if ui.tool.get() == Tool::Walk { walk::plan(core, ui) } else { walk::Plan::default() });
    let taps = move || ui.walk.with(|w| !w.is_empty());
    view! {
        <Show when=move || ui.tool.get() == Tool::Walk && ui.picker.get().is_none()>
            <div
                class=move || format!("walk-pill {}", status_class(ui.paint.get()))
                class:warn=move || plan.with(|p| p.stand == walk::Stand::Apart)
                class:taps=taps
                role="group"
                aria-label="Strecke"
            >
                <span class="walk-count" role="status">
                    <Icon name=Signal::derive(move || if plan.with(|p| p.stand == walk::Stand::Apart) { IconName::Warning } else { status_icon(ui.paint.get()) }) />
                    <span>{move || plan.with(walk::Plan::line)}</span>
                </span>
                <Show when=taps>
                    <button type="button" class="state walk-btn" aria-label="Strecke verwerfen" title="Verwerfen" on:click=move |_| ui.walk.set(Vec::new())>
                        <Icon name=IconName::Close />
                    </button>
                    <button type="button" class="state walk-btn walk-set" disabled=move || plan.with(|p| p.set.is_empty()) on:click=move |_| walk::apply(core, ui)>
                        "Setzen"
                    </button>
                </Show>
            </div>
        </Show>
    }
}
