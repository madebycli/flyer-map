//! The choices of the tools (Plan 064 P10, as in v5), over the bench while the tools are unfolded: how wide Wischen draws (Fein, Mittel,
//! Breit; a tap takes the next), whether a street takes its houses along ("+ Häuser"), whether streets without houses are left out and not
//! shown ("Nur mit Häusern"). They stay on the device.
use crate::{
    app::{
        marking::Marking,
        state::{Picker, Ui},
    },
    ui::*,
};
use leptos::prelude::*;

fn change(ui: Ui, f: impl FnOnce(&mut Marking)) {
    ui.marking.update(f);
    ui.marking.get_untracked().keep();
    crate::platform::tick();
}

#[component]
pub(super) fn ToolOptions(ui: Ui) -> impl IntoView {
    let m = move || ui.marking.get();
    view! {
        <Show when=move || ui.picker.get() == Some(Picker::Tool)>
            <div class="tool-options" role="group" aria-label="Optionen">
                <button
                    type="button"
                    class="state tool-opt"
                    aria-label=move || format!("Strichbreite: {}", m().brush.name())
                    title="Wie breit Wischen markiert (antippen: nächste Breite)"
                    on:click=move |_| change(ui, |m| m.brush = m.brush.next())
                >
                    <Icon name=IconName::Brush />
                    <span>{move || format!("Strich {}", m().brush.name())}</span>
                </button>
                <button
                    type="button"
                    class="state tool-opt"
                    aria-pressed=move || m().with_houses.to_string()
                    title="Häuser an der Straße mitmarkieren"
                    on:click=move |_| change(ui, |m| m.with_houses = !m.with_houses)
                >
                    <Icon name=IconName::House />
                    <span>"+ Häuser"</span>
                </button>
                <button
                    type="button"
                    class="state tool-opt"
                    aria-pressed=move || m().houses_only.to_string()
                    title="Straßen ohne Häuser auslassen und ausblenden"
                    on:click=move |_| change(ui, |m| m.houses_only = !m.houses_only)
                >
                    <Icon name=IconName::Road />
                    <span>"Nur mit Häusern"</span>
                </button>
            </div>
        </Show>
    }
}
