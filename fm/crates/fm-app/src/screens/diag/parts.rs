//! The parts of the panel: each a few tables made of the probes (what a part says about itself now), the timings (how often, median,
//! 95 %, worst) and the counters under its name.
use super::Snap;
use fm_diag::{HistogramSummary, Value};
use leptos::prelude::*;

/// A table with a heading: name, value.
pub fn table(title: &str, rows: Vec<(String, String)>) -> AnyView {
    if rows.is_empty() {
        return ().into_any();
    }
    view! {
        <section class="diag-table" aria-label=title.to_string()>
            <h3 class="list-heading">{title.to_string()}</h3>
            <dl>
                {rows.into_iter().map(|(k, v)| view! { <dt>{k}</dt><dd>{v}</dd> }).collect_view()}
            </dl>
        </section>
    }
    .into_any()
}

pub fn value(v: &Value) -> String {
    match v {
        Value::Int(n) => n.to_string(),
        Value::Float(f) if f.fract() == 0.0 => format!("{f}"),
        Value::Float(f) => format!("{f:.2}"),
        Value::Bool(b) => (if *b { "ja" } else { "nein" }).to_string(),
        Value::Text(t) => t.clone(),
    }
}

pub fn env_name(key: &str) -> String {
    match key {
        "browser" => "Browser",
        "os" => "System",
        "gpu" => "Grafik",
        "viewport" => "Fenster",
        "dpr" => "Pixeldichte",
        "cores" => "Kerne",
        "memory_gb" => "Speicher (GB)",
        "connection" => "Netz",
        "online" => "Online",
        "standalone" => "Als App installiert",
        "heap_mb" => "JS-Speicher (MB)",
        "uptime_s" => "Läuft seit (s)",
        "diagnose" => "Diagnose-Modus",
        other => other,
    }
    .to_string()
}

/// What a probe said, as rows.
fn probe(s: &Snap, name: &str) -> Vec<(String, String)> {
    match s.report.probes.get(name) {
        Some(serde_json::Value::Object(o)) => o
            .iter()
            .map(|(k, v)| {
                let shown = match v {
                    serde_json::Value::Bool(b) => (if *b { "ja" } else { "nein" }).to_string(),
                    serde_json::Value::String(t) => t.clone(),
                    other => other.to_string(),
                };
                (probe_name(k), shown)
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// What the parts call their numbers, in German (the report keeps the plain keys).
fn probe_name(key: &str) -> String {
    match key {
        "remote" => "Echte Aktion",
        "live" => "Verbunden",
        "waiting" => "Änderungen warten",
        "asking" => "Wird nachgefragt",
        "cursor" => "Stand des Logs",
        "sheets_open" => "Blätter geladen",
        "online" => "Gerade online",
        "in_lauf" => "In einem Lauf",
        "gebiete" => "Gebiete",
        "gruppen" => "Gruppen",
        "laeufe" => "Läufe",
        "laeufe_active" => "Läufe unterwegs",
        "grants" => "Rechte",
        "gebiete_held" => "Gebiete mit Häusern",
        "being_made" => "Werden ermittelt",
        "unusable" => "Unbrauchbar",
        "houses" => "Häuser",
        "street_pieces" => "Straßenstücke",
        "layers" => "Ebenen",
        "sources" => "Quellen",
        "tiles" => "Kacheln geladen",
        "zoom" => "Zoom",
        "version" => "MapLibre",
        "loaded" => "Stil geladen",
        other => other,
    }
    .to_string()
}

fn ms(x: f64) -> String {
    if x >= 1000.0 {
        format!("{:.1} s", x / 1000.0).replace('.', ",")
    } else {
        format!("{} ms", x.round())
    }
}

fn shown(name: &str, h: &HistogramSummary) -> String {
    if name.ends_with("_ms") {
        format!("{}× · Median {} · 95 % {} · max {}", h.count, ms(h.p50), ms(h.p95), ms(h.max))
    } else if name.ends_with(".bytes") {
        format!("{}× · Median {} kB · max {} kB", h.count, (h.p50 / 1000.0).round(), (h.max / 1000.0).round())
    } else {
        format!("{}× · Median {} · max {}", h.count, h.p50.round(), h.max.round())
    }
}

/// Timings and counters under these prefixes.
/// Rows of a table: name, value.
type Rows = Vec<(String, String)>;

fn metrics(s: &Snap, prefixes: &[&str]) -> (Rows, Rows) {
    let ours = |k: &str| prefixes.iter().any(|p| k.starts_with(p));
    let timings = s.report.histograms.iter().filter(|(k, _)| ours(k)).map(|(k, h)| (k.clone(), shown(k, h))).collect();
    let counts = s.report.counters.iter().filter(|(k, _)| ours(k)).map(|(k, n)| (k.clone(), n.to_string())).collect();
    (timings, counts)
}

fn part(s: &Snap, probes: &[(&str, &str)], prefixes: &[&str], empty: &str) -> impl IntoView {
    let (timings, counts) = metrics(s, prefixes);
    let none = timings.is_empty() && counts.is_empty() && probes.iter().all(|(p, _)| probe(s, p).is_empty());
    view! {
        {probes.iter().map(|(p, title)| table(title, probe(s, p))).collect_view()}
        {table("Zeiten", timings)}
        {table("Zähler", counts)}
        {none.then(|| view! { <p class="body muted">{empty.to_string()}</p> })}
    }
}

pub fn engine(s: &Snap) -> impl IntoView {
    part(s, &[("engine", "Straßen-Engine")], &["engine."], "Noch kein Gebiet geöffnet.")
}

pub fn sync(s: &Snap) -> impl IntoView {
    part(s, &[("sync", "Abgleich"), ("aktion", "Aktion auf dem Gerät")], &["sync.", "store."], "Noch nichts abgeglichen.")
}

pub fn net(s: &Snap) -> impl IntoView {
    part(s, &[], &["net."], "Noch keine Anfrage an den Server (die Probe-Aktion läuft ganz auf dem Gerät).")
}

pub fn map(s: &Snap) -> impl IntoView {
    let mut now = Vec::new();
    if let Some((fps, worst)) = s.fps {
        now.push(("Bilder pro Sekunde".to_string(), format!("{}", fps.round())));
        now.push(("Langsamstes Bild (5 s)".to_string(), ms(worst)));
    }
    if s.heap.1 > 0.0 {
        now.push(("JS-Speicher".to_string(), format!("{} von {} MB", (s.heap.0 / 1e6).round(), (s.heap.1 / 1e6).round())));
    }
    view! {
        {table("Jetzt", now)}
        {part(s, &[("map", "Karte")], &["map.", "page."], "")}
    }
}

pub fn marking(s: &Snap) -> impl IntoView {
    let steps: Vec<(String, String)> = s
        .report
        .breadcrumbs
        .iter()
        .rev()
        .take(20)
        .map(|b| {
            (
                crate::model::overview::clock(b.t, -(js_sys::Date::new_0().get_timezone_offset() as i64)),
                b.n.map_or_else(|| b.step.clone(), |n| format!("{} ({n})", b.step)),
            )
        })
        .collect();
    view! {
        {part(s, &[], &["marking."], "Noch nichts markiert.")}
        {table("Letzte Schritte", steps)}
    }
}
