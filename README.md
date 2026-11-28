# Flyer Map 7

Eine mobile Web-App (PWA), mit der eine Gruppe Flyer verteilt: Gebiete auf der Karte, Häuser und Straßen darin, wer wo schon war. Mehrere
Personen arbeiten gleichzeitig am selben Stand, auch mit schlechtem Netz.

Architektur, Ziel und Stand: [`docs/plans/active/062-flyer-map-7-architektur.md`](docs/plans/active/062-flyer-map-7-architektur.md).
Warum auf diesem Zweig nur noch 7 liegt: [ADR-0040](docs/decisions/ADR-0040-flyer-map-7-only.md). Regeln für die Arbeit daran: `AGENTS.md`.

## Aufbau

Alles ist Rust im Arbeitsbereich `fm/`, in drei Ringen (`fm/rings.txt`): reine Regeln und Werte, Zustandsmaschinen, Wirte. Das einzige
fremde Bauteil ist MapLibre GL JS für die Karte.

- Gerät: `fm-app` (Leptos-Oberfläche), `fm-client` (die Kopie einer Aktion mit Ausgang und Sync), `fm-derive` (Ableiten im Hintergrund)
- Server auf Cloudflare: `fm-edge` (Rand-Worker, ein Durable Object je Aktion, D1 für das Verzeichnis, KV für die Kartenstücke)
- gemeinsam: `fm-domain`, `fm-rights`, `fm-protocol`, `fm-aktion`, `fm-maps` (und darunter `fm-engine`, `fm-pack`, `fm-area`, ...)
- Test: `fm-sim` simuliert Geräte, Server und ein schlechtes Netz in einem Prozess

## Bauen und prüfen

```bash
scripts/rs-setup.sh                      # einmal: wasm32-Ziel, wasm-bindgen-cli und worker-build in den passenden Versionen
npm ci                                   # MapLibre GL JS und wrangler
scripts/rs-check.sh                      # Format, Clippy, Tests, Ringe, Dateilängen
scripts/fm-web-build.sh --release        # die App nach dist-fm/
node scripts/fm-e2e/bench-flow.mjs       # Abläufe der App im Headless-Chromium (Probe-Aktion, ohne Server)
node scripts/fm-e2e/measure.mjs          # Antippen bis Farbe und Blockaden, CPU vierfach gedrosselt
scripts/fm-edge-local.sh                 # Server und App lokal in workerd
```

## Ausliefern

Eine eigene Instanz `flyer-map-7` (Worker, D1 `flyer-map-7-db`, KV `flyer-map-7-pieces`) über `scripts/fm-edge-deploy.sh`, aus GitHub
Actions (`.github/workflows/fm7-deploy.yml`). Die Produktion von Version 5 wird aus `main` gebaut und hier nicht angefasst.
