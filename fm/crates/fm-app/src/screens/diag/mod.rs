//! The diagnostics panel (Plan 064 P1, as v5's): what is wrong in plain words first, then the parts one by one (engine, sync, network,
//! map, marking) and the log. It looks again every second while it is open; the frame rate is only measured then. A report leaves the
//! device only when the person copies or downloads it, and it holds no positions, names or ids (`fm_diag::redact`).
mod log;
mod parts;

use crate::{
    app::state::Ui,
    core::Core,
    diag::{self, findings},
    ui::*,
};
use fm_diag::{Finding, Level, Report};
use leptos::prelude::*;
use std::collections::BTreeMap;

/// What the panel shows: the report as of now, and the facts the findings came from.
#[derive(Clone)]
pub struct Snap {
    pub report: Report,
    pub fps: Option<(f64, f64)>,
    pub heap: (f64, f64),
}

fn facts(core: Core, report: &Report, fps: Option<(f64, f64)>, heap: (f64, f64)) -> findings::Facts {
    let (live, waiting) = core.peek(|i| (i.device.is_live(), i.device.waiting())).unwrap_or((false, 0));
    let online = web_sys::window().is_some_and(|w| w.navigator().on_line());
    findings::Facts {
        counters: report.counters.clone(),
        histograms: report.histograms.clone(),
        live,
        online,
        waiting,
        fps: fps.map(|f| f.0),
        heap: if heap.1 > 0.0 { heap.0 / heap.1 } else { 0.0 },
        storage: 0.0,
    }
}

/// Look now.
pub fn snap(core: Core) -> Option<Snap> {
    let fps = diag::sense::rate();
    let heap = diag::heap();
    let mut report = diag::with(|r| r.report(&diag::version(), diag::device(), Vec::new()))?;
    report.findings = findings::findings(&facts(core, &report, fps, heap));
    Some(Snap { report, fps, heap })
}

/// The whole report as text, with the findings (for copying and downloading).
pub fn report_text(core: Core) -> String {
    let fps = diag::sense::rate();
    let heap = diag::heap();
    let found =
        diag::with(|r| r.report(&diag::version(), BTreeMap::new(), Vec::new())).map(|r| findings::findings(&facts(core, &r, fps, heap))).unwrap_or_default();
    diag::report(&diag::version(), found)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Status,
    Engine,
    Sync,
    Netz,
    Karte,
    Markieren,
    Log,
}

pub fn level_icon(level: Level) -> IconName {
    match level {
        Level::Error => IconName::Blocked,
        Level::Warn => IconName::Warning,
        Level::Info | Level::Debug => IconName::Info,
    }
}

#[component]
pub fn Diagnose(core: Core, ui: Ui) -> impl IntoView {
    let now = RwSignal::new(snap(core));
    diag::sense::look(true);
    let tick = set_interval_with_handle(move || now.set(snap(core)), std::time::Duration::from_millis(1000)).ok();
    on_cleanup(move || {
        diag::sense::look(false);
        if let Some(t) = tick {
            t.clear();
        }
    });
    let tab = RwSignal::new(Tab::Status);
    let tabs = [
        (Tab::Status, "Status"),
        (Tab::Engine, "Engine"),
        (Tab::Sync, "Sync"),
        (Tab::Netz, "Netz"),
        (Tab::Karte, "Karte"),
        (Tab::Markieren, "Markieren"),
        (Tab::Log, "Log"),
    ];
    view! {
        <div class="stack diag">
            <div class="chips diag-tabs" data-strip="" role="tablist" aria-label="Bereiche">
                {tabs.into_iter().map(|(t, name)| view! {
                    <button type="button" role="tab" class="chip state" aria-selected=move || (tab.get() == t).to_string() on:click=move |_| tab.set(t)>{name}</button>
                }).collect_view()}
            </div>
            {move || {
                let Some(s) = now.get() else { return view! { <p class="body muted">"Die Diagnose ist nicht eingerichtet."</p> }.into_any() };
                match tab.get() {
                    Tab::Status => view! { <Status core=core ui=ui snap=s /> }.into_any(),
                    Tab::Engine => parts::engine(&s).into_any(),
                    Tab::Sync => parts::sync(&s).into_any(),
                    Tab::Netz => parts::net(&s).into_any(),
                    Tab::Karte => parts::map(&s).into_any(),
                    Tab::Markieren => parts::marking(&s).into_any(),
                    Tab::Log => view! { <log::Log events=s.report.events.clone() /> }.into_any(),
                }
            }}
        </div>
    }
}

fn finding_row(f: &Finding) -> impl IntoView {
    let class = match f.level {
        Level::Error => "diag-finding error",
        Level::Warn => "diag-finding warn",
        _ => "diag-finding",
    };
    view! {
        <li class=class>
            <Icon name=level_icon(f.level) />
            <span>{f.detail.clone()}</span>
        </li>
    }
}

#[component]
fn Status(core: Core, ui: Ui, snap: Snap) -> impl IntoView {
    let mode = RwSignal::new(diag::mode());
    let r = &snap.report;
    let errors = r.problems.iter().filter(|p| p.level == Level::Error).map(|p| p.count).sum::<u64>();
    let warns = r.problems.iter().filter(|p| p.level == Level::Warn).map(|p| p.count).sum::<u64>();
    let sync = r.probes.get("sync").cloned().unwrap_or_default();
    let sync_line = match (sync["live"].as_bool(), sync["waiting"].as_u64().unwrap_or(0)) {
        (Some(true), 0) => "verbunden, nichts wartet".to_string(),
        (Some(true), n) => format!("verbunden, {n} warten"),
        (_, n) => format!("nicht verbunden, {n} warten"),
    };
    let fps = snap.fps.map_or_else(|| "wird gemessen …".to_string(), |(f, w)| format!("{} fps, langsamstes Bild {} ms", f.round(), w.round()));
    let lines = vec![
        ("Sync", sync_line),
        ("Karte", fps),
        ("Fehler · Warnungen", format!("{errors} · {warns}")),
        ("Läuft seit", format!("{} s", diag::uptime_s().round())),
        ("Version", diag::version()),
    ];
    let env: Vec<(String, String)> = r.env.iter().map(|(k, v)| (parts::env_name(k), parts::value(v))).collect();
    view! {
        <ul class="diag-findings">{r.findings.iter().map(finding_row).collect_view()}</ul>
        {parts::table("Überblick", lines.into_iter().map(|(a, b)| (a.to_string(), b)).collect())}
        {parts::table("Gerät", env)}
        <ul class="list">
            <Switch
                label="Diagnose-Modus"
                support="Ausführliches Log und eine kleine Anzeige auf der Karte, auch nach dem Neuladen"
                on=mode
                on_change=move |v: bool| {
                    mode.set(v);
                    diag::set_mode(v);
                    ui.note(if v { "Diagnose-Modus an" } else { "Diagnose-Modus aus" });
                }
            />
        </ul>
        <ButtonGroup>
            <Button label="Bericht kopieren" tone=Tone::Filled icon=IconName::Clipboard on_click=move |()| {
                crate::platform::copy(report_text(core), move |ok| if ok { ui.note("Bericht kopiert") } else { ui.say("Kopieren ging nicht. Lade den Bericht herunter.") });
            } />
            <Button label="Herunterladen" tone=Tone::Tonal icon=IconName::Download on_click=move |()| {
                diag::download("flyer-map-diagnose.json", &report_text(core));
            } />
        </ButtonGroup>
        <p class="body-s muted">"Der Bericht enthält keine Orte, Namen oder Kennungen. Er verlässt das Gerät nur, wenn du ihn kopierst oder herunterlädst."</p>
    }
}

/// The readout on the map in diagnose mode (as v5): frame rate, sync, errors and warnings. A tap opens the panel.
#[component]
pub fn Readout(core: Core, ui: Ui) -> impl IntoView {
    let line = RwSignal::new(String::new());
    let bad = RwSignal::new(false);
    diag::sense::look(true);
    let look = move || {
        let fps = diag::sense::rate().map_or_else(|| "…".to_string(), |(f, _)| format!("{}", f.round()));
        let (live, waiting) = core.peek(|i| (i.device.is_live(), i.device.waiting())).unwrap_or((false, 0));
        let (errors, warns) = diag::with(|r| {
            let p = fm_diag::report::problems_of(r.events().iter());
            (
                p.iter().filter(|p| p.level == Level::Error).map(|p| p.count).sum::<u64>(),
                p.iter().filter(|p| p.level == Level::Warn).map(|p| p.count).sum::<u64>(),
            )
        })
        .unwrap_or((0, 0));
        let sync = match (live, waiting) {
            (true, 0) => "sync ✓".to_string(),
            (true, n) => format!("sync {n}↑"),
            (false, n) => format!("offline {n}"),
        };
        bad.set(errors > 0);
        line.set(format!("{fps} fps · {sync} · {errors}✕ {warns}!"));
    };
    look();
    let tick = set_interval_with_handle(look, std::time::Duration::from_millis(1000)).ok();
    on_cleanup(move || {
        diag::sense::look(false);
        if let Some(t) = tick {
            t.clear();
        }
    });
    view! {
        <button type="button" class="diag-readout state" class:bad=bad aria-label="Diagnose öffnen" on:click=move |_| ui.show(crate::app::state::Place::Diagnose)>
            {move || line.get()}
        </button>
    }
}
