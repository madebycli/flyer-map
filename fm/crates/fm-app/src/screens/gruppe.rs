//! The window of a Gruppe (Plan 064 P2, U7, as v5): its name, its colour (twelve to choose from, or one of one's own), its Gebiete (a list
//! of every Gebiet that can belong to a Gruppe: a tap hands one to this Gruppe or takes it back), and deleting it (once no Gebiet is left
//! in it). What may be done is asked of the rules on the device first (`Core::check`); the server decides.
use crate::{
    app::state::Ui,
    core::Core,
    map::layers::{gruppe_color, own_color, OWN_COLORS_FROM},
    model::{search::natural, words},
    ui::*,
};
use fm_domain::{Art, Body, GebietIn, GruppeId, GruppeIn, Reason};
use leptos::prelude::*;

#[derive(Clone, PartialEq)]
struct Seen {
    name: String,
    color: u8,
    rev: u64,
    may_edit: bool,
    may_delete: bool,
    /// Every Gebiet a Gruppe can have: id, name, the name of its Gruppe now (if any), in this one.
    gebiete: Vec<(fm_domain::GebietId, String, Option<String>, bool)>,
}

fn seen(core: Core, id: &GruppeId) -> Option<Seen> {
    core.rev.track();
    let (name, color, rev, gebiete) = core
        .peek(|i| {
            let w = i.device.world();
            let g = w.gruppe(id)?;
            let mut gebiete: Vec<_> = w
                .gebiete
                .values()
                .filter(|h| !h.deleted && h.value.art == Art::Austeilen)
                .map(|h| {
                    let other = h.value.gruppe.as_ref().and_then(|x| w.gruppe(x)).map(|x| x.name.clone());
                    (h.value.id.clone(), h.value.name.clone(), other, h.value.gruppe.as_ref() == Some(id))
                })
                .collect();
            gebiete.sort_by(|a, b| b.3.cmp(&a.3).then_with(|| natural(&a.1, &b.1)));
            Some((g.name.clone(), g.color, g.rev, gebiete))
        })
        .flatten()?;
    let same = Body::Gruppe { gruppe: GruppeIn { id: id.clone(), name: name.clone(), color, base_rev: rev } };
    let may_edit = core.check(&same).is_ok();
    let may_delete = matches!(core.check(&Body::GruppeRemove { id: id.clone(), base_rev: rev }), Ok(()) | Err(Reason::HasChildren));
    Some(Seen { name, color, rev, may_edit, may_delete, gebiete })
}

fn act(core: Core, ui: Ui, body: Body) -> bool {
    match core.check(&body) {
        Ok(()) => {
            core.act(body);
            true
        }
        Err(r) => {
            ui.say(format!("Geht nicht: {}", words::reason(&r)));
            false
        }
    }
}

/// Give a Gebiet to this Gruppe, or take it back (it then belongs to none).
fn hand(core: Core, ui: Ui, gebiet: &fm_domain::GebietId, to: Option<GruppeId>) {
    let Some(g) = core.peek(|i| i.device.world().gebiet(gebiet).cloned()).flatten() else { return };
    let body = Body::Gebiet { gebiet: GebietIn { id: g.id, art: g.art, gruppe: to, parent: g.parent, name: g.name, ring: g.ring, base_rev: g.rev } };
    act(core, ui, body);
}

#[component]
pub fn GruppeSheet(core: Core, ui: Ui, gruppe: GruppeId) -> impl IntoView {
    let id = gruppe.clone();
    let info = Memo::new(move |_| seen(core, &id));
    let renaming = RwSignal::new(false);
    let deleting = RwSignal::new(false);
    let new_name = RwSignal::new(String::new());
    let id = StoredValue::new(gruppe);
    let save = move |name: String, color: u8| {
        let Some(s) = info.get_untracked() else { return };
        act(core, ui, Body::Gruppe { gruppe: GruppeIn { id: id.get_value(), name, color, base_rev: s.rev } });
    };
    view! {
        {move || {
            let Some(s) = info.get() else {
                return view! { <Empty icon=IconName::Users title="Nicht mehr da" text="Diese Gruppe gibt es nicht mehr." /> }.into_any();
            };
            let (name, color, may_edit) = (s.name.clone(), s.color, s.may_edit);
            let in_it = s.gebiete.iter().filter(|g| g.3).count();
            view! {
                <div class="stack gruppe-sheet">
                    <ul class="list" aria-label="Gruppe">
                        <Row headline="Name" support=name.clone() lead=Lead::Icon(IconName::Pen) on_click=move |()| if may_edit {
                            new_name.set(name.clone());
                            renaming.set(true);
                        } />
                    </ul>
                    <h3 class="list-heading">"Farbe"</h3>
                    <div class="gruppe-colors" role="radiogroup" aria-label="Farbe">
                        {(0..OWN_COLORS_FROM)
                            .map(|c| {
                                let n2 = s.name.clone();
                                view! {
                                    <button
                                        type="button"
                                        role="radio"
                                        class="color-pick state"
                                        aria-label=format!("Farbe {}", c + 1)
                                        aria-checked=(color == c).to_string()
                                        disabled=!may_edit
                                        style=format!("--c:{}", gruppe_color(c))
                                        on:click=move |_| save(n2.clone(), c)
                                    ></button>
                                }
                            })
                            .collect_view()}
                    </div>
                    <label class="select-field own-color" class:chosen={color >= OWN_COLORS_FROM}>
                        <span class="swatch" style=format!("background:{}", gruppe_color(color.max(OWN_COLORS_FROM)))></span>
                        <span class="grow">"Eigene Farbe"</span>
                        <input
                            type="color"
                            aria-label="Eigene Farbe"
                            disabled=!may_edit
                            on:change={
                                let n3 = s.name.clone();
                                move |e| {
                                    if let Some(h) = crate::ui::theme::hue_of(&event_target_value(&e)) {
                                        save(n3.clone(), own_color(h));
                                    }
                                }
                            }
                        />
                    </label>
                    <h3 class="list-heading">{format!("Gebiete · {in_it}")}</h3>
                    <ul class="list" aria-label="Gebiete der Gruppe">
                        {s.gebiete
                            .iter()
                            .cloned()
                            .map(|(gid, gname, other, mine)| {
                                let support = if mine { "in dieser Gruppe".to_string() } else { other.map_or_else(|| "keine Gruppe".to_string(), |o| format!("Gruppe {o}")) };
                                view! {
                                    <li>
                                        <button
                                            type="button"
                                            class="list-item two state pick-row"
                                            role="checkbox"
                                            aria-checked=mine.to_string()
                                            disabled=!may_edit
                                            on:click=move |_| hand(core, ui, &gid, (!mine).then(|| id.get_value()))
                                        >
                                            <span class="check-box" aria-hidden="true"><Icon name=IconName::Check /></span>
                                            <span class="list-text">
                                                <span class="list-headline">{gname}</span>
                                                <span class="list-support">{support}</span>
                                            </span>
                                        </button>
                                    </li>
                                }
                            })
                            .collect_view()}
                    </ul>
                    <Show when=move || s.may_delete>
                        <Button label="Gruppe löschen" tone=Tone::Danger icon=IconName::Trash disabled={in_it > 0} on_click=move |()| deleting.set(true) />
                        {(in_it > 0).then(|| view! { <p class="body-s muted">"Erst alle Gebiete einer anderen Gruppe geben"</p> })}
                    </Show>
                </div>
            }
            .into_any()
        }}
        <Dialog
            open=renaming
            title="Gruppe umbenennen"
            on_close=move |()| renaming.set(false)
            body=move || view! { <TextField label="Name" value=new_name on_input=move |v| new_name.set(v) max=80u32 /> }
        >
            <Button label="Abbrechen" tone=Tone::Text on_click=move |()| renaming.set(false) />
            <Button label="Speichern" tone=Tone::Filled disabled=Signal::derive(move || new_name.with(|n| n.trim().is_empty())) on_click=move |()| {
                if let Some(s) = info.get_untracked() {
                    save(new_name.get_untracked().trim().to_string(), s.color);
                }
                renaming.set(false);
            } />
        </Dialog>
        <Dialog open=deleting title="Gruppe löschen?" on_close=move |()| deleting.set(false)>
            <Button label="Abbrechen" tone=Tone::Text on_click=move |()| deleting.set(false) />
            <Button label="Löschen" tone=Tone::Danger on_click=move |()| {
                if let Some(s) = info.get_untracked() {
                    if act(core, ui, Body::GruppeRemove { id: id.get_value(), base_rev: s.rev }) {
                        ui.note("Gruppe gelöscht");
                        ui.close();
                    }
                }
                deleting.set(false);
            } />
        </Dialog>
    }
}

/// The colour choice for a new Gruppe (the same as in its window).
#[component]
pub fn ColorChoice(color: RwSignal<u8>) -> impl IntoView {
    view! {
        <div class="gruppe-colors" role="radiogroup" aria-label="Farbe">
            {(0..OWN_COLORS_FROM)
                .map(|c| view! {
                    <button type="button" role="radio" class="color-pick state" aria-label=format!("Farbe {}", c + 1) aria-checked=move || (color.get() == c).to_string() style=format!("--c:{}", gruppe_color(c)) on:click=move |_| color.set(c)></button>
                })
                .collect_view()}
        </div>
        <label class="select-field own-color">
            <span class="swatch" style=move || format!("background:{}", gruppe_color(color.get().max(OWN_COLORS_FROM)))></span>
            <span class="grow">"Eigene Farbe"</span>
            <input type="color" aria-label="Eigene Farbe" on:change=move |e| if let Some(h) = crate::ui::theme::hue_of(&event_target_value(&e)) { color.set(own_color(h)) } />
        </label>
    }
}
