use crate::{app::state::Ui, ui::*};
use leptos::prelude::*;

/// While a Gebiet is drawn: the corners so far, one back, give up, done. The same pill as the bench.
#[component]
pub fn DrawBench(core: crate::core::Core, ui: Ui) -> impl IntoView {
    let count = Signal::derive(move || ui.drawing.with(|d| d.as_ref().map_or(0, Vec::len)));
    let finish = move |_| {
        // a closing edge that would cut through the outline: one more corner is needed first
        if ui.drawing.with_untracked(|d| d.as_deref().is_some_and(fm_area::closing_crosses)) {
            ui.flash("Kreuzt sich", None);
            crate::platform::tick();
            return;
        }
        // a new outline of a Gebiet is saved at once; a new Gebiet asks for its name first
        if ui.reshaping.with_untracked(Option::is_some) {
            crate::app::reshape::save(core, ui);
            return;
        }
        ui.show(crate::app::state::Place::SaveDrawing);
        // the drawing beside the sheet, not under it
        if let Some(points) = ui.drawing.get_untracked() {
            let b = fm_field::geo::Bounds::of(&points);
            ui.camera.set(Some(crate::app::state::Camera::Fit([b.min[0], b.min[1], b.max[0], b.max[1]])));
        }
    };
    view! {
        <div class="bench-dock">
            <super::Flash ui=ui />
            <div class="bench" class:away=move || ui.gesture.get() role="toolbar" aria-label="Gebiet zeichnen">
                <div class="fold open">
                    <div class="fold-in">
                        <button type="button" class="state bench-btn" aria-label="Abbrechen" title="Abbrechen" on:click=move |_| ui.drawing.set(None)>
                            <Icon name=IconName::Close />
                        </button>
                        <span class="bench-count" aria-label=move || format!("{} Ecken", count.get())>
                            <Icon name=IconName::Polygon />
                            <span>{count}</span>
                        </span>
                        <button
                            type="button"
                            class="state bench-btn"
                            aria-label="Letzte Ecke weg"
                            title="Letzte Ecke weg"
                            disabled=move || count.get() == 0
                            on:click=move |_| ui.drawing.update(|d| {
                                if let Some(p) = d {
                                    p.pop();
                                }
                            })
                        >
                            <Icon name=IconName::Undo />
                        </button>
                        <Show when=move || ui.reshaping.with(Option::is_some)>
                            <button type="button" class="state bench-btn" aria-label="Neu zeichnen" title="Neu zeichnen" on:click=move |_| ui.drawing.set(Some(Vec::new()))>
                                <Icon name=IconName::Trash />
                            </button>
                        </Show>
                        <button type="button" class="state bench-btn bench-go" aria-label="Fertig" title="Fertig" disabled=move || count.get() < 3 on:click=finish>
                            <Icon name=IconName::Check />
                        </button>
                    </div>
                </div>
            </div>
        </div>
    }
}
