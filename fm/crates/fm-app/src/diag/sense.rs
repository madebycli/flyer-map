//! What the page feels like: frames (only while someone looks), long tasks of the main thread and faults nobody caught (always, they
//! cost nothing until they happen).
use super::{frames, now, watch_errors, watch_long_tasks};
use fm_diag::Level;
use std::{cell::RefCell, collections::VecDeque};
use wasm_bindgen::prelude::*;

/// How far back the frame rate looks (ms).
const WINDOW_MS: f64 = 5000.0;

#[derive(Default)]
struct Frames {
    /// (when, gap to the frame before) of the last few seconds
    recent: VecDeque<(f64, f64)>,
    watchers: u32,
    hook: Option<Closure<dyn Fn(f64)>>,
}

thread_local! {
    static FRAMES: RefCell<Frames> = RefCell::new(Frames::default());
}

/// Long tasks and faults, from the start of the page.
pub fn watch() {
    let long = Closure::<dyn Fn(f64)>::new(|ms: f64| {
        fm_diag::count("page.longtask", 1);
        fm_diag::observe("page.longtask_ms", ms);
    });
    if watch_long_tasks(&long) {
        long.forget();
    }
    let fault = Closure::<dyn Fn(String, String, String)>::new(|kind: String, message: String, at: String| {
        fm_diag::count(&format!("error.{kind}"), 1);
        let text = fm_diag::redact::foreign_message(&message);
        fm_diag::emit(Level::Error, "error", Some(&format!("page.{kind}")), &text, &[("at", fm_diag::Value::from(at))]);
    });
    watch_errors(&fault);
    fault.forget();
}

/// Someone looks at the frame rate (the panel, the readout): count frames while anybody does.
pub fn look(on: bool) {
    FRAMES.with(|f| {
        let mut f = f.borrow_mut();
        let before = f.watchers;
        f.watchers = if on { f.watchers + 1 } else { f.watchers.saturating_sub(1) };
        match (before, f.watchers) {
            (0, n) if n > 0 => {
                let hook = Closure::<dyn Fn(f64)>::new(|gap: f64| frame(gap));
                frames(true, &hook);
                f.hook = Some(hook);
            }
            (b, 0) if b > 0 => {
                if let Some(hook) = f.hook.take() {
                    frames(false, &hook);
                }
                f.recent.clear();
            }
            _ => {}
        }
    });
}

fn frame(gap: f64) {
    let t = now();
    if gap > 32.0 {
        fm_diag::count("map.frame.over32", 1);
    }
    if gap > 100.0 {
        fm_diag::count("map.frame.over100", 1);
    }
    FRAMES.with(|f| {
        let mut f = f.borrow_mut();
        f.recent.push_back((t, gap));
        while f.recent.front().is_some_and(|(at, _)| t - at > WINDOW_MS) {
            f.recent.pop_front();
        }
    });
}

/// Frames per second and the slowest frame (ms) of the last seconds; `None` while nobody looks or too little was seen.
pub fn rate() -> Option<(f64, f64)> {
    FRAMES.with(|f| {
        let f = f.borrow();
        let (first, last) = (f.recent.front()?.0, f.recent.back()?.0);
        let span = last - first;
        if f.recent.len() < 5 || span < 500.0 {
            return None;
        }
        let fps = (f.recent.len() - 1) as f64 * 1000.0 / span;
        let worst = f.recent.iter().map(|(_, g)| *g).fold(0.0, f64::max);
        fm_diag::gauge("map.fps", fps.round());
        Some((fps, worst))
    })
}
