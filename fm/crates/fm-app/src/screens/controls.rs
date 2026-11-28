//! The controls over the map: the rail at the side (zoom, north, everything), the marking bar at the bottom (the status the tools set, and a
//! step back), the mode button (which tool is in the hand), and the bar while a Gebiet is being drawn.
use crate::{
    app::{
        actions,
        state::{Camera, Place, Tool, Ui},
    },
    core::Core,
    ui::*,
};
use fm_domain::{Action, Status};
use leptos::prelude::*;

#[component]
pub fn Rail(core: Core, ui: Ui) -> impl IntoView {
    let all = move |()| {
        let rings: Vec<[f64; 2]> =
            core.peek(|i| i.device.world().gebiete.values().filter(|h| !h.deleted).flat_map(|h| h.value.ring.clone()).collect()).unwrap_or_default();
        let b = fm_field::geo::Bounds::of(&rings);
        if !b.is_empty() {
            ui.camera.set(Some(Camera::Fit([b.min[0], b.min[1], b.max[0], b.max[1]])));
        }
    };
    view! {
        <div class="rail">
            <Toolbar kind=ToolbarKind::Upright label="Karte">
                // a phone zooms with two fingers
                <Show when=move || ui.form.get() != crate::app::state::Form::Phone>
                    <IconButton icon=IconName::Plus label="Näher" on_click=move |()| ui.camera.set(Some(Camera::ZoomIn)) />
                    <IconButton icon=IconName::Minus label="Weiter weg" on_click=move |()| ui.camera.set(Some(Camera::ZoomOut)) />
                    <ToolbarSep />
                </Show>
                <IconButton icon=IconName::Compass label="Norden oben" on_click=move |()| ui.camera.set(Some(Camera::North)) />
                <IconButton icon=IconName::Fit label="Alle Gebiete zeigen" on_click=all />
            </Toolbar>
        </div>
    }
}

fn tool_icon(tool: Tool) -> IconName {
    match tool {
        Tool::Look => IconName::Eye,
        Tool::Tap => IconName::Tap,
        Tool::Brush => IconName::Brush,
        Tool::Walk => IconName::Route,
        Tool::Lasso => IconName::Lasso,
    }
}

pub fn tool_name(tool: Tool) -> &'static str {
    match tool {
        Tool::Look => "Ansehen",
        Tool::Tap => "Tippen",
        Tool::Brush => "Wischen",
        Tool::Walk => "Strecke",
        Tool::Lasso => "Lasso",
    }
}

/// What the tool in the hand does, in one line (shown while it is new).
pub fn tool_hint(tool: Tool) -> &'static str {
    match tool {
        Tool::Look => "Antippen zeigt ein Haus oder Gebiet",
        Tool::Tap => "Ein Haus antippen setzt es, nochmal antippen nimmt es zurück",
        Tool::Brush => "Mit einem Finger über die Häuser wischen, mit zwei die Karte bewegen",
        Tool::Walk => "Erstes und letztes Haus einer Straße antippen",
        Tool::Lasso => "Eine Schlinge um die Häuser ziehen",
    }
}

/// The key that chooses a tool (desktop), shown in its tooltip.
pub fn tool_key(tool: Tool) -> &'static str {
    match tool {
        Tool::Look => "A",
        Tool::Tap => "T",
        Tool::Brush => "W",
        Tool::Walk => "S",
        Tool::Lasso => "L",
    }
}

fn pick_tool(ui: Ui, tool: Tool) {
    ui.tool.set(tool);
    ui.walk_from.set(None);
    ui.say(tool_hint(tool));
}

/// Working in a Gebiet: which Gebiet and how far, the status the tools set (with its words), the tool (with its name), a step back. Every
/// control says what it does; nothing is hidden behind a symbol. On a phone it is docked at the bottom, on a tablet or desktop it floats.
#[component]
pub fn WorkBar(core: Core, ui: Ui) -> impl IntoView {
    let may_mark = Signal::derive(move || {
        let g = ui.working.get();
        core.read(|i| g.as_ref().is_some_and(|g| i.device.may(Action::Mark, g, crate::core::now()))).unwrap_or(false)
    });
    let name = Memo::new(move |_| {
        let g = ui.working.get();
        core.read(|i| g.as_ref().and_then(|g| i.device.world().gebiet(g).map(|x| x.name.clone()))).flatten().unwrap_or_default()
    });
    let progress = Memo::new(move |_| {
        let Some(g) = ui.working.get() else { return 0 };
        let houses = core.ground(&g).map_or(0, |gr| gr.field.houses.len() as u32);
        core.read(|i| crate::model::overview::Progress::of(&i.device.tally(&g), houses).percent()).unwrap_or(0)
    });
    let paint = move |s: Status, label: &'static str, key: &'static str, icon: IconName, tone: Tone| {
        view! {
            <button
                type="button"
                class=format!("btn state paint-btn{}", tone.class())
                title=format!("{label} ({key})")
                aria-pressed=move || (ui.paint.get() == s).to_string()
                on:click=move |_| {
                    ui.paint.set(s);
                    if ui.tool.get_untracked() == Tool::Look {
                        ui.tool.set(Tool::Tap);
                    }
                }
            >
                <Icon name=icon />
                <span>{label}</span>
            </button>
        }
    };
    let tools = [Tool::Tap, Tool::Brush, Tool::Walk, Tool::Lasso, Tool::Look];
    let tool_button = move |tool: Tool| {
        view! {
            <button
                type="button"
                class="tool-btn state"
                role="radio"
                title=format!("{} ({}): {}", tool_name(tool), tool_key(tool), tool_hint(tool))
                aria-checked=move || (ui.tool.get() == tool).to_string()
                on:click=move |_| pick_tool(ui, tool)
            >
                <Icon name=tool_icon(tool) />
                <span>{tool_name(tool)}</span>
            </button>
        }
    };
    let leave = move |()| actions::stop_working(core, ui);
    view! {
        <div class="workdock">
        <div class="workbar" role="region" aria-label="Markieren">
            <div class="work-head">
                <button type="button" class="work-gebiet state" title="Blatt des Gebiets" on:click=move |_| {
                    if let Some(g) = ui.working.get_untracked() {
                        ui.show(Place::Gebiet(g));
                    }
                }>
                    <Ring value=progress meter=Meter::Done />
                    <span class="title-s">{move || name.get()}</span>
                </button>
                <span class="grow"></span>
                <Show when=move || may_mark.get()>
                    <Button
                        label="Zurück"
                        tone=Tone::Tonal
                        icon=IconName::Undo
                        disabled=Signal::derive(move || ui.undo.with(Vec::is_empty))
                        on_click=move |()| actions::undo(core, ui)
                    />
                </Show>
                <Button label="Fertig" tone=Tone::Text icon=IconName::Exit on_click=leave />
            </div>
            <Show when=move || may_mark.get() fallback=|| view! { <p class="work-note body muted">"Nur ansehen: tippe auf ein Haus für seine Hinweise."</p> }>
                <div class="work-row">
                    <div class="paint" role="group" aria-label="Status, den die Werkzeuge setzen">
                        {paint(Status::Completed, "Erledigt", "1", IconName::Check, Tone::Done)}
                        {paint(Status::Later, "Später", "2", IconName::Later, Tone::Later)}
                        {paint(Status::NotDeliverable, "Geht nicht", "3", IconName::Blocked, Tone::Nope)}
                    </div>
                    <span class="work-sep" aria-hidden="true"></span>
                    <div class="tools" role="radiogroup" aria-label="Werkzeug">{tools.map(tool_button).collect_view()}</div>
                </div>
            </Show>
        </div>
        </div>
    }
}

/// The bottom of the screen while not working in a Gebiet: drawing a new one, for those who may.
#[component]
pub fn IdleBar(core: Core, ui: Ui) -> impl IntoView {
    let may_draw = Signal::derive(move || core.read(|i| crate::app::rights::may_draw(&i.device, crate::core::now())).unwrap_or(false));
    view! {
        <div class="workbar idle">
            <span class="grow"></span>
            // where the list of Gebiete is open, it offers it already
            <Show when=move || may_draw.get() && !(ui.studio.get() && ui.studio_tab.get() == crate::app::state::StudioTab::Gebiete)>
                <Fab
                    icon=IconName::Pen
                    label="Gebiet zeichnen"
                    tone=FabTone::Primary
                    extended=true
                    on_click=move |()| {
                        ui.close();
                        ui.drawing.set(Some(Vec::new()));
                    }
                />
            </Show>
        </div>
    }
}

/// While a Gebiet is drawn: the corners so far, one back, give up, done.
#[component]
pub fn DrawBar(ui: Ui) -> impl IntoView {
    let count = Signal::derive(move || ui.drawing.with(|d| d.as_ref().map_or(0, Vec::len)));
    view! {
        <div class="drawbar">
            <div class="banner quiet draw-hint" role="status">
                <Icon name=IconName::Polygon />
                <span class="grow">
                    {move || match count.get() {
                        0 => "Tippe auf die Karte, um die erste Ecke zu setzen".to_string(),
                        1 | 2 => format!("{} Ecken. Mindestens drei.", count.get()),
                        n => format!("{n} Ecken. Fertig, wenn das Gebiet umrandet ist."),
                    }}
                </span>
            </div>
            <Toolbar label="Gebiet zeichnen" vibrant=true>
                <IconButton
                    icon=IconName::Undo
                    label="Letzte Ecke weg"
                    disabled=Signal::derive(move || count.get() == 0)
                    on_click=move |()| ui.drawing.update(|d| {
                        if let Some(p) = d {
                            p.pop();
                        }
                    })
                />
                <Button label="Abbrechen" tone=Tone::Text on_click=move |()| ui.drawing.set(None) />
                <Button label="Fertig" tone=Tone::Filled icon=IconName::Check disabled=Signal::derive(move || count.get() < 3) on_click=move |()| {
                    ui.show(Place::SaveDrawing);
                    // the drawing beside the sheet, not under it
                    if let Some(points) = ui.drawing.get_untracked() {
                        let b = fm_field::geo::Bounds::of(&points);
                        ui.camera.set(Some(crate::app::state::Camera::Fit([b.min[0], b.min[1], b.max[0], b.max[1]])));
                    }
                } />
            </Toolbar>
        </div>
    }
}
