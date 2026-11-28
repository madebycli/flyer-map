//! The map on the screen. It owns no data: what it draws comes from the core and the interface state, and what a finger does goes back as a
//! tap (a point) or a stroke (a line of points).
use super::{
    bridge::{self, MlMap},
    layers,
    paint::{Marked, Painted},
};
use crate::{
    app::state::{Camera, Ui},
    core::Core,
};
use fm_field::LngLat;
use leptos::{html, prelude::*, task::spawn_local};
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::{closure::Closure, JsCast};

struct Held {
    map: MlMap,
    painted: Painted,
    sel: Marked,
    hint: Marked,
}

thread_local! {
    static MAP: RefCell<Option<Held>> = const { RefCell::new(None) };
}

fn with<T>(f: impl FnOnce(&mut Held) -> T) -> Option<T> {
    MAP.with(|m| m.borrow_mut().as_mut().map(f))
}

/// Metres per screen pixel where the map looks now.
pub fn view_scale() -> f64 {
    with(|h| {
        let v = bridge::view(&h.map).to_vec();
        crate::app::tools::metres_per_px(v[1], v[2])
    })
    .unwrap_or(1.0)
}

fn colors(dark: bool) -> &'static layers::Colors {
    if dark {
        &layers::DARK
    } else {
        &layers::LIGHT
    }
}

fn install(map: &MlMap, dark: bool) {
    for (id, spec) in layers::sources() {
        let _ = bridge::add_source(map, id, &spec.to_string());
    }
    for layer in layers::layers(colors(dark)) {
        let _ = bridge::add_layer(map, &layer.to_string());
    }
}

fn listen(map: &MlMap, name: &str, f: impl FnMut() + 'static) {
    let c = Closure::<dyn FnMut()>::new(f);
    bridge::on(map, name, c.as_ref().unchecked_ref());
    c.forget();
}

/// The streets of the made-up place around what is on screen (the base map of the try-out mode).
fn base_streets(map: &MlMap) {
    let size = bridge::size(map).to_vec();
    let (w, h) = (size[0], size[1]);
    let zoom = bridge::view(map).get_index(2);
    if zoom < 12.5 {
        bridge::set_data(map, layers::BASE, &layers::lines(&[]));
        return;
    }
    let corners: Vec<[f64; 2]> = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)]
        .iter()
        .map(|(x, y)| {
            let p = bridge::unproject(map, *x, *y).to_vec();
            [p[0], p[1]]
        })
        .collect();
    let b = fm_field::geo::Bounds::of(&corners);
    bridge::set_data(map, layers::BASE, &layers::lines(&fm_maps::made_up::streets([b.min[1], b.min[0], b.max[1], b.max[0]])));
}

#[component]
pub fn MapView(core: Core, ui: Ui, #[prop(into)] on_tap: Callback<(LngLat, f64)>, #[prop(into)] on_stroke: Callback<Vec<LngLat>>) -> impl IntoView {
    let host = NodeRef::<html::Div>::new();
    let epoch = RwSignal::new(0u32);
    let stroke = RwSignal::new(Vec::<LngLat>::new());
    let dark = Memo::new(move |_| ui.dark.get());

    Effect::new(move |_| {
        let Some(el) = host.get() else { return };
        let el: web_sys::HtmlElement = el.unchecked_into();
        spawn_local(async move {
            if bridge::load().await.is_err() {
                ui.say("Die Karte konnte nicht geladen werden.");
                return;
            }
            let Ok(map) = bridge::create(&el, &layers::style(colors(dark.get_untracked())), 13.006, 51.2015, 15.4) else { return };
            listen(&map, "style.load", move || {
                with(|h| {
                    install(&h.map, dark.get_untracked());
                    h.painted.forget();
                    h.sel.forget();
                    h.hint.forget();
                    base_streets(&h.map);
                });
                epoch.update(|e| *e += 1);
            });
            listen(&map, "moveend", move || {
                with(|h| base_streets(&h.map));
            });
            let tap = Closure::<dyn FnMut(f64, f64)>::new(move |x: f64, y: f64| {
                let point = with(|h| {
                    let p = bridge::unproject(&h.map, x, y).to_vec();
                    let v = bridge::view(&h.map).to_vec();
                    ([p[0], p[1]], crate::app::tools::metres_per_px(p[1], v[2]))
                });
                if let Some(point) = point {
                    on_tap.run(point);
                }
            });
            bridge::on(&map, "click", tap.as_ref().unchecked_ref());
            tap.forget();
            wire_strokes(&map, ui, stroke, on_stroke);
            MAP.with(|m| *m.borrow_mut() = Some(Held { map, painted: Painted::default(), sel: Marked::default(), hint: Marked::default() }));
        });
    });

    // the scheme changed: a new style, then everything again
    Effect::new(move |first: Option<()>| {
        let d = dark.get();
        if first.is_some() {
            with(|h| bridge::set_style(&h.map, &layers::style(colors(d))));
        }
    });

    // the Gebiete
    Effect::new(move |_| {
        epoch.track();
        let working = ui.working.get();
        let data = core.read(|i| layers::areas(i.device.world(), working.as_ref()));
        if let Some(data) = data {
            with(|h| bridge::set_data(&h.map, layers::AREAS, &data));
        }
    });

    // the houses and streets of the Gebiet being worked in
    Effect::new(move |_| {
        epoch.track();
        let ground = ui.working.get().and_then(|g| core.ground(&g));
        let empty = fm_field::Field::default();
        let field = ground.as_ref().map(|g| &g.field).unwrap_or(&empty);
        with(|h| {
            h.painted.forget();
            bridge::clear_state(&h.map, layers::HOUSES);
            bridge::clear_state(&h.map, layers::DOTS);
            bridge::clear_state(&h.map, layers::STREETS);
            bridge::set_data(&h.map, layers::STREETS, &layers::streets(field));
            bridge::set_data(&h.map, layers::HOUSES, &layers::houses(field));
            bridge::set_data(&h.map, layers::DOTS, &layers::dots(field));
            h.sel.forget();
            h.hint.forget();
        });
    });

    // the colours: every change the device knows of
    Effect::new(move |_| {
        epoch.track();
        let Some(g) = ui.working.get() else { return };
        let Some(ground) = core.ground(&g) else { return };
        let keys = ground.field.houses.iter().map(|h| h.key.clone()).chain(ground.field.streets.iter().map(|s| s.key.clone()));
        let wanted: Vec<_> = core.read(|i| keys.map(|k| (k.clone(), i.device.status(&g, &k))).collect()).unwrap_or_default();
        with(|h| h.painted.paint(&h.map, wanted.into_iter()));
    });

    // the house of the open sheet, and the start of a walk
    Effect::new(move |_| {
        epoch.track();
        let (sel, hint) = (ui.selected.get(), ui.walk_from.get());
        with(|h| {
            h.sel.set(&h.map, "sel", sel);
            h.hint.set(&h.map, "hint", hint);
        });
    });

    // a drawing or a stroke in progress
    Effect::new(move |_| {
        epoch.track();
        let live = stroke.get();
        let data = match ui.drawing.get() {
            Some(points) => layers::ink(&points, true, true),
            None => layers::ink(&live, ui.tool.get() == crate::app::state::Tool::Lasso, false),
        };
        with(|h| bridge::set_data(&h.map, layers::INK, &data));
    });

    // one finger draws with Wischen and Lasso; otherwise it moves the map
    Effect::new(move |_| {
        epoch.track();
        let pan = !ui.tool.get().strokes() || ui.drawing.with(Option::is_some);
        with(|h| bridge::drag_pan(&h.map, pan));
    });

    Effect::new(move |_| {
        epoch.track();
        let Some(cam) = ui.camera.get() else { return };
        if with(|_| ()).is_none() {
            return;
        }
        // keep what is shown clear of the bars, the rail, the list panel and a sheet
        let (form, list, sheet, busy) =
            (ui.form.get_untracked(), ui.studio.get_untracked(), ui.place.with_untracked(Option::is_some), ui.working.with_untracked(Option::is_some));
        let (left, right, bottom) = match form {
            crate::app::state::Form::Phone => (
                16.0,
                16.0,
                if sheet {
                    400.0
                } else if busy {
                    190.0
                } else {
                    150.0
                },
            ),
            _ => (if list { 96.0 + 392.0 } else { 120.0 }, if sheet { 440.0 } else { 80.0 }, if busy { 150.0 } else { 60.0 }),
        };
        with(|h| match cam {
            Camera::Fit([w, s, e, n]) => bridge::fit(&h.map, w, s, e, n, 150.0, right, bottom, left, true),
            Camera::ZoomIn => bridge::zoom_by(&h.map, 1.0),
            Camera::ZoomOut => bridge::zoom_by(&h.map, -1.0),
            Camera::North => bridge::reset_north(&h.map),
        });
        ui.camera.set(None);
    });

    view! { <div class="map" node_ref=host></div> }
}

/// One finger draws a stroke while a stroke tool is in the hand; a second finger gives the map back (pinch and pan).
fn wire_strokes(map: &MlMap, ui: Ui, stroke: RwSignal<Vec<LngLat>>, on_stroke: Callback<Vec<LngLat>>) {
    let canvas = bridge::canvas(map);
    let fingers = Rc::new(std::cell::Cell::new(0i32));
    let at = move |e: &web_sys::PointerEvent| -> Option<LngLat> {
        with(|h| {
            let rect = bridge::canvas(&h.map).get_bounding_client_rect();
            let p = bridge::unproject(&h.map, f64::from(e.client_x()) - rect.left(), f64::from(e.client_y()) - rect.top()).to_vec();
            [p[0], p[1]]
        })
    };
    let active = move || ui.tool.get_untracked().strokes() && ui.drawing.with_untracked(Option::is_none);
    let down = {
        let fingers = fingers.clone();
        Closure::<dyn FnMut(web_sys::PointerEvent)>::new(move |e: web_sys::PointerEvent| {
            fingers.set(fingers.get() + 1);
            if !active() || e.button() != 0 {
                return;
            }
            if fingers.get() > 1 {
                stroke.set(Vec::new());
                with(|h| bridge::drag_pan(&h.map, true));
                return;
            }
            if let Some(p) = at(&e) {
                stroke.set(vec![p]);
            }
        })
    };
    let moved = Closure::<dyn FnMut(web_sys::PointerEvent)>::new(move |e: web_sys::PointerEvent| {
        if !active() || stroke.with_untracked(Vec::is_empty) {
            return;
        }
        if let Some(p) = at(&e) {
            stroke.update(|s| s.push(p));
        }
    });
    let up = {
        let fingers = fingers.clone();
        Closure::<dyn FnMut(web_sys::PointerEvent)>::new(move |_e: web_sys::PointerEvent| {
            fingers.set((fingers.get() - 1).max(0));
            let line = stroke.get_untracked();
            if line.is_empty() {
                return;
            }
            stroke.set(Vec::new());
            if fingers.get() == 0 {
                with(|h| bridge::drag_pan(&h.map, !ui.tool.get_untracked().strokes()));
            }
            if line.len() >= 2 {
                on_stroke.run(line);
            }
        })
    };
    for (name, f) in [("pointerdown", &down), ("pointermove", &moved), ("pointerup", &up), ("pointercancel", &up)] {
        let _ = canvas.add_event_listener_with_callback(name, f.as_ref().unchecked_ref());
    }
    down.forget();
    moved.forget();
    up.forget();
}
