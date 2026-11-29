# AGENTS.md

Flyer Map 7: mobile Web-App (PWA) zum Verteilen von Flyern auf einer Karte. Code und Tests sind die Wahrheit.

Zuerst lesen: `docs/plans/active/062-flyer-map-7-architektur.md` (Architektur, Ziel, Stand, was fehlt) und `docs/decisions/ADR-0040-flyer-map-7-only.md`.
Vor jeder Arbeit an der Oberfläche: `docs/design/MANIFEST.md` lesen und danach jede Regel abprüfen (verbindlich, Wunsch des Eigentümers).
Das frühere private Kontext-Repo `madebycli/master-context` ist laut Eigentümer veraltet; was gilt, steht in diesem Repo.

Harte Regeln:
- Produktion nie anfassen: Worker `flyer-map`, D1 `flyer-map-db`, und auch keine anderen bestehenden Worker/D1s (`flyer-map-unstable*`,
  `-beta`, `-staging`, `-admin-*`). Flyer Map 7 läuft nur als eigene Instanz (`flyer-map-7`, `scripts/fm-edge-deploy.sh`). Kein Merge in `main`.
- Pushen nur auf `claude/rewrite-phase5-delete-legacy` (und `unstable`, Unstable hat eine eigene D1).
- Keine Geheimnisse ins Repo; keine Standorte, Namen, Tokens oder Texte in Logs oder Berichte.
- Rechte entscheidet der Worker, nie nur die Oberfläche.
- Was nicht Teil der Architektur von 7 ist, gehört nicht in diesen Zweig.
- Oberfläche: im Arbeitsmodus gehört der Bildschirm der Karte (Plan 062 §7). Jede Oberfläche folgt `docs/design/MANIFEST.md`: nichts
  rutscht in eine zweite Reihe, viele Einträge sind Listen gleicher Höhe, Neues entsteht in einem Fenster, keine Erklärsätze.
- Geprüft und ungeprüft ehrlich trennen. Jeder neue Test bekommt eine Gegenprobe: den Fehler absichtlich einbauen, der Test muss rot werden.
  „Flake“ ist keine Ursache.

Prüfen (alles grün vor jedem Push): `scripts/rs-check.sh` (Format, Clippy, Tests, Ringe, 300/500 Zeilen);
`scripts/fm-web-build.sh --release`, dann `node scripts/fm-e2e/bench-flow.mjs`, `node scripts/fm-e2e/measure.mjs` und
`node scripts/fm-e2e/design-check.mjs` (Design-Manifest);
Server und App in workerd: `scripts/fm-edge-local.sh`. Getrennte Target-Verzeichnisse: `CARGO_TARGET_DIR`, `FM_WASM_TARGET_DIR`, `FM_NATIVE_TARGET_DIR`.

Entscheidungen, die schwer rückgängig zu machen sind, als ADR in `docs/decisions/` (bestehende ersetzen, nicht löschen). Offene Pläne: `docs/plans/active/`.
