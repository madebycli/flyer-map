//! The maps of the Gebiete under the search bar (as v5): while one is made, which step of which part, as a bar; when it failed, why, and a
//! way to try again; Gebiete that have no map yet, for who may make it, with "Kartendaten laden" (one after another: the map source is a
//! shared service).
use crate::{
    app::state::Ui,
    core::Core,
    model::{making::Making, words},
    ui::*,
};
use fm_domain::{Action, GebietId};
use leptos::prelude::*;

/// Make the maps of these Gebiete one after another.
fn make_all(core: Core, ui: Ui, mut ids: Vec<GebietId>) {
    if ids.is_empty() {
        return;
    }
    let first = ids.remove(0);
    let which = first.clone();
    core.prepare_map(&which, move |done| {
        if let Ok(houses) = done {
            let name = core.peek(|i| i.device.world().gebiet(&first).map(|g| g.name.clone())).flatten().unwrap_or_default();
            ui.note(format!("Karte bereit · {name} · {}", words::houses(houses)));
        }
        make_all(core, ui, ids);
    });
}

#[component]
pub fn MapStatus(core: Core, ui: Ui) -> impl IntoView {
    // the Gebiete without a map that this person may make, and that are not being made now
    let missing = Memo::new(move |_| {
        core.rev.track();
        // the try-out makes every map at once from its made-up source: none is ever missing there
        if !core.is_remote() {
            return Vec::new();
        }
        let busy: Vec<GebietId> = core.making.with(|m| m.keys().cloned().collect());
        let now = crate::core::now();
        core.peek(|i| {
            let mut v: Vec<(GebietId, String)> = i
                .device
                .world()
                .gebiete
                .values()
                .filter(|h| !h.deleted && h.value.map.is_none() && !busy.contains(&h.value.id) && i.device.may(Action::DrawArea, &h.value.id, now))
                .map(|h| (h.value.id.clone(), h.value.name.clone()))
                .collect();
            v.sort_by(|a, b| crate::model::search::natural(&a.1, &b.1));
            v
        })
        .unwrap_or_default()
    });
    let jobs = move || core.making.with(|m| m.iter().map(|(g, j)| (g.clone(), j.clone())).collect::<Vec<(GebietId, Making)>>());
    view! {
        <div class="map-status" aria-label="Karten">
            <For each=jobs key=|(g, j)| (g.clone(), j.words(), j.percent()) let:job>
                {
                    let (g, j) = job;
                    let failed = j.failed();
                    let g2 = g.clone();
                    let again = move |()| {
                        core.making.update(|m| {
                            m.remove(&g2);
                        });
                        make_all(core, ui, vec![g2.clone()]);
                    };
                    let g3 = g.clone();
                    let forget = move |()| {
                        core.making.update(|m| {
                            m.remove(&g3);
                        });
                    };
                    view! {
                        <div class="map-job" class:failed=failed role="status">
                            <Icon name=if failed { IconName::Warning } else { IconName::Sync } />
                            <div class="map-job-text">
                                <span class="map-job-name">{j.name.clone()}</span>
                                <span class="map-job-step">{j.words()}</span>
                                {(!failed).then(|| view! { <Progress value=Signal::stored(j.percent()) label="Karte" /> })}
                            </div>
                            {failed.then(|| view! {
                                <IconButton icon=IconName::Sync label="Noch einmal" on_click=again />
                                <IconButton icon=IconName::Close label="Ausblenden" on_click=forget />
                            })}
                        </div>
                    }
                }
            </For>
            <Show when=move || !missing.with(Vec::is_empty)>
                <div class="map-job" role="status">
                    <Icon name=IconName::Warning />
                    <div class="map-job-text">
                        <span class="map-job-name">"Ohne Karte"</span>
                        <span class="map-job-step">{move || missing.with(|m| m.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>().join(", "))}</span>
                    </div>
                    <IconButton icon=IconName::Download label="Kartendaten laden" on_click=move |()| make_all(core, ui, missing.get_untracked().into_iter().map(|(g, _)| g).collect()) />
                </div>
            </Show>
        </div>
    }
}
