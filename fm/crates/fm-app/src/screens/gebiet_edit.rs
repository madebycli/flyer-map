//! Managing a Gebiet (Plan 064 P4, as v5), for who may draw: a list of what can be done (rename, its Gruppe, a new outline, delete), each
//! opening a window. The Gruppe is chosen from a list (U7), with a search from eight on. The rules on the device answer first; the server
//! decides.
use crate::{
    app::state::Ui,
    core::Core,
    map::layers::gruppe_color,
    model::search::{fits, natural},
    screens::gebiet::act,
    ui::*,
};
use fm_domain::{Art, Body, GebietId, GebietIn, GruppeId};
use leptos::prelude::*;

fn with_changes(core: Core, g: &GebietId, name: Option<String>, gruppe: Option<Option<GruppeId>>) -> Option<Body> {
    let gb = core.peek(|i| i.device.world().gebiet(g).cloned()).flatten()?;
    Some(Body::Gebiet {
        gebiet: GebietIn {
            id: gb.id,
            art: gb.art,
            gruppe: gruppe.unwrap_or(gb.gruppe),
            parent: gb.parent,
            name: name.unwrap_or(gb.name),
            ring: gb.ring,
            base_rev: gb.rev,
        },
    })
}

#[component]
pub fn Manage(core: Core, ui: Ui, gebiet: GebietId) -> impl IntoView {
    let g = StoredValue::new(gebiet);
    let facts = Memo::new(move |_| {
        core.rev.track();
        core.peek(|i| {
            let w = i.device.world();
            let gb = w.gebiet(&g.get_value())?;
            let gruppe = gb.gruppe.as_ref().and_then(|x| w.gruppe(x)).map(|x| x.name.clone());
            Some((gb.name.clone(), gb.art, gruppe, gb.rev))
        })
        .flatten()
    });
    let (renaming, choosing, deleting) = (RwSignal::new(false), RwSignal::new(false), RwSignal::new(false));
    let new_name = RwSignal::new(String::new());
    let find = RwSignal::new(String::new());
    let gruppen = Memo::new(move |_| {
        let mut v: Vec<(GruppeId, String, u8)> = core
            .read(|i| i.device.world().gruppen.values().filter(|h| !h.deleted).map(|h| (h.value.id.clone(), h.value.name.clone(), h.value.color)).collect())
            .unwrap_or_default();
        v.sort_by(|a, b| natural(&a.1, &b.1));
        v
    });
    let rename = move || {
        if let Some(body) = with_changes(core, &g.get_value(), Some(new_name.get_untracked().trim().to_string()), None) {
            act(core, ui, body, "Umbenannt");
        }
        renaming.set(false);
    };
    let hand = move |to: Option<GruppeId>| {
        if let Some(body) = with_changes(core, &g.get_value(), None, Some(to)) {
            act(core, ui, body, "");
        }
        choosing.set(false);
    };
    let delete = move || {
        let rev = facts.with_untracked(|f| f.as_ref().map_or(0, |f| f.3));
        let id = g.get_value();
        act(core, ui, Body::GebietRemove { id: id.clone(), base_rev: rev }, "Gelöscht");
        deleting.set(false);
        if ui.working.get_untracked().as_ref() == Some(&id) {
            crate::app::actions::stop_working(core, ui);
        }
        ui.close();
    };
    let current = move || facts.with(|f| f.as_ref().and_then(|f| f.2.clone()));
    view! {
        <h3 class="list-heading">"Verwalten"</h3>
        <ul class="list" aria-label="Verwalten">
            <Row headline="Umbenennen" lead=Lead::Icon(IconName::Pen) on_click=move |()| {
                new_name.set(facts.with_untracked(|f| f.as_ref().map(|f| f.0.clone()).unwrap_or_default()));
                renaming.set(true);
            } />
            <Show when=move || facts.with(|f| f.as_ref().is_some_and(|f| f.1 == Art::Austeilen))>
                <Row
                    headline="Gruppe"
                    support=Signal::derive(move || current().unwrap_or_else(|| "keine".into()))
                    lead=Lead::Icon(IconName::Users)
                    on_click=move |()| {
                        find.set(String::new());
                        choosing.set(true);
                    }
                />
            </Show>
            <Row headline="Umriss bearbeiten" lead=Lead::Icon(IconName::Polygon) on_click=move |()| crate::app::reshape::start(core, ui, &g.get_value()) />
            <Row headline="Löschen" lead=Lead::Icon(IconName::Trash) on_click=move |()| deleting.set(true) />
        </ul>
        <Dialog
            open=renaming
            title="Gebiet umbenennen"
            on_close=move |()| renaming.set(false)
            body=move || view! { <TextField label="Name" value=new_name on_input=move |v| new_name.set(v) max=80u32 on_enter=move |()| rename() /> }
        >
            <Button label="Abbrechen" tone=Tone::Text on_click=move |()| renaming.set(false) />
            <Button label="Speichern" tone=Tone::Filled on_click=move |()| rename() />
        </Dialog>
        <Dialog
            open=choosing
            title="Gruppe"
            on_close=move |()| choosing.set(false)
            body=move || view! {
                <Show when=move || gruppen.with(|g| g.len() >= 8)>
                    <div class="searchbar small">
                        <Icon name=IconName::Search />
                        <input type="search" placeholder="Gruppe suchen" aria-label="Gruppe suchen" prop:value=move || find.get() on:input=move |e| find.set(event_target_value(&e)) />
                    </div>
                </Show>
                <ul class="list dialog-list" role="radiogroup" aria-label="Gruppe">
                    <li>
                        <button type="button" class="list-item state pick-row" role="radio" aria-checked=move || current().is_none().to_string() on:click=move |_| hand(None)>
                            <span class="radio-dot" aria-hidden="true"></span>
                            <span class="list-text"><span class="list-headline">"Keine"</span></span>
                        </button>
                    </li>
                    {move || gruppen
                        .get()
                        .into_iter()
                        .filter(|(_, n, _)| fits(n, &find.get()))
                        .map(|(id, n, c)| {
                            let n2 = n.clone();
                            view! {
                                <li>
                                    <button type="button" class="list-item state pick-row" role="radio" aria-checked=move || (current().as_deref() == Some(n2.as_str())).to_string() on:click=move |_| hand(Some(id.clone()))>
                                        <span class="radio-dot" aria-hidden="true"></span>
                                        <span class="swatch" style=format!("background:{}", gruppe_color(c))></span>
                                        <span class="list-text"><span class="list-headline">{n}</span></span>
                                    </button>
                                </li>
                            }
                        })
                        .collect_view()}
                </ul>
            }
        >
            <Button label="Abbrechen" tone=Tone::Text on_click=move |()| choosing.set(false) />
        </Dialog>
        <Dialog
            open=deleting
            title="Gebiet löschen?"
            text="Es verschwindet für alle. Seine Markierungen bleiben, bis die Leitung sie aufräumt."
            on_close=move |()| deleting.set(false)
        >
            <Button label="Abbrechen" tone=Tone::Text on_click=move |()| deleting.set(false) />
            <Button label="Löschen" tone=Tone::Danger on_click=move |()| delete() />
        </Dialog>
    }
}
