//! Abholen (Plan 064 P9, as v5): a collecting area is cut into parts; a helper takes a part over, collects it and says it is done (every house
//! of it set to done in one step), then gives it back. The rules decide who may draw a part, take one over and give it back (`judge`).
use crate::{
    app::state::{Place, Ui},
    core::Core,
    model::{
        overview::{self, Progress},
        search::natural,
        words,
    },
    ui::*,
};
use fm_domain::{Action, Art, GebietId, Status};
use leptos::prelude::*;

/// The parts of a collecting area as its sheet lists them: id, name, who has it ("frei", "bei dir", "übernommen"), how far.
fn parts(core: Core, main: &GebietId) -> Vec<(GebietId, String, String, u32)> {
    core.rev.track();
    let me = core.peek(|i| i.device.me().principal.clone()).unwrap_or_default();
    let mut v: Vec<_> = core
        .peek(|i| {
            let w = i.device.world();
            w.gebiete
                .values()
                .filter(|h| !h.deleted && h.value.parent.as_ref() == Some(main))
                .map(|h| {
                    let g = &h.value;
                    let who = match &g.collected {
                        None => "frei".to_string(),
                        Some(c) if c.by == me => "bei dir".to_string(),
                        Some(_) => "übernommen".to_string(),
                    };
                    let p = Progress::of(&i.device.tally(&g.id), overview::houses(g)).percent();
                    (g.id.clone(), g.name.clone(), who, p)
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| natural(&a.1, &b.1));
    v
}

/// Every open house of a Gebiet set to done, in one step that can be taken back ("Gebiet erledigt").
fn all_done(core: Core, ui: Ui, g: &GebietId) {
    let held = core.peek(|i| i.device.sheet(g).is_some()).unwrap_or(false);
    let Some(ground) = core.ground(g).filter(|_| held) else {
        core.open(g);
        ui.say("Die Häuser werden noch geladen. Gleich noch einmal.");
        return;
    };
    let keys: Vec<_> =
        core.peek(|i| ground.field.houses.iter().filter(|h| i.device.status(g, &h.key) == Status::Open).map(|h| h.key.clone()).collect()).unwrap_or_default();
    if keys.is_empty() {
        ui.note("Alles schon erledigt");
        return;
    }
    let before = ui.paint.get_untracked();
    ui.paint.set(Status::Completed);
    crate::app::actions::apply(core, ui, g, &keys, false);
    ui.paint.set(before);
    ui.note(format!("Gebiet erledigt · {}", words::houses(keys.len() as u32)));
}

/// What the sheet of a Gebiet of Abholen adds: on a collecting area its parts and drawing a new one; on a part one has taken over, "Gebiet
/// erledigt".
#[component]
pub fn Abholen(core: Core, ui: Ui, gebiet: GebietId) -> impl IntoView {
    // the marks of the part while its sheet is open (how far it is, and "Gebiet erledigt" sets what is still open)
    if !core.peek(|i| i.device.opened().contains(&gebiet)).unwrap_or(true) {
        core.open(&gebiet);
        let g = gebiet.clone();
        on_cleanup(move || {
            if ui.working.get_untracked().as_ref() != Some(&g) {
                core.close(&g);
            }
        });
    }
    let g = StoredValue::new(gebiet);
    let facts = Memo::new(move |_| {
        core.rev.track();
        let me = core.peek(|i| i.device.me().principal.clone()).unwrap_or_default();
        core.peek(|i| {
            let gb = i.device.world().gebiet(&g.get_value())?;
            let main = gb.art == Art::Abholen && gb.parent.is_none();
            let mine = gb.collected.as_ref().is_some_and(|c| c.by == me);
            let may_draw = main && gb.collected.is_none() && i.device.may(Action::DrawArea, &gb.id, crate::core::now());
            Some((main, mine, may_draw))
        })
        .flatten()
        .unwrap_or((false, false, false))
    });
    let list = Memo::new(move |_| if facts.with(|f| f.0) { parts(core, &g.get_value()) } else { Vec::new() });
    let draw_part = move |()| {
        let main = g.get_value();
        crate::app::actions::stop_working(core, ui);
        ui.close();
        ui.part_of.set(Some(main.clone()));
        ui.drawing.set(Some(Vec::new()));
        crate::app::actions::show_gebiet(core, ui, &main);
    };
    view! {
        <Show when=move || facts.with(|f| f.0)>
            <h3 class="list-heading">{move || format!("Teilgebiete · {}", list.with(Vec::len))}</h3>
            <ul class="list" aria-label="Teilgebiete">
                {move || list
                    .get()
                    .into_iter()
                    .map(|(id, name, who, p)| view! {
                        <Row headline=name support=format!("{who} · {p} %") lead=Lead::Icon(IconName::Hand) on_click=move |()| ui.show(Place::Gebiet(id.clone()))>
                            <Ring value=p meter=Meter::Done />
                        </Row>
                    })
                    .collect_view()}
                <Show when=move || facts.with(|f| f.2)>
                    <Row headline="Teilgebiet zeichnen" lead=Lead::Icon(IconName::Pen) on_click=draw_part />
                </Show>
            </ul>
        </Show>
        <Show when=move || facts.with(|f| f.1)>
            <Button label="Gebiet erledigt" tone=Tone::Filled size=Size::M block=true icon=IconName::Check on_click=move |()| all_done(core, ui, &g.get_value()) />
        </Show>
    }
}
