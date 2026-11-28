---
id: ADR-0040
status: accepted
date: 2026-11-28
supersedes: [ADR-0035, ADR-0039]
---

# ADR-0040: Auf dem Zweig von Flyer Map 7 liegt nur noch Flyer Map 7

## Kontext

Der Zweig `claude/rewrite-phase5-delete-legacy` trug drei Generationen nebeneinander: die TypeScript-App und den TypeScript-Worker von
Version 5 (in Produktion, aus `main`), den Rust-Arbeitsbereich `flyermap-rs/` aus Version 5/6 (darunter ein Rust-Worker hinter dem
Unstable-Schalter `RUST_API_ON_UNSTABLE`) und Flyer Map 7 in `fm/` (Plan 062). Flyer Map 7 holte fünf Crates per Pfad aus `flyermap-rs/`;
die Engine darunter trug eine C-Schnittstelle mit `unsafe`, nur weil die TypeScript-App sie als `engine.wasm` lud.

Der Eigentümer hat am 2026-11-28 entschieden: was nicht Teil der Architektur von 7 ist, kommt aus dem Zweig, und 7 wird fertig gemacht.

## Entscheidung

1. Die fünf Crates, die 7 braucht, liegen jetzt in `fm/`: `fm-area` (Ring 0), `fm-engine`, `fm-pack`, `fm-identity`, `fm-host` (Ring 1).
   Sie sind auf das gekürzt, was 7 benutzt: die Engine ohne C-Schnittstelle, Kacheln, Vektorkacheln, Sitzung und Suche (die Werkzeuge
   fragen `fm-field`); `fm-pack` nur noch Abfrage und Bereinigung der Rohdaten, ohne die gzip- und Binärpakete aus 5 und 6. Damit gilt
   `unsafe_code = "forbid"` im ganzen Arbeitsbereich ohne Ausnahme (Plan 062 §6).
2. Entfernt: `flyermap-rs/` (mit `flyermap-worker`, `-wire`, `-rights`, `-core`, `-diag`), die TypeScript-App und der TypeScript-Worker von
   5 (`src/`, `worker/`, `tests/`, `migrations/`, `public/` bis auf die vier Icons der App, Vite- und Wrangler-Konfiguration), ihre Skripte und
   alle GitHub-Workflows von 5 (Beta, Staging, Release der Kanäle), die Doku, die nur 5 beschreibt. `package.json` hält nur noch MapLibre GL
   JS (6.13.0) und wrangler. Die Pläne bis 061 liegen in `docs/plans/completed/`; diese ADRs bleiben als Geschichte.
3. Produktion bleibt unberührt: sie wird aus `main` gebaut und ausgeliefert, nicht aus diesem Zweig. Wer Version 5 ändern muss, tut es auf
   `main`. Ein Merge dieses Zweigs nach `main` oder `unstable` entfernt dort Version 5 und ihre Release-Workflows; er braucht die
   ausdrückliche Freigabe des Eigentümers (AGENTS.md).
4. Flyer Map 7 wird als eigene Instanz ausgeliefert (`scripts/fm-edge-deploy.sh`, Worker `flyer-map-7`), aus GitHub Actions
   (`.github/workflows/fm7-deploy.yml`) mit einem eigenen Secret; die Secrets der Produktion werden nicht benutzt.

## Folgen

- Ersetzt: ADR-0035 (der Worker bleibt TypeScript) und ADR-0039 (Flyer Map 6) für diesen Zweig. Die übrigen ADRs beschreiben Version 5;
  sie gelten für `main`, nicht für 7.
- Die goldenen Testvektoren von `fm-pack` (`tests/vectors/pack.json`) wurden einst aus der TypeScript-Engine aufgezeichnet; der Generator
  ist mit ihr gegangen, die Vektoren bleiben als feste Erwartung.
- Offen: `fm-host` mischt die Traits (Datenbank, HTTP, Plattform) mit ihrer D1-/Worker-Seite hinter `cfg(wasm32)`; die Ringprüfung sieht
  das nicht, weil sie nativ läuft. Aufteilen in Traits (Ring 1) und Plattform (Ring 2).
- Rückweg: alles Entfernte liegt in der Git-Geschichte (letzter Stand vor diesem ADR: Commit `63f87f8`).
