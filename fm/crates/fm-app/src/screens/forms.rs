//! Two short forms: saving a Gebiet just drawn (name, Gruppe, kind), and starting a Lauf (how many people, who may join). Both are judged on
//! the device while they are filled in, so a reason shows before anything is sent.
use crate::{
    app::{
        actions,
        state::{Place, Ui},
    },
    core::Core,
    model::words,
    ui::*,
};
use fm_domain::{Art, Body, GebietId, GebietIn, GruppeId, Join, LaufId, LaufIn};
use leptos::prelude::*;

/// An id for a new thing from its name: lower case letters and digits, and a short random tail so that two devices do not meet.
pub fn id_from(name: &str, tail: u64) -> String {
    let folded = crate::model::search::fold(name);
    let mut base: String =
        folded.split_whitespace().collect::<Vec<_>>().join("-").chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(24).collect();
    if base.is_empty() {
        base = "gebiet".into();
    }
    format!("{base}-{:x}", tail % 0xfffff)
}

#[component]
pub fn SaveDrawing(core: Core, ui: Ui) -> impl IntoView {
    let name = RwSignal::new(String::new());
    let gruppen = Memo::new(move |_| {
        core.read(|i| {
            let mut v: Vec<(GruppeId, String)> =
                i.device.world().gruppen.values().filter(|h| !h.deleted).map(|h| (h.value.id.clone(), h.value.name.clone())).collect();
            v.sort_by(|a, b| a.1.cmp(&b.1));
            v
        })
        .unwrap_or_default()
    });
    let gruppe = RwSignal::new(None::<GruppeId>);
    // a part of a collecting area is Abholen and belongs to it (P9)
    let part_of = ui.part_of.get_untracked();
    let art = RwSignal::new(if part_of.is_some() { Art::Abholen } else { Art::Austeilen });
    let parent = part_of.clone();
    let tail = crate::core::now();
    // the Gebiete already there: a drawing that begins and ends on one of them takes its border in between (Plan 064 B1)
    let others = Memo::new(move |_| {
        core.read(|i| i.device.world().gebiete.values().filter(|h| !h.deleted).map(|h| h.value.ring.clone()).collect::<Vec<_>>()).unwrap_or_default()
    });
    let body = Memo::new(move |_| {
        let corners = ui.drawing.get().unwrap_or_default();
        let ring = others.with(|o| fm_area::along_neighbour(&corners, o)).unwrap_or_else(|| {
            let mut ring = corners.clone();
            if let Some(first) = ring.first().copied() {
                ring.push(first);
            }
            ring
        });
        let n = name.get();
        Body::Gebiet {
            gebiet: GebietIn {
                id: GebietId::new(id_from(&n, tail)),
                art: art.get(),
                gruppe: if art.get() == Art::Austeilen { gruppe.get() } else { None },
                parent: parent.clone(),
                name: n.trim().to_string(),
                ring,
                base_rev: 0,
            },
        }
    });
    let verdict = Memo::new(move |_| {
        core.rev.track();
        if name.with(|n| n.trim().is_empty()) {
            return Err("Gib dem Gebiet einen Namen.".to_string());
        }
        core.check(&body.get()).map_err(|r| format!("Geht so nicht: {}.", words::reason(&r)))
    });
    let save = move || {
        if verdict.get_untracked().is_err() {
            return;
        }
        let b = body.get_untracked();
        let id = match &b {
            Body::Gebiet { gebiet } => gebiet.id.clone(),
            _ => return,
        };
        core.act(b);
        ui.drawing.set(None);
        ui.close();
        // this device makes the map once; every other one loads it. The houses show on the map as they come; when all are there it is said
        // quietly over the bench (Plan 064 U9)
        core.prepare_map(&id, move |done: Result<u32, fm_domain::Reason>| match done {
            Ok(houses) => ui.note(format!("Gebiet angelegt · {}", words::houses(houses))),
            Err(reason) => ui.say(format!("Gebiet angelegt, die Häuser noch nicht: {}", words::reason(&reason))),
        });
        actions::work_in(core, ui, &id);
    };
    let save = StoredValue::new(save);
    let gruppe_options = move || {
        let mut v: Vec<(Option<GruppeId>, String, Option<IconName>)> = vec![(None, "Keine".to_string(), None)];
        for (id, n) in gruppen.get() {
            v.push((Some(id), n, Some(IconName::Users)));
        }
        v
    };
    view! {
        <div class="stack">
            <TextField autofocus=true label="Name des Gebiets" value=name on_input=move |v| name.set(v) icon=IconName::Pen max=80u32 placeholder="z. B. Lindenviertel" on_enter=move |()| save.with_value(|f| f()) />
            {part_of.is_none().then(|| view! {
                <h3 class="title-s">"Art"</h3>
                <Choice label="Art" tonal=true options=vec![(Art::Austeilen, "Austeilen", Some(IconName::Send)), (Art::Abholen, "Abholen", Some(IconName::Hand))] value=art on_change=move |a| art.set(a) />
            })}
            <Show when=move || art.get() == Art::Austeilen>
                <h3 class="title-s">"Gruppe"</h3>
                <ul class="list" role="radiogroup" aria-label="Gruppe">
                    {move || gruppe_options()
                        .into_iter()
                        .map(|(id, n, _)| {
                            let (i1, i2) = (id.clone(), id);
                            view! {
                                <li>
                                    <button type="button" class="list-item state pick-row" role="radio" aria-checked=move || (gruppe.get() == i1).to_string() on:click=move |_| gruppe.set(i2.clone())>
                                        <span class="radio-dot" aria-hidden="true"></span>
                                        <span class="list-text"><span class="list-headline">{n}</span></span>
                                    </button>
                                </li>
                            }
                        })
                        .collect_view()}
                </ul>
            </Show>
            {move || verdict.get().err().map(|why| view! { <Banner icon=IconName::Info text=why kind=BannerKind::Quiet /> })}
            <ButtonGroup>
                <Button label="Weiterzeichnen" tone=Tone::Text on_click=move |()| ui.close() />
                <Button label="Speichern" tone=Tone::Filled icon=IconName::Check disabled=Signal::derive(move || verdict.get().is_err()) on_click=move |()| save.with_value(|f| f()) />
            </ButtonGroup>
        </div>
    }
}

#[component]
pub fn StartLauf(core: Core, ui: Ui, gebiet: GebietId, then_mark: bool) -> impl IntoView {
    let persons = RwSignal::new(2.0);
    let join = RwSignal::new(Join::Team);
    let tail = crate::core::now();
    let g = gebiet.clone();
    let body = Memo::new(move |_| Body::RunStart {
        run: LaufIn { id: LaufId::new(format!("lauf-{:x}", tail % 0xffffff)), gebiet: g.clone(), persons: persons.get() as u16, join: join.get() },
    });
    let verdict = Memo::new(move |_| {
        core.rev.track();
        core.check(&body.get()).map_err(|r| format!("Geht so nicht: {}.", words::reason(&r)))
    });
    let g = gebiet.clone();
    let start = move |()| {
        if verdict.get_untracked().is_ok() {
            let body = body.get_untracked();
            let id = match &body {
                Body::RunStart { run } => Some(run.id.clone()),
                _ => None,
            };
            core.act(body);
            if then_mark {
                // from the marker button: straight to the map, marking, out with the Lauf
                ui.close();
                actions::work_in(core, ui, &g);
                core.join_lauf(id);
            } else {
                ui.show(Place::Gebiet(g.clone()));
            }
        }
    };
    view! {
        <div class="stack">
            <p class="body muted">"Ein Lauf ist ein gemeinsamer Einsatz: ab jetzt wird gezählt, was erledigt wird, und alle sehen, wer unterwegs ist."</p>
            <div class="row">
                <span class="title grow">"Personen"</span>
                <span class="headline tabular">{move || persons.get() as u16}</span>
            </div>
            <Slider label="Personen" value=persons on_change=move |v| persons.set(v) min=1.0 max=30.0 />
            <h3 class="title-s">"Wer darf mitmachen?"</h3>
            <Choice label="Wer darf mitmachen" tonal=true options=vec![(Join::Team, "Die Gruppe", Some(IconName::Users)), (Join::Closed, "Nur ich", Some(IconName::Lock)), (Join::Link, "Mit Link", Some(IconName::Link))] value=join on_change=move |j| join.set(j) />
            {move || verdict.get().err().map(|why| view! { <Banner icon=IconName::Info text=why kind=BannerKind::Quiet /> })}
            <Button label="Lauf starten" tone=Tone::Filled size=Size::M block=true icon=IconName::Flag disabled=Signal::derive(move || verdict.get().is_err()) on_click=start />
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::id_from;

    #[test]
    fn an_id_is_made_of_the_name_and_a_tail() {
        assert_eq!(id_from("Lindenviertel Süd", 0x1a), "lindenviertel-sud-1a");
        assert_eq!(id_from("!!!", 1), "gebiet-1");
        assert!(id_from(&"x".repeat(80), 1).len() <= 24 + 6);
    }
}
