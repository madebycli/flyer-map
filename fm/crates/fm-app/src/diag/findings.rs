//! What is wrong, in plain German, first in the panel and the report (as v5's `findings.ts`): what is wrong, and what it means for the
//! work. Pure: worked out from the counters and a few facts, tested without a browser.
use fm_diag::{Finding, HistogramSummary, Level};
use std::collections::BTreeMap;

/// What the findings are worked out from.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    pub counters: BTreeMap<String, u64>,
    pub histograms: BTreeMap<String, HistogramSummary>,
    /// Connected to the server (or the try-out).
    pub live: bool,
    /// The browser says it has a network.
    pub online: bool,
    /// Edits waiting on the device.
    pub waiting: usize,
    /// Frames per second, while measured.
    pub fps: Option<f64>,
    /// Used share of the page's memory and of the site's storage (0..1, 0 = not known).
    pub heap: f64,
    pub storage: f64,
}

fn c(f: &Facts, name: &str) -> u64 {
    f.counters.get(name).copied().unwrap_or(0)
}

/// Prefix sum: all counters starting with `prefix`.
fn sum(f: &Facts, prefix: &str) -> u64 {
    f.counters.iter().filter(|(k, _)| k.starts_with(prefix)).map(|(_, v)| *v).sum()
}

fn sec(ms: f64) -> String {
    if ms < 1000.0 {
        format!("{} ms", ms.round())
    } else {
        format!("{:.1} s", ms / 1000.0).replace('.', ",")
    }
}

pub fn findings(f: &Facts) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut say = |level: Level, code: &str, text: String| out.push(Finding::new(level, code, &text));
    let faults = sum(f, "error.") + c(f, "app.fault");
    if faults > 0 {
        say(Level::Error, "app.errors", format!("{faults} unerwartete Fehler in der App. Details im Log (Stufe „Fehler“)."));
    }
    if c(f, "store.save.failed") > 0 {
        say(
            Level::Error,
            "store.failed",
            format!("Lokales Speichern ist {}× fehlgeschlagen (Speicher voll oder privater Modus?). Nicht gesendete Markierungen könnten bei einem Neustart verloren gehen.", c(f, "store.save.failed")),
        );
    }
    if c(f, "engine.ground.failed") + c(f, "engine.derive.failed") > 0 {
        say(Level::Error, "engine.failed", "Die Häuser eines Gebiets ließen sich nicht ermitteln. Straßen und Häuser fehlen dort auf der Karte.".into());
    }
    // the map source (Overpass) refused or did not answer: Gebiete stay without streets and houses until it is asked again
    let source = c(f, "map.source.failed") + sum(f, "net.POST extern.4xx") + sum(f, "net.POST extern.5xx");
    if source > 0 {
        say(
            Level::Error,
            "map.source",
            format!("Die Kartendatenquelle war {source}× nicht erreichbar oder überlastet. Betroffene Gebiete haben noch keine Straßen und Häuser: unter der Suchleiste „Kartendaten laden“."),
        );
    }
    if c(f, "map.error") > 0 {
        say(
            Level::Warn,
            "map.errors",
            format!(
                "Die Karte meldete {} Fehler (meist eine Kachel der Grundkarte). Die Arbeit ist davon nicht betroffen, solange Häuser zu sehen sind.",
                c(f, "map.error")
            ),
        );
    }
    let rejected = c(f, "sync.rejected") + c(f, "sync.refused");
    if rejected > 0 {
        say(
            Level::Warn,
            "sync.rejected",
            format!("Der Server hat {rejected} Änderungen abgelehnt (keine Rechte mehr oder überholt). Sie sind zurückgenommen."),
        );
    }
    let drops = c(f, "sync.live.closed");
    if drops >= 3 {
        say(
            Level::Warn,
            "sync.unstable",
            format!("Die Live-Verbindung ist {drops}× abgerissen (schwaches Netz oder Datensparen). Änderungen anderer kommen verzögert; eigene werden gespeichert und nachgesendet."),
        );
    }
    if !f.live && f.online && f.waiting > 0 {
        say(Level::Warn, "sync.stuck", format!("{} Änderungen warten, obwohl das Gerät Netz hat: die Verbindung zum Server steht nicht.", f.waiting));
    }
    let (requests, failed) = (sum(f, "net.") - sum(f, "net.failed"), c(f, "net.failed"));
    if requests >= 5 && failed * 5 > requests {
        say(Level::Warn, "net.failing", format!("{failed} von {requests} Anfragen an den Server sind fehlgeschlagen."));
    }
    if let Some(fps) = f.fps.filter(|x| *x > 0.0 && *x < 20.0) {
        say(Level::Warn, "map.slow", format!("Die Karte läuft mit nur {} Bildern pro Sekunde.", fps.round()));
    }
    if f.heap > 0.8 {
        say(Level::Warn, "page.heap", format!("Der Arbeitsspeicher der Seite ist zu {} % belegt.", (f.heap * 100.0).round()));
    }
    if f.storage > 0.9 {
        say(Level::Warn, "store.full", format!("Der Speicher der Seite auf dem Gerät ist zu {} % voll.", (f.storage * 100.0).round()));
    }
    if let Some(h) = f.histograms.get("marking.apply_ms").filter(|h| h.count >= 5 && h.p95 > 100.0) {
        say(Level::Warn, "marking.slow", format!("Markieren braucht bis zum Farbwechsel oft {} (95 %).", sec(h.p95)));
    }
    if let Some(h) = f.histograms.get("engine.ground_ms").filter(|h| h.max > 8000.0) {
        say(Level::Info, "engine.slow", format!("Ein Gebiet zu öffnen dauerte bis zu {} (Häuser ermitteln im Hintergrund).", sec(h.max)));
    }
    if !f.online {
        say(Level::Info, "net.offline", format!("Das Gerät ist offline. Änderungen werden gespeichert ({} warten) und später gesendet.", f.waiting));
    }
    let long = c(f, "page.longtask");
    if let Some(h) = f.histograms.get("page.longtask_ms").filter(|h| long > 20 && h.mean * h.count as f64 > 2000.0) {
        say(Level::Info, "page.blocked", format!("Die Seite war {long}× länger als 50 ms blockiert (zusammen {}).", sec(h.mean * h.count as f64)));
    }
    if out.is_empty() {
        out.push(Finding::new(Level::Info, "ok", "Alles unauffällig."));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(f: &Facts) -> Vec<String> {
        findings(f).into_iter().map(|x| x.code).collect()
    }

    #[test]
    fn nothing_wrong_says_so() {
        assert_eq!(codes(&Facts { live: true, online: true, ..Facts::default() }), ["ok"]);
    }

    #[test]
    fn what_is_wrong_comes_worst_first_and_in_words() {
        let mut f = Facts { live: false, online: true, waiting: 3, fps: Some(12.0), ..Facts::default() };
        f.counters.insert("error.error".into(), 2);
        f.counters.insert("sync.rejected".into(), 1);
        let all = findings(&f);
        assert_eq!(all.iter().map(|x| x.code.as_str()).collect::<Vec<_>>(), ["app.errors", "sync.rejected", "sync.stuck", "map.slow"]);
        assert_eq!(all[0].level, Level::Error);
        assert!(all[2].detail.starts_with("3 Änderungen warten"), "{}", all[2].detail);
    }

    #[test]
    fn offline_is_a_fact_not_a_fault() {
        let f = Facts { live: false, online: false, waiting: 4, ..Facts::default() };
        let all = findings(&f);
        assert_eq!(all.iter().map(|x| x.code.as_str()).collect::<Vec<_>>(), ["net.offline"]);
        assert_eq!(all[0].level, Level::Info);
    }

    /// Found on the owner's phone (2026-11-30): the map source answered 502, the live channel dropped seven times, and the panel said
    /// "Alles unauffällig".
    #[test]
    fn a_failing_map_source_and_a_shaky_live_channel_are_said() {
        let mut f = Facts { live: true, online: true, ..Facts::default() };
        f.counters.insert("net.POST extern.5xx".into(), 1);
        f.counters.insert("sync.live.closed".into(), 7);
        let all = findings(&f);
        assert_eq!(all.iter().map(|x| x.code.as_str()).collect::<Vec<_>>(), ["map.source", "sync.unstable"]);
        assert_eq!(all[0].level, Level::Error);
        assert!(all[0].detail.contains("Kartendaten laden"), "{}", all[0].detail);
        f.counters.clear();
        f.counters.insert("map.source.failed".into(), 2);
        f.counters.insert("sync.live.closed".into(), 2);
        assert_eq!(codes(&f), ["map.source"], "two drops are no finding yet");
    }

    #[test]
    fn failing_requests_count_only_with_enough_of_them() {
        let mut f = Facts { live: true, online: true, ..Facts::default() };
        f.counters.insert("net.GET /x.2xx".into(), 3);
        f.counters.insert("net.failed".into(), 1);
        assert_eq!(codes(&f), ["ok"]);
        f.counters.insert("net.GET /x.2xx".into(), 6);
        f.counters.insert("net.failed".into(), 3);
        assert_eq!(codes(&f), ["net.failing"]);
    }
}
