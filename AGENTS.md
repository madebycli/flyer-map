# AGENTS.md

Verteil-Flyer: mobile Web-App (PWA) zum Verteilen von Flyern auf einer Karte. Code und Tests sind die Wahrheit.

Architektur, Ziel und Stand von Flyer Map 7: `docs/plans/active/062-flyer-map-7-architektur.md`, zuerst lesen. Das frühere private
Kontext-Repo `madebycli/master-context` ist laut Eigentümer veraltet (2026-11-28); was gilt, steht in diesem Repo.

Harte Regeln:
- Produktion nie anfassen: Worker `flyer-map`, D1 `flyer-map-db`; kein Deploy, keine Migration, keine Datenänderung ohne ausdrückliche Freigabe des Eigentümers. Kein Merge in `main`.
- Pushen nur auf `claude/rewrite-phase5-delete-legacy` und `unstable` (Unstable hat eine eigene D1).
- Keine Geheimnisse ins Repo; keine Standorte, Namen, Tokens oder Texte in Logs oder Berichte.
- Rechte entscheidet der Worker, nie nur die Oberfläche.

Prüfen (7): `cd fm && cargo test --workspace`, `cargo clippy -- -D warnings`, `scripts/fm-rings.sh`; App: `scripts/fm-web-build.sh`, dann
`node scripts/fm-e2e/bench-flow.mjs`; Server in workerd: `scripts/fm-edge-local.sh`.
Prüfen (5): `npm test`, `npx tsc --noEmit`, `npm run build`; Browser-Flows `node scripts/v5-e2e/run-all.mjs` (vorher `npm run build`).
Oberfläche: im Arbeitsmodus gehört der Bildschirm der Karte (Plan 062 §7).
Entscheidungen, die schwer rückgängig zu machen sind, als ADR in `docs/decisions/` (bestehende ersetzen, nicht löschen). Offene Pläne: `docs/plans/active/`.
