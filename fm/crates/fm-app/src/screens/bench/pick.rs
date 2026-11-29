//! The choices of the unfolded bench, and the gesture that takes one: press a trigger, slide onto a choice, let go.
use super::{status_key, tool_key, PAINTS, TOOLS};
use crate::app::state::{Picker, Tool, Ui};
use fm_domain::Status;
use leptos::{ev, prelude::*, tachys::html::event::on};
use wasm_bindgen::JsCast;

/// How far a finger moves on a trigger before it is a slide and not a tap (CSS px).
const SLIDE_PX: f64 = 8.0;

/// A choice of the unfolded bench, as it is written on its element (`data-pick`).
pub(super) fn pick_code(p: Pick) -> String {
    match p {
        Pick::Paint(s) => format!("p{}", status_key(s)),
        Pick::Tool(t) => format!("t{}", tool_key(t)),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Pick {
    Paint(Status),
    Tool(Tool),
}

fn pick_of(code: &str) -> Option<Pick> {
    PAINTS.into_iter().map(Pick::Paint).chain(TOOLS.into_iter().map(Pick::Tool)).find(|p| pick_code(*p) == code)
}

/// Take a choice and fold back.
pub(super) fn take(ui: Ui, pick: Pick) {
    match pick {
        Pick::Paint(s) => {
            ui.paint.set(s);
            // a status is chosen to be set: looking alone would not set it
            if ui.tool.get_untracked() == Tool::Look {
                ui.tool.set(Tool::Tap);
            }
        }
        Pick::Tool(t) => {
            ui.tool.set(t);
            ui.walk.set(Vec::new());
        }
    }
    ui.picker.set(None);
    crate::platform::tick();
}

/// The choice under a point of the screen, if any.
fn pick_at(x: f64, y: f64) -> Option<Pick> {
    let el = document().element_from_point(x as f32, y as f32)?;
    let opt = el.closest("[data-pick]").ok()??;
    pick_of(&opt.get_attribute("data-pick")?)
}

/// A finger on a trigger: where it went down and whether it has slid yet.
#[derive(Clone, Copy)]
pub(super) struct Slide {
    x: f64,
    y: f64,
    slid: bool,
}

/// The pointer handlers of a trigger that unfolds `picker`: down unfolds, a slide shows the choice under the finger, letting go there takes
/// it. A tap without sliding leaves the row open for a second tap.
pub(super) fn trigger(ui: Ui, picker: Picker, slide: StoredValue<Option<Slide>>, hover: RwSignal<Option<String>>) -> impl leptos::attr::Attribute {
    let down = move |e: ev::PointerEvent| {
        if e.button() != 0 {
            return;
        }
        e.prevent_default();
        if let Some(t) = e.current_target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) {
            let _ = t.set_pointer_capture(e.pointer_id());
        }
        let open = ui.picker.get_untracked() == Some(picker);
        ui.picker.set(if open { None } else { Some(picker) });
        slide.set_value((!open).then_some(Slide { x: f64::from(e.client_x()), y: f64::from(e.client_y()), slid: false }));
    };
    let moved = move |e: ev::PointerEvent| {
        let Some(mut s) = slide.get_value() else { return };
        let (x, y) = (f64::from(e.client_x()), f64::from(e.client_y()));
        if !s.slid && (x - s.x).hypot(y - s.y) < SLIDE_PX {
            return;
        }
        s.slid = true;
        slide.set_value(Some(s));
        let under = pick_at(x, y).map(pick_code);
        if under != hover.get_untracked() {
            if under.is_some() {
                crate::platform::tick();
            }
            hover.set(under);
        }
    };
    let up = move |e: ev::PointerEvent| {
        let Some(s) = slide.get_value() else { return };
        slide.set_value(None);
        hover.set(None);
        if s.slid {
            match pick_at(f64::from(e.client_x()), f64::from(e.client_y())) {
                Some(p) => take(ui, p),
                // let go away from every choice: nothing is taken
                None => ui.picker.set(None),
            }
        }
    };
    let cancel = move |_: ev::PointerEvent| {
        slide.set_value(None);
        hover.set(None);
    };
    // a keyboard press (no pointer): unfold or fold
    let key = move |e: ev::MouseEvent| {
        if e.detail() == 0 {
            ui.picker.update(|p| *p = if *p == Some(picker) { None } else { Some(picker) });
        }
    };
    (on(ev::pointerdown, down), on(ev::pointermove, moved), on(ev::pointerup, up), on(ev::pointercancel, cancel), on(ev::click, key))
}
