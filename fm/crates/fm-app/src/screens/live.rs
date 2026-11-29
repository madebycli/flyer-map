//! Who is out now. On a phone or tablet a beating dot with the number in the search bar (Plan 064 N4: no row of its own under the bar, so
//! the map buttons always sit right under it); a tap opens the start panel, which lists the Läufe. A desktop has room for a strip of chips.
use crate::{
    app::{
        actions,
        state::{Form, Place, Ui},
    },
    core::Core,
    model::overview,
};
use fm_domain::GebietId;
use leptos::prelude::*;

/// A Lauf under way: its Gebiet, the Gebiet's name, how many are out (seen online, at least as many as have marked), how many houses.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub lauf: fm_domain::LaufId,
    pub gebiet: GebietId,
    pub name: String,
    pub out: usize,
    pub houses: u32,
}

pub fn runs(core: Core) -> Memo<Vec<Run>> {
    Memo::new(move |_| {
        core.read(|i| {
            let world = i.device.world();
            overview::running(world)
                .into_iter()
                .filter_map(|l| {
                    let g = world.gebiet(&l.gebiet)?;
                    let here = i.device.online().iter().filter(|o| o.lauf.as_ref() == Some(&l.id)).count();
                    Some(Run { lauf: l.id.clone(), gebiet: l.gebiet.clone(), name: g.name.clone(), out: here.max(usize::from(l.persons)), houses: l.houses })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
    })
}

/// "3 unterwegs" with a beating dot, in the search bar of a phone or tablet.
#[component]
pub fn LiveDot(ui: Ui, runs: Memo<Vec<Run>>) -> impl IntoView {
    let out = move || runs.with(|r| r.iter().map(|r| r.out).sum::<usize>());
    view! {
        <Show when=move || !runs.with(Vec::is_empty)>
            <button
                type="button"
                class="live-pill state"
                aria-label=move || format!("{} unterwegs", out())
                title=move || format!("{} unterwegs", out())
                on:click=move |_| ui.searching.set(true)
            >
                <span class="live-dot" aria-hidden="true"></span>
                <span class="live-count">{out}</span>
            </button>
        </Show>
    }
}

/// One chip per Lauf under way, under the search of a desktop. A tap shows its Gebiet.
#[component]
pub fn LiveStrip(core: Core, ui: Ui, runs: Memo<Vec<Run>>) -> impl IntoView {
    let may_see = move || !runs.with(Vec::is_empty) && !ui.searching.get() && ui.form.get() == Form::Desktop;
    view! {
        <Show when=may_see>
            <div class="live" role="list" aria-label="Läufe gerade">
                <For each=move || runs.get() key=|r| r.gebiet.clone() let:run>
                    {
                        let g = run.gebiet.clone();
                        view! {
                            <button
                                type="button"
                                role="listitem"
                                class="live-chip state"
                                on:click=move |_| {
                                    actions::show_gebiet(core, ui, &g);
                                    ui.show(Place::Gebiet(g.clone()));
                                }
                            >
                                <span class="live-dot" aria-hidden="true"></span>
                                <span class="live-name">{run.name.clone()}</span>
                                <span class="live-meta">{format!("{} unterwegs", run.out)}</span>
                            </button>
                        }
                    }
                </For>
            </div>
        </Show>
    }
}
