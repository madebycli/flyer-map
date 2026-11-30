//! Vorlagen in the settings (Plan 064 P11, as v5), for who manages the Aktion: "Als Vorlage speichern" downloads the map of the Aktion as a
//! file; "Vorlage laden" reads one, shows the plan as a list and carries it out step by step (each step judged by the rules, a refused one
//! is counted and the rest goes on). See `model::template`.
use crate::{
    app::state::Ui,
    core::Core,
    map::layers::{gruppe_color, GRUPPE_COLORS},
    model::{
        search::fold,
        template::{self, Plan, Template},
    },
    screens::forms::id_from,
    ui::*,
};
use fm_domain::{Art, Body, GebietId, GebietIn, GruppeId, GruppeIn};
use leptos::prelude::*;
use std::collections::BTreeMap;

/// Carry a plan out: Gruppen first, then new Gebiete, then new outlines; each Gebiet gets its map made anew. Answers how many steps were
/// taken and how many the rules refused.
fn carry_out(core: Core, p: &Plan) -> (u32, u32) {
    let (mut done, mut refused) = (0, 0);
    let mut step = |body: Body| {
        if core.check(&body).is_ok() {
            core.act(body);
            done += 1;
            true
        } else {
            refused += 1;
            false
        }
    };
    let tail = crate::core::now();
    let mut gruppen: BTreeMap<String, GruppeId> = core
        .peek(|i| i.device.world().gruppen.values().filter(|h| !h.deleted).map(|h| (fold(&h.value.name), h.value.id.clone())).collect())
        .unwrap_or_default();
    for (n, team) in p.new_gruppen.iter().enumerate() {
        let id = GruppeId::new(id_from(&team.name, tail + n as u64));
        let color = template::nearest(&team.color, &GRUPPE_COLORS);
        if step(Body::Gruppe { gruppe: GruppeIn { id: id.clone(), name: team.name.clone(), color, base_rev: 0 } }) {
            gruppen.insert(fold(&team.name), id);
        }
    }
    let mut made = Vec::new();
    for (n, area) in p.new_gebiete.iter().enumerate() {
        let id = GebietId::new(id_from(&area.name, tail + 1_000 + n as u64));
        let gruppe = (!area.team.is_empty()).then(|| gruppen.get(&fold(&area.team)).cloned()).flatten();
        let gebiet = GebietIn { id: id.clone(), art: Art::Austeilen, gruppe, parent: None, name: area.name.clone(), ring: area.ring.clone(), base_rev: 0 };
        if step(Body::Gebiet { gebiet }) {
            made.push(id);
        }
    }
    for (id, ring, rev) in &p.reshaped {
        let Some(old) = core.peek(|i| i.device.world().gebiet(id).cloned()).flatten() else { continue };
        let gebiet = GebietIn { id: old.id, art: old.art, gruppe: old.gruppe, parent: old.parent, name: old.name, ring: ring.clone(), base_rev: *rev };
        if step(Body::Gebiet { gebiet }) {
            made.push(id.clone());
        }
    }
    for id in made {
        core.prepare_map(&id, |_| {});
    }
    (done, refused)
}

#[component]
pub fn Vorlage(core: Core, ui: Ui) -> impl IntoView {
    // who manages the Aktion, by the rights the device holds (the rules judge every step again)
    let may = core
        .peek(|i| {
            let f = i.device.aktion();
            crate::core::directory::may_manage(&i.device.me().access, f.org.as_str(), Some(f.aktion.as_str()))
        })
        .unwrap_or(false);
    let loaded: RwSignal<Option<(Template, Plan)>> = RwSignal::new(None);
    let save = move || {
        let name = core.peek_remote(|r| r.name.clone()).unwrap_or_default();
        let Some(t) = core.peek(|i| template::make(&name, i.device.world(), |c| gruppe_color(c).to_string())) else { return };
        if t.areas.is_empty() {
            ui.say("Noch kein Gebiet für eine Vorlage.");
            return;
        }
        crate::diag::download(&template::file_name(&t.name), &template::to_text(&t));
    };
    let load = move || {
        crate::platform::open_file(".json,application/json", 1024 * 1024, move |picked| match picked {
            None => {}
            Some(Err(())) => ui.say("Die Datei ist zu groß für eine Vorlage."),
            Some(Ok(text)) => match template::parse(&text) {
                Err(why) => ui.say(why),
                Ok(t) => {
                    let p = core.peek(|i| template::plan(&t, i.device.world())).unwrap_or_default();
                    loaded.set(Some((t, p)));
                }
            },
        });
    };
    let apply = move || {
        let Some((_, p)) = loaded.get_untracked() else { return };
        loaded.set(None);
        let (done, refused) = carry_out(core, &p);
        let steps = |n: u32| if n == 1 { "1 Schritt".to_string() } else { format!("{n} Schritte") };
        if refused > 0 {
            ui.say(format!("Vorlage übernommen, {} gingen nicht.", steps(refused)));
        } else {
            ui.note(format!("Vorlage übernommen · {}", steps(done)));
        }
    };
    let count = move |f: fn(&Plan) -> usize| Signal::derive(move || loaded.with(|l| l.as_ref().map_or(0, |(_, p)| f(p))).to_string());
    view! {
        <Show when=move || may>
            <ul class="list" aria-label="Vorlage">
                <Row headline="Als Vorlage speichern" lead=Lead::Icon(IconName::Download) on_click=move |()| save() />
                <Row headline="Vorlage laden" lead=Lead::Icon(IconName::Upload) on_click=move |()| load() />
            </ul>
        </Show>
        <Dialog
            open=Signal::derive(move || loaded.with(Option::is_some))
            title=Signal::derive(move || loaded.with(|l| l.as_ref().map(|(t, _)| t.name.clone()).unwrap_or_default()))
            on_close=move |()| loaded.set(None)
            body=move || view! {
                <ul class="list dialog-list" aria-label="Plan">
                    <Row headline="Neue Gruppen" support=count(|p| p.new_gruppen.len()) lead=Lead::Icon(IconName::Users) />
                    <Row headline="Neue Gebiete" support=count(|p| p.new_gebiete.len()) lead=Lead::Icon(IconName::Plus) />
                    <Row headline="Neuer Umriss" support=count(|p| p.reshaped.len()) lead=Lead::Icon(IconName::Polygon) />
                    <Row headline="Unverändert" support=count(|p| p.same) lead=Lead::Icon(IconName::Check) />
                    <Row headline="Nicht in der Vorlage" support=count(|p| p.kept) lead=Lead::Icon(IconName::Lock) />
                </ul>
            }
        >
            <Button label="Abbrechen" tone=Tone::Text on_click=move |()| loaded.set(None) />
            <Button label="Übernehmen" tone=Tone::Filled disabled=Signal::derive(move || loaded.with(|l| l.as_ref().is_none_or(|(_, p)| p.is_empty()))) on_click=move |()| apply() />
        </Dialog>
    }
}
