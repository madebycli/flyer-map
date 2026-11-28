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
                <IconButton icon=IconName::Plus label="Näher" on_click=move |()| ui.camera.set(Some(Camera::ZoomIn)) />
                <IconButton icon=IconName::Minus label="Weiter weg" on_click=move |()| ui.camera.set(Some(Camera::ZoomOut)) />
                <ToolbarSep />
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

/// The bottom of the screen while working in a Gebiet: the status, a step back, the tool.
#[component]
pub fn WorkBar(core: Core, ui: Ui) -> impl IntoView {
    let may_mark = Signal::derive(move || {
        let g = ui.working.get();
        core.read(|i| g.as_ref().is_some_and(|g| i.device.may(Action::Mark, g, crate::core::now()))).unwrap_or(false)
    });
    let paint = move |s: Status, label: &'static str, icon: IconName, tone: Tone| {
        view! {
            <Button
                label=label
                icon=icon
                tone=tone
                pressed=Signal::derive(move || ui.paint.get() == s)
                on_click=move |()| {
                    ui.paint.set(s);
                    if ui.tool.get_untracked() == Tool::Look {
                        ui.tool.set(Tool::Tap);
                    }
                }
            />
        }
    };
    let choice = move |tool: Tool| FabChoice {
        icon: tool_icon(tool),
        label: tool_name(tool),
        current: Signal::derive(move || ui.tool.get() == tool),
        on_pick: Callback::new(move |()| {
            ui.tool.set(tool);
            ui.walk_from.set(None);
            ui.say(tool_hint(tool));
        }),
    };
    let tools = move || {
        let mut v = vec![choice(Tool::Look)];
        if may_mark.get_untracked() {
            v.extend([choice(Tool::Tap), choice(Tool::Brush), choice(Tool::Walk), choice(Tool::Lasso)]);
        }
        v
    };
    view! {
        <div class="workbar">
            <Show when=move || may_mark.get()>
                <Toolbar label="Markieren" vibrant=true>
                    <div class="paint">
                        {paint(Status::Completed, "Erledigt", IconName::Check, Tone::Done)}
                        {paint(Status::Later, "Später", IconName::Later, Tone::Later)}
                        {paint(Status::NotDeliverable, "Geht nicht", IconName::Blocked, Tone::Nope)}
                    </div>
                    <ToolbarSep />
                    <IconButton icon=IconName::Undo label="Zurücknehmen" disabled=Signal::derive(move || ui.undo.with(Vec::is_empty)) on_click=move |()| actions::undo(core, ui) />
                </Toolbar>
            </Show>
            <span class="grow"></span>
            {move || {
                may_mark.track();
                view! {
                    <FabMenu
                        icon=Signal::derive(move || tool_icon(ui.tool.get()))
                        label=Signal::derive(move || format!("Werkzeug: {}", tool_name(ui.tool.get())))
                        open=ui.mode_menu
                        size=FabSize::M
                        tone=FabTone::Primary
                        choices=tools()
                    />
                }
            }}
        </div>
    }
}

/// The bottom of the screen while not working in a Gebiet: drawing a new one, for those who may.
#[component]
pub fn IdleBar(core: Core, ui: Ui) -> impl IntoView {
    let may_draw = Signal::derive(move || core.read(|i| crate::app::rights::may_draw(&i.device, crate::core::now())).unwrap_or(false));
    view! {
        <div class="workbar">
            <span class="grow"></span>
            // on a wide screen the Studio column offers it already
            <Show when=move || may_draw.get() && !(ui.wide.get() && ui.studio.get())>
                <Fab
                    icon=IconName::Pen
                    label="Gebiet zeichnen"
                    size=FabSize::M
                    tone=FabTone::Primary
                    extended=Signal::derive(move || ui.wide.get())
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
