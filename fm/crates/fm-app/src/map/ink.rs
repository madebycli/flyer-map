//! The ink of the finger tools, as in v5: drawn on a canvas of its own in screen pixels over the map, not as a map layer. A map layer draws
//! a wide see-through line as separate pieces (fans, dark overlaps) and cannot fill a loop that crosses itself (it came out torn, Plan 064
//! B2); one canvas path is one shape. Lasso: filled even-odd (the rule `fm_field::geo::contains` chooses the houses by) in the accent colour
//! (U10). Wischen: a highlighter as wide as the houses it reaches, in the colour of the status it sets (B4). And the ring where a finger has
//! just been taken by a drawing tool.
use super::{
    bridge::{self, MlMap},
    layers,
    view::with,
};
use crate::app::state::{Tool, Ui};
use fm_domain::Status;
use fm_field::LngLat;
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, CanvasWindingRule, Element, HtmlCanvasElement, HtmlElement};

/// How long a lifted stroke of Wischen takes to fade (its CSS transition, and a little more).
const FADE_MS: u64 = 700;

/// What the ink shows.
pub enum Ink<'a> {
    Nothing,
    /// A loop being drawn.
    Lasso(&'a [LngLat]),
    /// A stroke being drawn: the CSS variable of its colour, its width in px.
    Stroke(&'a [LngLat], &'a str, f64),
}

/// The element the map lives in (the ink and the ring are laid over it).
fn host(map: &MlMap) -> Option<Element> {
    bridge::canvas(map).parent_element()
}

fn colour(of: &Element, var: &str, or: &str) -> String {
    web_sys::window()
        .and_then(|w| w.get_computed_style(of).ok().flatten())
        .and_then(|s| s.get_property_value(var).ok())
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| or.to_string())
}

fn canvas(host: &Element, make: bool) -> Option<HtmlCanvasElement> {
    if let Ok(Some(el)) = host.query_selector(":scope > canvas.fm-ink") {
        return el.dyn_into().ok();
    }
    if !make {
        return None;
    }
    let el: HtmlCanvasElement = web_sys::window()?.document()?.create_element("canvas").ok()?.dyn_into().ok()?;
    el.set_class_name("fm-ink");
    let _ = el.set_attribute("aria-hidden", "true");
    let _ = host.append_child(&el);
    Some(el)
}

/// Draw the ink (or clear it).
pub fn draw(map: &MlMap, ink: Ink) {
    let Some(host) = host(map) else { return };
    let points: &[LngLat] = match &ink {
        Ink::Nothing => &[],
        Ink::Lasso(p) | Ink::Stroke(p, ..) => p,
    };
    let Some(el) = canvas(&host, !points.is_empty()) else { return };
    // a stroke of Wischen, lifted: it stays a moment and fades (as in v5), the colours of the houses take over
    if points.is_empty() && el.get_attribute("data-ink").as_deref() == Some("stroke") {
        let _ = el.set_attribute("data-ink", "fading");
        let _ = HtmlElement::style(&el).set_property("opacity", "0");
        let _ = el.class_list().add_1("fading");
        let later = el.clone();
        leptos::prelude::set_timeout(
            move || {
                if later.get_attribute("data-ink").as_deref() == Some("fading") {
                    let _ = later.set_attribute("data-ink", "");
                    let _ = later.class_list().remove_1("fading");
                    if let Some(g) = later.get_context("2d").ok().flatten().and_then(|c| c.dyn_into::<CanvasRenderingContext2d>().ok()) {
                        g.clear_rect(0.0, 0.0, f64::from(later.width()), f64::from(later.height()));
                    }
                }
            },
            std::time::Duration::from_millis(FADE_MS),
        );
        return;
    }
    if points.is_empty() && el.get_attribute("data-ink").as_deref() == Some("fading") {
        return;
    }
    let _ = el.class_list().remove_1("fading");
    let _ = el.set_attribute("data-ink", if matches!(ink, Ink::Stroke(..)) && !points.is_empty() { "stroke" } else { "" });
    let (w, h) = (f64::from(host.client_width()), f64::from(host.client_height()));
    let dpr = web_sys::window().map_or(1.0, |w| w.device_pixel_ratio()).min(3.0);
    let (pw, ph) = ((w * dpr).round() as u32, (h * dpr).round() as u32);
    if el.width() != pw || el.height() != ph {
        el.set_width(pw);
        el.set_height(ph);
        let style = HtmlElement::style(&el);
        let _ = style.set_property("width", &format!("{w}px"));
        let _ = style.set_property("height", &format!("{h}px"));
    }
    let Some(g) = el.get_context("2d").ok().flatten().and_then(|c| c.dyn_into::<CanvasRenderingContext2d>().ok()) else { return };
    let _ = g.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);
    g.clear_rect(0.0, 0.0, w, h);
    let _ = HtmlElement::style(&el).set_property("opacity", "1");
    if points.is_empty() {
        return;
    }
    let screen: Vec<(f64, f64)> = points
        .iter()
        .map(|p| {
            let q = bridge::project(map, p[0], p[1]).to_vec();
            (q[0], q[1])
        })
        .collect();
    let path = || {
        g.begin_path();
        for (i, (x, y)) in screen.iter().enumerate() {
            if i == 0 {
                g.move_to(*x, *y);
            } else {
                g.line_to(*x, *y);
            }
        }
    };
    g.set_line_join("round");
    g.set_line_cap("round");
    match ink {
        Ink::Nothing => {}
        Ink::Stroke(_, var, width) => {
            // see-through as a whole (the canvas), so where the stroke crosses itself it is not darker
            let _ = HtmlElement::style(&el).set_property("opacity", "0.42");
            g.set_stroke_style_str(&colour(&host, var, "#2a7d3b"));
            g.set_line_width(width);
            path();
            if screen.len() == 1 {
                g.line_to(screen[0].0 + 0.01, screen[0].1);
            }
            g.stroke();
        }
        Ink::Lasso(_) => {
            let accent = colour(&host, "--primary", "#006b56");
            if screen.len() >= 3 {
                path();
                g.close_path();
                g.set_global_alpha(0.2);
                g.set_fill_style_str(&accent);
                g.fill_with_canvas_winding_rule(CanvasWindingRule::Evenodd);
                g.set_global_alpha(1.0);
            }
            if screen.len() >= 2 {
                g.set_stroke_style_str(&accent);
                g.set_line_width(3.0);
                path();
                g.stroke();
            }
        }
    }
}

/// The ring where a finger was just taken by a drawing tool (page coordinates), with a short buzz where the device has one.
pub fn arm(map: &MlMap, x: f64, y: f64) {
    let Some(host) = host(map) else { return };
    let ring: Option<HtmlElement> = match host.query_selector(":scope > .fm-arm") {
        Ok(Some(el)) => el.dyn_into().ok(),
        _ => web_sys::window().and_then(|w| w.document()).and_then(|d| d.create_element("div").ok()).and_then(|el| {
            el.set_class_name("fm-arm");
            let _ = el.set_attribute("aria-hidden", "true");
            let _ = host.append_child(&el);
            el.dyn_into().ok()
        }),
    };
    let Some(ring) = ring else { return };
    let r = host.get_bounding_client_rect();
    let style = HtmlElement::style(&ring);
    let _ = style.set_property("left", &format!("{}px", x - r.left()));
    let _ = style.set_property("top", &format!("{}px", y - r.top()));
    let classes = ring.class_list();
    let _ = classes.remove_1("on");
    let _ = ring.offset_width(); // start the animation again
    let _ = classes.add_1("on");
    if crate::platform::vibrate_on() {
        if let Some(w) = web_sys::window() {
            let _ = w.navigator().vibrate_with_duration(12);
        }
    }
}

/// The colour of a status, as the CSS variable the ink reads.
fn status_colour(status: Status) -> &'static str {
    match status {
        Status::Completed => "--done",
        Status::Later => "--later",
        Status::NotDeliverable => "--nope",
        Status::Open => "--outline",
    }
}

/// Keep the ink up to date: the corners of a Gebiet being drawn as a map layer; the lasso and Wischen on the canvas.
pub fn follow(ui: Ui, stroke: RwSignal<Vec<LngLat>>, epoch: RwSignal<u32>) {
    Effect::new(move |_| {
        epoch.track();
        let live = stroke.get();
        let (tool, free) = (ui.tool.get(), ui.drawing.with(Option::is_none));
        let (lasso, brush) = (free && tool == Tool::Lasso, free && tool == Tool::Brush);
        let data = match ui.drawing.get() {
            Some(points) => layers::ink(&points, true, true),
            None if lasso || brush => layers::ink(&[], false, false),
            None => layers::ink(&live, false, false),
        };
        let colour = status_colour(ui.paint.get());
        with(|h| {
            bridge::set_data(&h.map, layers::INK, &data);
            let ink = if brush {
                Ink::Stroke(&live, colour, 2.0 * ui.marking.get_untracked().brush.reach_px())
            } else if lasso {
                Ink::Lasso(&live)
            } else {
                Ink::Nothing
            };
            draw(&h.map, ink);
        });
    });
}
