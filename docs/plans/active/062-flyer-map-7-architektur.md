---
status: gilt (Entwurf des Architekten; Auftrag des Eigentümers vom 2026-11-15: Architektur neu definieren, alles darf verworfen werden)
supersedes: 061-flyer-map-6-reimagination.md (als Zielbild; die dort gebauten Teile sind hier bewertet und eingeordnet)
---

# Plan 062: Flyer Map 7, die Architektur

Version 5 (TypeScript) ist fertig und bleibt unberührt in Produktion. Version 6 war zur Hälfte eine Übersetzung nach Rust. Version 7 ist kein
weiterer Schritt auf diesem Weg, sondern der Neuanfang: ein Entwurf, in dem jede Regel genau einmal steht, das Gerät und der Server dieselbe
Logik ausführen und das ganze System als Ganzes beweisbar ist. Der alte Code ist Steinbruch und Zweitmeinung, nicht Vorgabe.

Die Vorgaben aus Plan 061 §0 gelten weiter (keine Migration, App zuerst, Passkeys/TOTP als Option, Rust außer MapLibre, Material 3,
Produktion nie anfassen, Rechte entscheidet der Worker).

## 1. Bilanz: was heute im Repo liegt

Geprüft am Code, nicht an den Plänen.

| Teil | Zeilen | Urteil | Begründung |
| --- | --- | --- | --- |
| `flyermap-identity` (Rechte, Einladungen, Anmeldemittel) | 1 587 | gut | eine reine Funktion `decide`; aber Rechte und Kryptografie in einem Crate: die App hängt beim Bauen an P-256 und CBOR, die nur der Server braucht |
| `flyermap-protocol` + `flyermap-aktion` (Akteur) | 6 328 | gut | Protokoll als Log, alles-oder-nichts, Eigenschaftstests, Fehlerinjektion. Schwäche: die Regeln sind mit SQL-Abfragen verwoben (`cmd/gebiet.rs` fragt mitten in der Prüfung Tabellen ab); das Gerät kann sie deshalb nicht ausführen |
| `flyermap-server` (Rand, Verzeichnis, DO-Hülle) | 5 697 | brauchbar | der Live-Kanal ist eine saubere Zustandsmaschine, liegt aber im Host-Crate; Kartendaten in D1 in 512-KB-Stücken sind ein Notbehelf (D1 ist kein Blob-Speicher) |
| `flyermap-area`, `flyermap-search`, `flyermap-diag` | 5 078 | gut | rein, getestet, ohne Altlast |
| `flyermap-engine`, `flyermap-pack` | 5 160 | Kern gut, Hülle alt | Ableitung, Kacheln, Route, Lasso sind richtig; die Anbindung ist eine handgeschriebene C-Schnittstelle mit `unsafe` und einem JS-Worker, weil die Engine für die TypeScript-App gebaut wurde |
| `flyermap-core`, `flyermap-sync`, `flyermap-wire`, `flyermap-rights` | 3 532 | größtenteils verwerfen | Übersetzung des v5-Modells (Ops, Cursor, v5-Rechte); es gibt damit zwei Rechte-Crates und zwei Protokoll-Crates. Aus `core` bleiben Schlüssel, Zustand und Uhr |
| `flyermap-worker` | 3 366 | verwerfen | die v5-Schnittstelle in Rust; nur als Brücke gedacht |
| `flyermap-web` | 15 548 | Ansichten gut, Datenanschluss falsch | Speicher, Sync und Netz (12 Dateien) sind das v5-Modell; keine Datei benutzt `flyermap-protocol`, die App kann den neuen Server also nicht ansprechen. Zustand und Sync laufen auf dem Haupt-Thread, die Engine hält eine zweite Kopie der Zustände |

Der Bruch in einem Satz: **der Server wurde neu gedacht, das Gerät nicht**, und beide teilen keine Logik außer `decide`. Als Ganzes ist das
keine gute Architektur, obwohl einzelne Teile gut sind. Eine Note vergebe ich nicht nach Gefühl; §9 sagt, woran „10 von 10“ gemessen wird.

## 2. Die Leitsätze von Version 7

1. **Eine Aktion ist ein Protokoll.** Der Zustand einer Aktion ist allein die Folge ihrer nummerierten Ereignisse. Der Server ordnet sie, jedes
   Gerät ist eine Kopie, die dieselben Ereignisse in derselben Reihenfolge anwendet.
2. **Eine Logik, zwei Wirte.** Regeln (`decide`, `judge`, `apply`) sind reine Funktionen über einfachen Werten in einem geteilten Kern. Server und
   Gerät rufen denselben Code. Was das Gerät vorab zeigt, ist deshalb genau das, was der Server entscheiden wird, solange beide denselben Stand haben.
3. **Kerne ohne Ein-/Ausgabe, dünne Wirte.** Jede Zustandsmaschine (Akteur, Live-Kanal, Gerät, Sync) bekommt Ereignisse und gibt Anweisungen
   zurück. Uhr, Zufall, Netz, Speicher kommen von außen. Nur die Wirte kennen Cloudflare oder den Browser, und sie enthalten keine Entscheidungen.
4. **Das ganze System ist im Test ein Programm.** Weil alle Kerne ohne Ein-/Ausgabe sind, laufen viele Geräte, der Akteur und ein fehlerhaftes
   Netz in einem einzigen deterministischen Prozess (Simulation mit Startwert). Fehler sind wiederholbar, nicht „manchmal“.
5. **Die Oberfläche ist nur Ansicht.** Daten, Sync, Straßennetz und Suche leben in einem Kern-Worker; der Haupt-Thread zeichnet und nimmt
   Gesten an. Nichts Schweres blockiert je eine Geste.
6. **Abgeleitetes wird einmal abgeleitet und nach Inhalt benannt.** Kartendaten sind unveränderliche Stücke; welche Stücke eine Aktion benutzt,
   steht in ihrem Protokoll, damit alle dieselben Häuser sehen.
7. **Rechte, die aus dem Zustand folgen, sind Regeln und keine Datensätze.** Wer ein Abholgebiet übernommen hat, darf darin markieren, weil
   `decide` das am Zustand sieht, nicht weil irgendwo ein zweiter Datensatz angelegt wurde.
8. **Sparsam aus Prinzip.** Der kostenlose Cloudflare-Tarif zählt geschriebene Zeilen, Anfragen, Rechenzeit und wache Zeit (§5a). Die Architektur
   schreibt deshalb je Takt eine Zeile und nicht je Markierung mehrere, rechnet Schweres auf dem Gerät und arbeitet weiter, wenn ein Tageslimit
   erreicht ist.

## 3. Laufzeitbild

```
Gerät                                                Cloudflare
┌────────────── Haupt-Thread ──────────────┐         ┌────────── Rand-Worker (ohne Zustand) ──────────┐
│ fm-app: Leptos-Oberfläche, MapLibre      │         │ App ausliefern · Anmelden · Verzeichnis (D1)   │
└──────▲──────────────────┬────────────────┘         │ Kartenzellen (KV) · Tor zum Akteur             │
   Ansichten          Absichten                      └──────────────────────┬─────────────────────────┘
┌──────┴──────────────────▼── Kern-Worker ─┐  ein WebSocket je Aktion  ┌────▼──── AktionObject (je Aktion) ──┐
│ fm-client: Kopie, Ausgang, Sync          │◄─────────────────────────►│ fm-aktion: Protokoll, Tabellen,     │
│ fm-streets (Netz, Kacheln, Route, Lasso) │   HTTP: Start, Seiten,    │ Live-Kanal (SQLite im Durable Object)│
│ fm-search · IndexedDB · Cache            │   Ausweichweg             └──────────────────────────────────────┘
└──────────────────────────────────────────┘
```

Der Rand-Worker bleibt ohne Zustand und prüft jede Anfrage gegen das Verzeichnis. Das Durable Object ist von außen nicht erreichbar; es bekommt
vom Rand, wer anfragt und mit welchen Grants (wie in 6 gebaut und in workerd geprüft).

## 4. Daten und Sync

### 4.1 Der geteilte Kern

- **Welt** (Gruppen, Gebiete, Läufe, Kartenverweise): klein, einige hundert Dinge. Sie liegt im Speicher, auf dem Gerät und im Durable Object
  (beim Aufwachen aus wenigen Zeilen geladen). `judge(welt, zugriff, befehl) -> Ereignisse | Grund` und `apply(welt, ereignis)` sind rein und
  für beide Seiten **derselbe Code**. Das ersetzt die mit SQL verwobenen Prüfungen des heutigen Akteurs.
- **Markierungen und Notizen**: viele (zehntausende). Jede ist ein Register „neuester Stempel gewinnt“ (HLC: Zeit, Zähler, Gerät). Sie liegen
  je Gebiet in einem **Blatt**; `apply` ist auch hier auf beiden Seiten derselbe Code. Server und Gerät halten nur die Blätter im Speicher, die
  gerade gebraucht werden.
- **Speicher des Akteurs** (§5a begründet die Form): drei Tabellen im SQLite des Durable Objects. `log`: **eine Zeile je Takt** mit allen
  Ereignissen dieses Takts als Binärblock. `blatt`: der Stand eines Gebiets als Binärblock in Teilen, geschrieben nur beim Sichern. `welt`: die
  Welt und die Zähler je Gebiet, ebenfalls beim Sichern. Beim Aufwachen liest der Akteur die Welt, die wenigen Log-Zeilen seit dem letzten
  Sichern und die Blätter der Gebiete, die darin vorkommen. Gesichert wird, wenn sich genug angesammelt hat und bevor der Akteur lange ruht.
  Es gibt keine Zeile je Markierung, keine Indexe und keine Regeln in SQL; der Speicher ist ein schmaler Trait (`Journal`). Gebaut ist es so:
  eine einzige Tabelle aus Namen und Block; das Log ist ein Ring fester Größe (der neueste Takt überschreibt den ältesten, es wird nie eine
  Zeile gelöscht), ein Blatt ist nach Schlüssel in Teile geschnitten, damit eine Änderung nur einen kleinen Block neu schreibt. Die Blöcke
  sind zunächst kompaktes JSON; ein Binärformat erst nach Messung.
- **Ein Blatt ist zugleich die Seite für das Gerät.** Wer ein Gebiet lesen darf, bekommt dessen Blatt-Teile unverändert und die Ereignisse
  danach; der Server muss dafür nichts umrechnen.
- **Rechte**: `decide(zugriff, handlung, ressource)` wie bisher, die einzige Stelle. Neu: die Ressource trägt, was der Zustand dazu sagt (wer das
  Gebiet übernommen hat, ob der Lauf läuft). Damit entfällt die offene Baustelle aus 061 §12 („der Host vergibt Grants bei `Collected` und
  `Join::Link`“) samt dem Fehlerfall, dass das Durable Object schon geschrieben hat und das Verzeichnis noch nicht.

### 4.2 Das Gerät als Kopie

```
Ansicht = Bestätigt ⊕ Ausstehend
```

- **Bestätigt**: Welt und Markierungen bis zur Protokollnummer `n`, so wie der Server sie diesem Gerät zeigt.
- **Ausstehend**: die eigenen Befehle, die der Server noch nicht beantwortet hat (der Ausgang), jeder mit einer Befehls-Id. Derselbe Befehl
  zweimal gesendet geschieht einmal.
- **Ansicht**: `apply` der ausstehenden Befehle auf den bestätigten Stand. Für Markierungen ist das je Schlüssel der neuere Stempel; für die Welt
  läuft `judge` lokal, und ein Befehl, den der neue bestätigte Stand nicht mehr erlaubt, fällt sichtbar heraus (mit dem Grund), statt still zu
  verschwinden.
- Ein Befehl verlässt den Ausgang erst, wenn die Antwort da ist **und** die Kopie die Protokollnummer der Antwort erreicht hat. So flackert
  nichts zwischen „noch ausstehend“ und „schon bestätigt“.
- **Speichern**: IndexedDB je Konto und Aktion. Der Ausgang wird bei jeder Änderung sofort geschrieben, der bestätigte Stand in Eimern je
  Gebiet, nur die geänderten. Ein Abbruch an beliebiger Stelle darf nichts kosten, was dem Nutzer als gespeichert gezeigt wurde.
- **Ein Schreiber je Gerät**: der HLC-Stempel enthält die Geräte-Id; zwei Tabs mit derselben Id würden gleiche Stempel für verschiedene
  Änderungen erzeugen. Der Kern-Worker hält deshalb eine Web-Lock; ein zweiter Tab zeigt „hier übernehmen“.

### 4.3 Der Weg zum Server

- **Ein geordneter Kanal je Aktion** (WebSocket): Befehle hin, Antworten und Ereignisse zurück, dazu Flüchtiges (Anwesenheit, Fortschritt je
  Gebiet). HTTP nur für den Start (Schnappschuss der Welt, Markierungen seitenweise und je Gebiet nach Bedarf) und als Ausweichweg, wenn ein
  Netz keine WebSockets durchlässt.
- **Takt.** Ein Gerät sendet nicht jede Markierung einzeln, sondern sammelt bis zum nächsten Taktschlag (alle Geräte einer Aktion am selben,
  an der Serverzeit ausgerichteten). Der Akteur nimmt, was zum Schlag eintrifft, als **eine** Schreibgruppe an und beantwortet es danach. Den
  Takt gibt der Server beim Verbinden vor (Anfangswert 4 s) und kann ihn ändern, ohne dass die App neu ausgeliefert wird. Die Farbe auf dem
  eigenen Gerät wartet nie auf den Takt.
- **Aufholen**: nach einer Unterbrechung ab Nummer `n`. Liegt `n` hinter der verdichteten Stelle, kommt `Resync`. Ein `Resync` ist billig: es
  sind die Welt und die Blätter der sichtbaren Gebiete, wenige Zeilen.
- **Limit erreicht.** Lehnt der Speicher ab, weil ein Tageslimit erreicht ist, antwortet der Akteur mit einem eigenen Grund. Die Geräte
  arbeiten offline weiter, behalten ihren Ausgang und versuchen es in großen Abständen wieder; verloren geht nichts.
- **Rechtewechsel**: ändert ein Befehl, wer was sehen darf, bekommen genau die Verbindungen ein `Resync`, deren sichtbare Gebiete sich geändert
  haben (heute: alle).
- **Fortschritt ohne Laden**: der Akteur zählt je Gebiet nach Zustand mit und schickt die Zahlen als flüchtigen Rahmen. Die Übersicht einer
  Aktion mit 100 000 Häusern braucht damit keine einzige Markierung (Lücke aus Plan 054).
- **Format**: JSON über serde, in jedem Rahmen die Protokollversion; neue Felder sind verträglich. Ein Binärformat erst nach Messung, denn der
  gespeicherte Ausgang eines Geräts muss auch die nächste App-Version noch lesen können.

## 5. Karte

- **Zellen statt Gebietspakete.** Ein festes Raster über der Welt (wie heute für große Gebiete, künftig für alle). Eine Zelle hängt nicht vom
  Umriss ab; benachbarte Gebiete und andere Aktionen teilen sie.
- **Einmal abgeleitet, auf dem Gerät dessen, der das Gebiet anlegt.** Im kostenlosen Tarif hat eine Anfrage 10 ms Rechenzeit; eine Zelle
  abzuleiten braucht ein Vielfaches. Die Engine ist ohnehin Rust und läuft im Kern-Worker: das Gerät holt die Rohdaten der Zelle selbst bei der
  Kartenquelle, leitet Straßennetz und Häuser ab und lädt das fertige Stück einmal hoch. Alle anderen Geräte laden nur noch Fertiges.
- **Workers KV, nach Inhalt benannt** (zuerst R2 geplant; R2 lässt sich im Konto nur mit hinterlegter Zahlungskarte einschalten, KV nicht).
  Ein Stück ist unter seinem SHA-256-Namen unveränderlich und für immer cachebar. Der Rand prüft beim Hochladen Recht, Größe, Namen und den
  Kopf `{"v":1,` (`fm_maps::looks_like_piece`); den ganzen Inhalt liest er nicht, weil eine dichte Zelle (2 MB JSON) mehr kostet als die
  10 ms Rechenzeit einer Anfrage im Gratistarif. Jedes Gerät liest ein Stück beim Laden ganz (`Piece::read`): Bytes, die nur wie ein Stück
  aussehen, schaden nur dem, der sie hochgeladen hat, weil eine Aktion nur anheftet, was ein Berechtigter in ihr hochgeladen hat. Lesen kann
  das Stück jeder, der es nennen kann. Die D1-Stücktabellen aus 6 entfallen.
- **Im Protokoll angeheftet.** Welche Zellen-Hashes ein Gebiet benutzt und wie viele Häuser darin liegen, ist ein Ereignis der Aktion. Alle
  Geräte sehen dieselben Häuser, und „Karte aktualisieren“ ist ein Befehl, der für alle zugleich gilt. Eine Aktion heftet nur an, was ein
  Berechtigter in ihr hochgeladen hat: eine fremde Aktion kann ihr nichts unterschieben.
- **Quelle austauschbar.** Heute Overpass vom Gerät aus; später ein vorab verarbeiteter Länderauszug (dann liegt alles schon im Speicher der Stücke), ohne dass
  sich am Rest etwas ändert.

## 5a. Die Grenzen des kostenlosen Cloudflare-Tarifs

Stand der Cloudflare-Dokumentation vom 2026-11-15 (die Zeile zu KV vom 2026-11-28). Alle Tageslimits gelten für das ganze Konto, werden um 00:00 UTC zurückgesetzt, und wer sie
überschreitet, bekommt Fehler statt Antworten (D1 erzwingt das seit dem 2026-09-01).

| Grenze (je Tag) | Wert | Was sie bei uns verbraucht | Antwort der Architektur |
| --- | --- | --- | --- |
| Zeilen geschrieben, Durable Objects | 100 000 | jede Änderung im Akteur; ein Index zählt als weitere Zeile | eine Zeile je Takt statt mehrerer je Markierung, keine Indexe, Sichern in wenigen Blöcken |
| Zeilen gelesen, Durable Objects | 5 Mio. | Aufwachen, Schnappschuss, Aufholen | Blöcke statt Zeilen: ein Gebiet mit 5 000 Markierungen sind wenige Zeilen |
| Wache Zeit, Durable Objects | 13 000 GB-s (rund 28 Stunden bei 128 MB) | jede Sekunde, in der ein Akteur im Speicher ist | WebSocket-Hibernation, Takt statt Dauerbetrieb, keine Timer, die wach halten |
| Anfragen, Worker und Durable Objects | je 100 000 | HTTP-Aufrufe; 20 eingehende WebSocket-Nachrichten zählen als eine Anfrage | Sync über den WebSocket, die App selbst kommt als statische Datei (zählt nicht) |
| Rechenzeit je Anfrage | 10 ms | alles, was der Worker rechnet | Ableiten auf dem Gerät, Binärblöcke statt JSON-Bäume, träges Laden |
| Zeilen geschrieben, D1 | 100 000 | Anmelden, Einladen, Grants, Audit | keine Schreibzugriffe im Normalbetrieb einer Sitzung; „zuletzt gesehen“ höchstens einmal am Tag |
| Workers KV | 1 000 geschriebene und 100 000 gelesene Schlüssel je Tag, 1 GB, 25 MiB je Wert | Kartenzellen (ein Schlüssel je Stück) | einmal hochladen (ein Stück, das schon da ist, wird nicht noch einmal geschrieben), auf dem Gerät für immer cachen; 1 000 neue Zellen am Tag sind die Grenze für neu angelegte Gebiete |
| Größe des Workers | 3 MB gepackt | das Wasm des Rand-Workers | schlanker Rand ohne Engine; wird beim Bau gemessen |

Was das an Last trägt, grob gerechnet und noch nicht gemessen: Bei 4 s Takt schreibt eine den ganzen Tag (8 Stunden) durchgehend aktive Aktion
rund 7 200 Zeilen, gleich wie viele Geräte und Markierungen es sind. Das heutige Modell aus Version 6 schreibt je erledigtem Haus vier Zeilen
(Markierung, zwei Indexe, Log) und je Befehl zwei weitere (`schema.rs`); 50 000 Markierungen an einem Tag sind rund 200 000 Zeilen, das
Doppelte des Limits für das ganze Konto. Die engste Grenze ist
dann die wache Zeit: eine durchgehend aktive Aktion hält ihren Akteur wach, und 28 Stunden am Tag reichen für etwa drei solche Aktionen
gleichzeitig (angenommen, er schläft bei 4 s Takt zwischen den Schlägen nicht ein; siehe Risiko 6). Dafür ist der Takt der Stellhebel: ein
längerer Takt lässt den Akteur zwischen den Schlägen schlafen.

Offen ist, ob die 10 ms auch für eine einzelne Anfrage an ein Durable Object gelten; die Dokumentation sagt es nicht eindeutig. Ich plane, als
gälten sie.

## 6. Crates

Neuer Arbeitsbereich `fm/`. Drei Ringe; ein Test liest `cargo metadata` und schlägt fehl, wenn ein Ring nach außen greift.

| Ring | Crate | Aufgabe | Herkunft |
| --- | --- | --- | --- |
| 0 rein | `fm-domain` | Ids, Schlüssel, Zustand, HLC, Welt, `judge`, `apply`, Grenzen | neu; Typen aus `core` und `protocol`, Regeln aus `aktion` herausgelöst |
| 0 | `fm-rights` | `decide`, Rollen, Bereiche, Grants | aus `identity`, ohne Kryptografie |
| 0 | `fm-protocol` | Befehle, Ereignisse, Antworten, Rahmen, Seiten | aus `protocol`, erweitert |
| 0 | `fm-area`, `fm-search`, `fm-diag` | Geometrie, Suche, Diagnose | unverändert übernommen |
| 1 Maschinen | `fm-aktion` | Server: Schreibgruppen, Log, Blätter, Sichern, Zuschnitt, Live-Kanal; über `Journal` | neu auf dem geteilten Kern; Regeln und Tests aus `aktion`, Live-Kanal aus `server` |
| 1 | `fm-client` | Gerät: Kopie, Ausgang, Sync-Sitzung, Speicherplan, Ansichtsmodelle; über `Host` | neu |
| 1 | `fm-streets` | Ableitung, Kacheln, Route, Lasso (läuft nur auf dem Gerät) | aus `engine`, ohne C-Schnittstelle |
| 1 | `fm-maps` | Raster, Quelle lesen, Zellenformat | aus `pack` |
| 1 | `fm-directory` | Personen, Sitzungen, Einladungen, Grants, Audit, Anmeldemittel; über `Db` | aus `server/directory`, `auth` und der Kryptografie von `identity` |
| 2 Wirte | `fm-edge` | Cloudflare: Rand-Worker, `AktionObject`, D1, KV; ohne Engine | aus `server` |
| 2 | `fm-core` | Browser-Worker: IndexedDB, WebSocket, Abrufe; trägt `fm-client`, `fm-streets`, `fm-search` | neu |
| 2 | `fm-app` | Leptos-Oberfläche und MapLibre-Brücke | Ansichten aus `web`, Datenanschluss neu |
| Test | `fm-sim` | deterministische Simulation des ganzen Systems | neu; Vorlage `aktion/tests/support/mirror.rs` |

Es entfallen ersatzlos: `flyermap-worker`, `flyermap-wire`, `flyermap-rights`, `flyermap-sync`, der Gerätespeicher in `flyermap-core`, die
v5-Anbindung der App, `engine/abi.rs` mit `engine-worker.js`. Der alte Arbeitsbereich `flyermap-rs/` bleibt bis zum Umschalten als Vorlage
stehen und wird dann gelöscht; gut befundene Crates werden bis dahin per Pfad eingebunden, nicht kopiert.

Regeln: Dateien höchstens 300 Zeilen (hart 500), `unsafe` im ganzen Arbeitsbereich verboten (mit der C-Schnittstelle fällt der letzte Grund weg;
wird beim Umzug der Engine geprüft), `clippy -D warnings`, keine Rechte in SQL.

## 7. Was bewusst so bleibt

- Ein Durable Object je Aktion mit eigenem SQLite, D1 nur als Verzeichnis. In workerd geprüft; es gibt keinen Grund, das zu ändern. Was sich
  ändert, ist die Form des Speichers darin (§4.1).
- `decide` als einzige Rechte-Stelle, das Protokoll als Log mit lückenloser Nummer, Befehle alles-oder-nichts mit Befehls-Id.
- Sitzungen, Einladungen, Passkeys, TOTP, Widerruf mit Schließen offener Verbindungen (Plan 061 §3, §12).
- Leptos und MapLibre. Eine Karte ganz in Rust gibt es für Telefone nicht in brauchbarer Reife; MapLibre bleibt das eine fremde Bauteil.
- Das Bedienkonzept aus Plan 061 §7 (Modusknopf, Schnellleiste, Befehlsleiste, Studio, Live-Streifen).
- **Beim Arbeiten gehört der Bildschirm der Karte** (Vorgabe des Eigentümers vom 2026-11-28). Markieren und Zeichnen sind Feinarbeit auf
  kleinen Telefonen: Im Arbeitsmodus liegt unten nur eine schmale Leiste (die „Werkbank“, eine Zeile, 56 px). Status und Werkzeug klappen
  erst bei Bedarf an derselben Stelle zu einer Zeile auf und gleich wieder zu. Kein Panel bleibt offen, kein Hinweistext erklärt die
  Bedienung (Erklärungen nur in der Hilfe), und die Leiste tritt zurück, solange ein Finger auf der Karte arbeitet. Suchleiste, Zoom und
  Kompass bleiben. Eine neue Bedienfläche im Arbeitsmodus muss sich daran messen lassen: `scripts/fm-e2e/bench-flow.mjs` prüft Höhe und Breite.

## 8. Reihenfolge

Jeder Schritt endet mit einem Beweis, nicht mit einer Behauptung.

1. **Kern.** `fm-domain`, `fm-rights`, `fm-protocol` und der Ring-Test. Beweis: Eigenschaftstests für `judge`/`apply` (Wiedergabe ergibt denselben
   Zustand; kein Ereignis ohne Recht).
2. **Akteur und Gerät.** `fm-aktion` auf dem geteilten Kern, `fm-client`, `fm-sim`. Beweis: Simulation mit vielen Startwerten; Geräte fallen aus,
   Rahmen gehen verloren oder kommen doppelt, das Gerät stürzt an jeder Stelle ab. Am Ende zeigt jedes Gerät genau, was seine Rechte erlauben,
   und keine als gespeichert gezeigte Änderung fehlt. Absichtlich eingebaute Fehler müssen gefunden werden.
3. **Wirte.** `fm-edge` und `fm-core`. Beweis: Abläufe in workerd mit echtem Durable Object und im Headless-Browser mit echtem IndexedDB.
4. **Karte.** Zellen, Speicher der Stücke (KV), Anheften, Engine als Crate im Kern-Worker. Beweis: dichteste Zelle (Innenstadt) im Headless-Browser abgeleitet und
   gemessen; dieselben Rohdaten ergeben dieselben Bytes (sonst wäre der Name nach Inhalt wertlos).
5. **Oberfläche.** `fm-app` auf Ansichtsmodellen. Beweis: Browser-Abläufe je Rolle.
6. **Aufräumen und Unstable.** Alten Arbeitsbereich löschen; Deploy auf Unstable erst nach Freigabe des Eigentümers, dann Messung auf echten Geräten.

## 9. Woran „10 von 10“ gemessen wird

| Eigenschaft | Nachweis |
| --- | --- |
| Jede Regel steht einmal | Ring-Test; keine Rechte- oder Fachregel in einem Wirt (Review-Regel, per Suche prüfbar) |
| Geräte laufen nie auseinander | Simulation, feste und zufällige Startwerte, in der Prüfung jedes Commits |
| Keine gezeigte Änderung geht verloren | Simulation mit Absturz an jeder Stelle; Browser-Test mit echtem Abbruch |
| Niemand sieht oder ändert, was er nicht darf | Eigenschaftstests je Rolle und Angriff, auf dem Server und in der Simulation |
| Tests prüfen wirklich | je Regel ein absichtlich eingebauter Fehler, der einen Test rot macht |
| Gesten bleiben flüssig | nichts Schweres auf dem Haupt-Thread; Messung auf einem Mittelklasse-Telefon (Ziel: Antippen bis Farbe unter einem Bild) |
| Größe spielt keine Rolle | Übersicht ohne Markierungen; Gebiete laden nach Bedarf; Messung mit 10, 1 000 und 100 000 Häusern |
| Der kostenlose Tarif brennt nicht durch | der Akteur zählt im Test geschriebene und gelesene Zeilen; ein Test hält die Zahlen je Takt und je Aufwachen fest und wird rot, wenn sie steigen |

Zahlen für Ladezeit, Größe der App und Live-Verzögerung setze ich erst fest, wenn die ersten Messungen da sind; erfundene Ziele wären wertlos.

## 10. Risiken, offen benannt

1. **Rechenzeit im Worker.** 10 ms sind wenig für Passwortprüfung und Passkey-Signaturen; ob das im kostenlosen Tarif hält, zeigt erst Unstable
   (lokal wird das Limit nicht erzwungen). Ausweg: die Kryptografie der Plattform benutzen statt eigener in Wasm.
2. **Zwei Wasm-Module im Browser** (Oberfläche und Kern). Das ist heute schon so (App und Engine); die Gesamtgröße ist nicht gemessen.
3. **Neubau des Akteurs.** Der heutige ist das am besten getestete Stück. Seine Regeln und Testfälle (Szenarien je Rolle und Angriff,
   Fehlerinjektion, Eigenschaften) ziehen um; die Tests, die SQL-Tabellen vergleichen, werden auf den neuen Speicher umgeschrieben. Bis der
   neue Akteur jeden dieser Fälle besteht, gilt der alte als Maßstab.
4. **Echte Geräte.** Alles bis Schritt 5 ist nur in der Sandbox prüfbar (nativ, workerd, Headless-Chromium). iOS-Verhalten (Speicher, Schlafen
   der PWA) zeigt erst Unstable.
5. **Ableiten auf dem Telefon.** Eine dichte Zelle sind viele Megabyte Rohdaten über Mobilfunk. Gebiete legt meist die Leitung am großen Gerät
   an; trotzdem muss es auf einem Telefon gehen. Nicht gemessen.
6. **Wache Zeit.** Nach wie vielen Sekunden ohne Ereignis ein Akteur schläft, habe ich nicht nachlesen können (aus der Erinnerung rund 10 s).
   Davon hängt ab, ab welchem Takt er zwischen den Schlägen schläft; messbar erst auf Unstable.

## 11. Stand

**Schritt 1, Kern: fertig.** `fm-rights`, `fm-domain` (Welt, Blatt, `apply`, alle Regeln als `judge`, `handle`), `fm-protocol`, der Ring-Test.
Anders als in 6: Markierungen gehören zu einem Gebiet (seinem Blatt) statt in eine Tabelle für alles; wer ein Gebiet übernommen hat, arbeitet
darin durch eine Regel über den Zustand; ein Entfernen bekommt je Eintrag den Stempel, der genau ihn schlägt (ein Test fand, dass ein einziger
Stempel für ein ganzes Aufräumen bei einem Telefon mit vorgehender Uhr ehrliche Änderungen der nächsten Minuten verlieren lässt).

**Schritt 2, Akteur: der Speicherteil ist fertig** (`fm-aktion`): Befehle werden zu einem Takt gesammelt, als eine Zeile geschrieben und erst
danach beantwortet; scheitert das Schreiben, ist nichts geschehen. Gemessen im Test (nicht auf Cloudflare): 320 Markierungen einer einzelnen
Person in 320 Takten sind 340 geschriebene Zeilen; ein Takt mit 200 Markierungen von drei Personen ist eine Zeile; ein Aufwachen mitten in
der Arbeit liest drei Zeilen; in einem Gebiet mit 5 000 Markierungen schreibt eine weitere Markierung drei Zeilen.

**Beweise bis hier:** 53 Tests im neuen Arbeitsbereich. Darunter: Markierungen enden in jeder Reihenfolge gleich; 3 000 zufällige Befehle mit
Invarianten nach jedem und Wiedergabe am Ende; ein Speicherfehler an jeder einzelnen Stelle; zufällige Takte gegen den Akteur und gegen die
bloßen Regeln mit Aufwachen und Fehlern dazwischen, Ergebnis nach jedem Takt gleich. 47 absichtlich eingebaute Fehler (7 in `apply`, 23 in den
Regeln, 17 im Akteur) machten jeweils einen Test rot; einer zunächst nicht, der Test dafür wurde ergänzt.

**Schritt 2, Live-Kanal, Gerät und Simulation: fertig.** `fm-aktion::Channel` (Zuschnitt je Gerät, Neustart für jedes Gerät, dessen Sicht
sich ändert, Anwesenheit, Fortschritt), `fm-client` (die Kopie mit ausstehenden Änderungen, Senden im Takt, Aufholen, Speichern) und `fm-sim`
(acht Telefone, der echte Akteur mit Kanal, ein Netz und ein Speicher, die absichtlich versagen). Die Simulation läuft bei jeder Prüfung über
sechs Startwerte mit je 9 000 Schritten; von Hand über 150 weitere. Am Ende zeigt jedes Telefon genau, was der Server seiner Person zeigt, und
keine Markierung, die jemand gesetzt hat, fehlt.

Die Simulation hat fünf echte Fehler gefunden, die kein Einzeltest gefunden hätte:

1. Wer ein Gebiet neu sehen darf, erfuhr dessen laufenden Lauf nicht (der entstand, als er ihn nicht sehen durfte). Jetzt startet jedes Gerät
   neu, dessen Sicht sich ändert, nicht nur bei Verlust.
2. Ging die Nachricht „neu starten“ mit einer Verbindung verloren, behielt das Gerät, was es nicht mehr sehen durfte. Jetzt erkennt es den
   Wechsel selbst an den Einträgen.
3. Kam ein Schnappschuss an, nachdem die Verbindung dazu schon weg war, hielt sich das Gerät für verbunden und verband sich nie wieder.
4. Starb die App zwischen „ich brauche einen Schnappschuss“ und dessen Ankunft, wusste sie es beim nächsten Start nicht mehr. Das steht jetzt
   beim gespeicherten Stand.
5. Rechte, die sich in Abwesenheit geändert haben: das Gerät bekommt sie jetzt beim Verbinden gesagt.

Dazu eine Lehre über die Simulation selbst: In ihrer ersten Fassung war das Wetter so schlecht, dass kaum ein Telefon je arbeitete (ein Mitglied
setzte in 6 000 Schritten keine Markierung), und alles war „grün“. Der Test verlangt jetzt, dass auf jedem Telefon gearbeitet wurde und dass
jede Art von Störung oft genug vorkam.

**Beweise bis hier:** 68 Tests im neuen Arbeitsbereich (einer davon lang und nur von Hand). 63 absichtlich eingebaute Fehler (7 in `apply`,
23 in den Regeln, 17 im Akteur, 16 im Gerät) machten jeweils einen Test rot; fünf zunächst nicht, die Tests dafür wurden ergänzt.

**Schritt 5, Oberfläche: die App läuft, auf einer Probe-Aktion im Gerät.** Vorgezogen vor die Hüllen, damit die Bedienung an echten Abläufen
geprüft werden kann, bevor sich das Netz dazwischenschiebt.

- `fm-app`: das Design-System nach Material 3 Expressive (Farbrollen hell/dunkel, Formskala mit Formwechsel bei Druck und Auswahl, Bewegung als
  Federn, alle Bausteine; zu sehen unter `?baukasten`) und die ganze App nach Plan 061 §7: Vollbildkarte, Such- und Befehlsleiste (Umlaute und
  Groß/Klein egal, ein Tippfehler verziehen, Hausnummern in natürlicher Reihenfolge), Live-Streifen, Kartenleiste, Markierleiste mit Status und
  Zurücknehmen, Modusknopf als FAB-Menü (Ansehen, Tippen, Wischen, Strecke, Lasso), Blätter am Gegenstand (Gebiet, Haus mit Hinweisen und
  Notizen, Lauf starten, Gebiet speichern), Gebiet zeichnen, Studio (Gebiete, Läufe, Personen, Zugänge) als Spalte ab 900 px und als Blatt
  darunter, Einstellungen, Hilfe, Startbildschirm. Die Oberfläche entscheidet nichts: angeboten wird, was `Device::may`/`Device::check` sagen
  (dieselben Regeln wie der Server), entschieden wird beim Server.
- `fm-local`: der echte Akteur mit Live-Kanal im Gerät, eingerichtet über seine eigene Eingangstür, mit anderen Personen, die weiterarbeiten;
  Einladen und Entziehen nach `fm_rights::may_grant`. `fm-field`: Häuser und Straßenstücke, die Fragen der Werkzeuge über ein Raster, eine
  erfundene Stadt als Kartenquelle des Probe-Modus.
- Geprüft im Headless-Chromium (Telefon 400 px und breit 1280 px, hell und dunkel): Start, jede Rolle, Antippen/Umschalten/Status/Zurücknehmen
  an einem echten Haus über `feature-state`, Wischen, Suchen bis zum Haus, Lauf starten, Gebiet zeichnen und speichern, Zuschauer ohne
  Schreibangebot, Einladung erzeugen. Dabei gefunden und behoben: MapLibres eigenes CSS ließ den Kartencontainer auf Höhe 0 fallen; eine
  Doppelausleihe in der Fingerzählung brach Wasm ab; der Zeichenhinweis schluckte Taps; die Suche öffnete nach Escape nicht wieder; Treffer
  nicht in natürlicher Reihenfolge; die zwei alten Fehler aus 6 (Studio-Reiter bei 900 px abgeschnitten, Meldung über der Leiste) neu gelöst.

**Schritt 4, Karte als Zellen: der Kern steht, im Probe-Modus von Anfang bis Ende.**

- `fm-domain::map`: das feste Raster (0,03° × 0,02°), welche Zellen ein Umriss braucht (jede, mit der er Fläche teilt; auch eine ganz innen
  liegende), und die Regel `MapPin`: anheften darf, wer das Gebiet zeichnen darf, genau die Zellen des Umrisses in ihrer Reihenfolge, mit
  Namen aus 64 Hex-Zeichen; ein neuer Umriss löst die Anheftung, ein neuer Name nicht.
- `fm-maps`: was für eine Zelle abgefragt wird, das Ableiten mit der Engine aus 6 (als Bibliothek ohne C-Schnittstelle, per Pfad eingebunden,
  wie §6 es vorsieht; ein eigenes `fm-streets` war unnötig), das Stück als Bytes mit SHA-256 als Namen, das Zusammensetzen eines Gebiets aus
  seinen Stücken, und eine erfundene Quelle im Format von Overpass, deren Ids vom Abfragekasten unabhängig sind (wie bei echten Daten).
- Bewiesen: dieselben Daten in jeder Reihenfolge ergeben dieselben Bytes (die Engine nimmt die Quelle nach Id und bricht Gleichstände über
  Ids; zwei eigene Absicherungen dafür waren überflüssig, ein Mutationstest zeigte es, sie sind entfernt); kein Haus in zwei Stücken; zwei
  Stücke zusammen ergeben dasselbe wie das Ganze; Bytes, die nicht ihr Name sind, werden abgelehnt; die Regeln einer Aktion nehmen die
  Anheftung an. Ein echter Fehler im Entwurf, gefunden am Südviertel: die Straße seiner nördlichsten Häuser beginnt genau auf der Zellkante
  und gehört damit zur Nachbarzelle, die das Gebiet nicht anheftet. Jetzt enthält ein Stück auch jedes Straßenstück, zu dem eines seiner
  Häuser gehört (Häuser bleiben streng aufgeteilt).
- Gemessen, erfundene dichte Bebauung: eine ganze Zelle (4 134 Häuser, 10 331 Straßenstücke à 10 m) nativ in 39 ms abgeleitet; das Stück ist
  2,2 MB JSON, gezippt 206 kB (die Straßenstücke machen den Großteil; ein Binärformat erst nach Messung echter Daten). Im Headless-Chromium,
  Release-Wasm (2,28 MB, gezippt 656 kB, mit Engine): Start der Probe-Aktion samt Ableiten zweier Zellen 757 ms bis zur Karte.
- Im Probe-Modus läuft die ganze Kette: beim Zeichnen leitet das Gerät die Zellen ab, lädt die Stücke hoch (der Probe-Server prüft sie wie R2
  es täte), heftet sie an; jedes Gerät setzt das Gebiet aus den angehefteten Stücken zusammen.

**Schritt 3, Hüllen: die App läuft gegen den echten Server, lokal in workerd bewiesen.**

- `fm-edge`: je Aktion ein Durable Object mit `fm-aktion` über seinem SQLite (eine Tabelle mit Blöcken, ein Schreiben ist ein
  `transactionSync`), Sockets mit Hibernation (was eine Verbindung wissen muss, reist als Anhang des Sockets mit), der Takt als Alarm,
  Stücke der Karte in R2 (lesen darf, wer den Namen kennt; schreiben, wer zeichnen darf; nur Bytes, die ihr Name sind). Davor unverändert das
  Verzeichnis aus 6 (Anmelden, Passkeys, Einladungen, Zugänge), als Bibliothek eingebunden. Worker gezippt 865 kB.
- Die App als Wirt des Geräts: Live-Kanal per WebSocket, Snapshot, Blätter und Stücke per HTTP, Ausgang und Stand im Gerät (sofort beim
  Ändern, synchron); Start mit Anmelden, Beitreten per Code und Wahl der Aktion; ohne Server nur die Probe. Einladungscodes folgen jetzt einer
  Regel, der des Verzeichnisses.
- Bewiesen in workerd, dreimal hintereinander (`scripts/fm-edge-local.sh`): 25 Prüfungen über HTTP und Sockets (eine Antwort nach genau einem
  Takt, 4 001 ms; ein Takt eine Zeile für zwei Geräte; Schlafen und Aufwachen mit Sockets; Entzug trennt), dazu 11 Prüfungen der App im
  Browser (Anmelden am Desktop, Häuser aus R2, Markieren; ein zweites Gerät tritt am Telefon per Code bei und sieht es; offline gesetzt
  behält es seine Änderung im Gerät und liefert sie nach dem Wiederverbinden; keine abgewiesene Anfrage außer der erwarteten).
- Dabei gefunden: Anwesenheit wurde ohne Befehle nie gemeldet (kein Takt geplant); die Karte zeichnete Häuser, die nach dem ersten Blick
  aus R2 kamen, nie; eine Kamerafahrt ohne Animation löst in MapLibre sofort ein Ereignis aus, dessen Handler die Karte ein zweites Mal
  griff und die Seite abbrechen ließ (der Grund, warum das mal ging und mal nicht); ein Mitglied fragte die Personenliste ab, die es nicht
  sehen darf.

**Oberfläche, Arbeitsmodus: die Werkbank statt des Markierpanels** (`fm-app/src/screens/bench/`, `style/42-bench.css`).

- Vorher lag beim Markieren dauerhaft ein Panel von 196 px (23 % eines 390×844-Telefons) unten: Gebiet mit Zurück und Fertig, drei große
  Statusknöpfe, fünf Werkzeuge. Dazu oben der Live-Streifen und beim Ankommen ein Hinweistext.
- Jetzt eine Pille aus fünf runden Feldern (Fortschritt, Status als Farbscheibe, Werkzeug, Zurück, Fertig): 56 px hoch und 264 px breit (gemessen bei 390×844: 68 px vom unteren Rand),
  links und rechts bleibt Karte. Antippen von Status oder Werkzeug faltet dieselbe Pille in eine Zeile der Wahlmöglichkeiten um (Spalten
  von `0fr` zu `1fr`, ohne Messen); eine Wahl faltet zurück. Schneller in einem Zug: draufdrücken, auf die Wahl ziehen, loslassen (die Wahl
  unter dem Finger hebt sich, ein leichter Vibrationsimpuls je Raster). Ein Tipp auf die Karte faltet zu und markiert nichts; Escape ebenso.
- Während ein Finger wischt, eine Schlinge zieht oder die Karte schiebt, blendet die Pille aus und kommt danach zurück. Mehrere gesetzte
  Häuser und „Zurück“ melden sich als kurze Blase über der Pille statt als Snackbar; Fehler bleiben Snackbar. Der erste Punkt einer Strecke
  zeigt sich als Punkt am Werkzeug statt als Text. Der Live-Streifen ist beim Arbeiten und Zeichnen am Telefon aus; die Kartenleiste
  rückt nach oben. Zeichnen eines Gebiets hat dieselbe Pille (Abbrechen, Ecken, letzte Ecke weg, Fertig). Tasten am Desktop wie bisher.
- Bewiesen in Headless-Chromium (`node scripts/fm-e2e/bench-flow.mjs`, 65 Prüfungen): 360 und 390 px, Tablet 820, Desktop 1280 dunkel;
  Höhe ≤ 56 px und ≤ 72 px vom unteren Rand, passt in die Breite; Antippen- und Zieh-Auswahl, Loslassen daneben wählt nichts, Kartentipp
  faltet ohne zu markieren, Zurücktreten beim Lasso und Wiederkommen, Blase mit der Zahl, Zurück, Tasten, Zuschauer ohne Schreibangebot,
  Zeichnen ab drei Ecken. Nicht geprüft: echte Telefone (Vibration, Daumenreichweite, iOS-Safari).

**Schritt 6, Aufräumen: begonnen.** Entfernt: die App aus 6 (`flyermap-web`), `flyermap-sync`, `flyermap-search` und ihre Skripte und
Abläufe (`rs-web-*`, `rs-e2e/app-local.sh` mit `local-*.mjs`); der Server-Ablauf aus 6 nimmt die erfundene Quelle aus `fm-maps`. Bewusst
**nicht** entfernt: `flyermap-worker` mit `flyermap-wire` und `flyermap-rights`, weil der Release-Workflow für Unstable ihn (hinter der
Variablen `RUST_API_ON_UNSTABLE`) noch baut und ausliefern kann; das entscheidet der Eigentümer. Noch im alten Bereich und per Pfad
eingebunden: Engine, Pack, Gebietsgeometrie, `host` und `identity`. Das Verzeichnis ist umgezogen (siehe unten).

**Arbeitsmodus: die Bank (aus dem Zweig einer anderen KI übernommen und geprüft).** Die kleine Pille mit Fortschritt, Status, Werkzeug,
Zurück und Fertig, die sich an Ort und Stelle aufklappt (auch mit einer Geste: drücken, schieben, loslassen), ersetzt die große Markierleiste.
Übernommen mit ihren Prüfungen; geändert: sie sitzt rechts unter dem Daumen (eine Einstellung legt sie für die linke Hand nach links), auf dem
Telefon verschwindet beim Arbeiten auch die Suche. Nicht übernommen: die Änderung an `AGENTS.md`, die das private Kontext-Repo für veraltet
erklärt (das muss der Eigentümer selbst sagen); übernommen nur die Prüfbefehle von 7.

**Start ohne Netz: gebaut, zum Teil bewiesen.** Ein Service Worker hält die Dateien der App (ein Zwischenspeicher je Build) und jedes gesehene
Stück der Karte (unveränderlich, also für immer); die App merkt sich die zuletzt geöffnete Aktion und bietet ohne Server „Weiter in …“ an.
Bewiesen ist im Browser, dass der Service Worker die Seite übernimmt und App und Stück hält; der Neustart selbst ohne Netz ließ sich mit
Playwrights Offline-Schalter nicht verlässlich nachstellen und bleibt für ein echtes Gerät.

**Passkeys: gebaut und geprüft.** Auf dem Start „Mit Passkey anmelden“, in den Einstellungen „Passkey für dieses Gerät anlegen“; die
Zeremonie macht der Server von 6, die App trägt nur. Der App-Flow legt mit einem virtuellen Authenticator in Chromium einen Passkey an, meldet
sich ab und wieder an (auf `localhost`, weil WebAuthn einen Namen braucht). Dabei gefunden und behoben: beim Verlassen einer Aktion blieb
`onclose` am WebSocket hängen, nachdem seine Closure schon freigegeben war.

**Ableiten im Hintergrund: gebaut und geprüft.** `fm-derive` (Ring 2, ein eigenes Wasm von 186 kB gezippt, nur `fm-maps`) läuft in einem
Web Worker; dort werden die Antwort gelesen, die Straßen-Engine gerechnet und die Bytes gehasht. Gemessen nativ auf einer dichten Zelle:
Ableiten 46 ms, Versiegeln 7 ms; Lesen 7 ms und Zusammensetzen 6 ms bleiben beim Öffnen auf dem Hauptthread (klein genug). Ohne Worker
rechnet die App dasselbe selbst. Dabei gefunden und behoben: die Rückmeldung „… Häuser“ hing an einem `Callback` des Formulars, das beim
Speichern schon zu war; im echten Server-Pfad (schon immer asynchron) wäre das eine Panik gewesen. Der Bench-Flow zeichnet jetzt ein Gebiet
zu Ende und prüft Häuser und Worker; sein Check „ein Tippen markiert nichts“ las nur gerade Gezeichnetes und wackelte, er liest jetzt den
Zustand der Karte.

**Gerätespeicher: getrennt nach Wichtigkeit, gebaut und geprüft.** Der Ausgang (unbestätigte Änderungen) bleibt in `localStorage`: klein und
sofort geschrieben; schlägt das Schreiben fehl, macht die App Platz (alte Kopien) und sagt es sonst einmal, statt es zu verschlucken. Die Kopie
der Aktion (kann viele MB groß sein) liegt in IndexedDB, gesammelt geschrieben (höchstens einmal je Sekunde, sofort beim Verlassen der Seite);
dass sie veraltet ist, steht sofort als kleine Marke daneben. Weil die beiden jetzt zu verschiedenen Zeiten geschrieben werden, gilt eine Regel
aus `fm-client` (`StoredOutbox::keeping`): der gespeicherte Ausgang gibt keine quittierte Änderung her, bevor die gespeicherte Kopie sie hält.
Gefunden hat das der neue Browser-Check, bewiesen ist es im Test-Rig mit einem App-Kill genau zwischen beiden Schreibvorgängen (Gegenprobe
fällt). Der App-Flow lädt das Telefon neu, nimmt ihm das Netz und öffnet die Aktion aus der Kopie, mit dem offline gesetzten Status.

**Mein Standort: gebaut und geprüft.** Ein Knopf an der Kartenleiste: suchen, dann Punkt mit Genauigkeitskreis in einem Blau, das kein
Status benutzt, und die Karte folgt; ein Finger, der die Karte zieht, lässt sie los (der Punkt bleibt), ein Tippen holt sie zurück, noch eines
blendet aus. Ohne Freigabe sagt die App, wo man sie erteilt. Die Position verlässt das Gerät nicht. Der Bench-Flow prüft das mit einer
gesetzten Position in Chromium, auch das Weiterwandern und den abgelehnten Fall.

**Abmelden auf geteilten Geräten.** Abmelden löscht alles, was die Person auf dem Gerät hält (Ausgang, Kopie, Marke, zuletzt geöffnete
Aktion); nur die Kartenstücke bleiben, sie gehören niemandem. Liegt noch Ungesendetes im Ausgang, fragt die App vorher und sagt, wie viel
verloren ginge. Geprüft im App-Flow (Abbrechen lässt alles, Abmelden räumt localStorage und IndexedDB).

**Lesen wartet nicht auf den Takt (gefunden im App-Flow).** Blatt, Snapshot und Nachholen wurden mit 503 abgewiesen, solange ein Takt offen
war, also bis 4 s nach jeder Änderung; in einer belebten Aktion fast immer. Jetzt speichert der Durable Object den offenen Takt bei einer
Leseanfrage sofort (ein früher Takt, die Sockets hören ihn wie jeden) und antwortet; gelesen wird weiter nur Gespeichertes. Test in
`fm-edge/tests/serve.rs` mit Gegenprobe.

**Das Verzeichnis in `fm/` (Schritt 6, erledigt).** `fm-directory` (Ring 1) trägt Personen, Anmeldung (Passwort, Passkeys, zweiter
Faktor, Wiederherstellung), Sitzungen, Einladungen, Grants und Audit; Speicher, Zeit, Zufall und Schlüsselableitung kommen über `Env` und
`flyermap_host::db`, die WebCrypto-Ableitung liegt im Rand (`fm-edge`). Entfernt: der Aktion-Teil und das Protokoll von 6
(`flyermap-aktion`, `flyermap-protocol`, die DO-Hülle, der Live-Kanal von 6) und die Karten von 6 in D1 (`/v6/maps/…`,
`/v6/aktionen/:id/gebiete/:id/map` waren im Rand von 7 noch erreichbar und rechneten auf dem Server; jetzt 404). Die Sicherheitstests des
Verzeichnisses vor den Aktionen (Fremde wecken nichts, ein gefälschter Link-Header zählt nicht, das Ende eines Grants wirkt sofort, Kicks
treffen genau die richtigen Verbindungen, fremde Seiten bekommen keinen Socket) sind mitgezogen, gegen eine Attrappe der Aktionen.
Dabei gefunden und behoben: der Durable Object prüfte Kicks mit „oder“ statt „und“; das Abmelden eines Geräts trennte alle Geräte der
Person. Jetzt gilt eine Regel (`Kick::hits_one`) in Verzeichnis und Durable Object; der Rand-Flow prüft es auf workerd.

**Gemessen wie auf einem Mittelklasse-Telefon** (`node scripts/fm-e2e/measure.mjs`: Chromium, CPU vierfach gedrosselt wie Lighthouses
„mid-tier mobile“; kein echtes Telefon). Antippen bis Farbe: Median 42–45 ms, schlechtester 51–65 ms. Ein neues Gebiet anlegen:
rund 1 s bis „… Häuser“, der Hauptthread am Stück höchstens 60–106 ms blockiert. Vorher waren es 439 ms, weil das 2-MB-Stück einer Zelle
auf dem Hauptthread mehrfach gehasht und gelesen wurde; jetzt prüft, liest und schneidet der Hintergrund-Thread die Stücke eines Gebiets
(`fm_maps::ground`, `fm-derive`) und schickt nur die Häuser im Umriss zurück. Das gilt auch für jedes Öffnen eines Gebiets.

**Echter Neustart ohne Server: bewiesen.** Der App-Flow beendet den Server (keine Emulation), lädt das Telefon neu und arbeitet weiter
(Start aus dem Service Worker, Weiter in der Aktion, Häuser und Status aus dem Gerät, neue Markierung im Ausgang). Gefunden und behoben:
Cloudflares Assets leiten `/index.html` auf `/` um; der Service Worker hielt die umgeleitete Antwort, die Chrome für eine Navigation nicht
nimmt; ohne Netz wäre die App auf echten Geräten nicht gestartet. Ebenfalls gefunden: die Snackbar und der Startbildschirm schrieben nach
einem Timer oder einer Netzanfrage in Werte einer schon verlassenen Ansicht (Panik, wenn man innerhalb von 4 s die Ansicht wechselt).

**Ton und Vibration: gebaut und geprüft.** Beides bleibt als Wahl auf dem Gerät (`localStorage`, `fm-sound`, `fm-vibrate`). Der Ton ist
aus, bis jemand ihn einschaltet (auf der Straße keine Überraschung). Ein Browser ohne `navigator.vibrate` (Safari auf dem iPhone) zeigt keinen
Vibrationsschalter, nur den Ton. Bewiesen im Bench-Flow (Abschnitte 7 und 7b, Release-Build): ohne Ton am Anfang, beide Wahlen überstehen ein
Neuladen, eine Markierung erklingt genau einmal, ohne Vibration kein Schalter. Gegenproben: Ton von Anfang an, Ton bzw. Vibration nicht
gespeichert, Ton nie gespielt, Schalter immer gezeigt; jede machte den Flow an der erwarteten Prüfung rot. Ein Debug-Build ist für die
Zeitgrenzen des Flows zu langsam (er scheitert dort schon ohne Fehler); Gegenproben deshalb nur mit `--release`. Nicht geprüft: echter Ton
auf einem Telefon (Lautstärke, stummgeschaltetes iPhone).

**Kartenstücke in Workers KV statt R2: gebaut und lokal geprüft.** R2 verlangt im Konto eine Zahlungskarte, KV nicht (§5, §5a). Der Rand
prüft beim Hochladen Recht, Größe, Namen und den Kopf `{"v":1,` (`fm_maps::looks_like_piece`, beim Format, damit Rand und Format nicht
auseinanderlaufen), nicht mehr das ganze Stück. Bewiesen: ein nativer Test, dass jedes abgeleitete Stück mit dem Kopf beginnt und
Verwandtes (`{"v":10,`, `v` nicht vorn, Leerzeichen davor) nicht durchgeht (Gegenproben: Kopf ohne Komma, `v` nicht als erstes Feld); in
workerd mit lokalem KV der Rand-Flow (34 Prüfungen, neu: Bytes ihres Namens ohne Kopf → 422; Gegenprobe ohne Kopfprüfung → 201, rot) und
der App-Flow (25). Was der Rand damit annimmt, ohne es ganz zu lesen: Bytes mit richtigem Kopf und Namen, die kein gültiges Stück sind. Sie
werden auf jedem Gerät beim Lesen abgewiesen und können nur in einer Aktion angeheftet werden, in der der Hochladende zeichnen darf.

**Häuser, die nach „Hier verteilen“ kommen: zwei Fehler gefunden und behoben.** Gefunden, weil der Bench-Flow nach dem Öffnen im
Hintergrund in etwa jedem zweiten Lauf in Abschnitt 7 hängen blieb; im Nachbau mit Protokoll der Nachrichten an den Hintergrund-Worker
eingegrenzt. (1) Die Karte las den Memo `made` nur mit `track()`; ein so verfolgter Memo wird nie berechnet und folgte deshalb nie `rev`.
Kam die Antwort des Workers auch nur Millisekunden nach dem Tipp auf „Hier verteilen“, blieb die Karte leer (im Nachbau 1 von 8 bis
2 von 12 Läufen). (2) Danach sichtbar: das Neuzeichnen der Häuser löscht ihre Farben, und die Farbwirkung lief, je nach Reihenfolge,
vorher; alle Häuser erschienen grau, auch erledigte. Jetzt liest die Wirkung den Memo, und Farben und Markierungen zeichnen nach jedem
Neuzeichnen (`drawn`). Bewiesen mit Abschnitt 8 des Bench-Flows, der den Worker absichtlich 1,5 s verzögert (spät gekommene Häuser
erscheinen, und in ihren Farben); Gegenproben: nur `track()` → „drawn when they come“ rot; Farben ohne `drawn` → „in their colours“ rot
(3 von 3). Danach vier volle Läufe grün.

**Overpass:** die Umgebung erlaubt den Host jetzt, aber `overpass-api.de` setzt die Verbindung von hier aus zurück (20 Versuche über
10 Minuten). Der Weg bleibt bis zu einem Versuch auf einem echten Gerät ungeprüft.

**Schritt 6, Aufräumen: erledigt (ADR-0040).** Auf diesem Zweig liegt nur noch 7. Die fünf Crates, die 7 aus `flyermap-rs/` holte,
liegen jetzt in `fm/`: `fm-area` (Ring 0), `fm-engine`, `fm-pack`, `fm-identity`, `fm-host` (Ring 1); die Engine ohne C-Schnittstelle,
Kacheln, Vektorkacheln, Sitzung und Suche, `fm-pack` ohne gzip- und Binärpakete. Kein `unsafe` mehr im Arbeitsbereich, auch nicht
erlaubt. Entfernt: `flyermap-rs/` ganz (mit dem Rust-Worker von 5 und `wire`, `rights`, `core`, `diag`), die TypeScript-App und der
TypeScript-Worker von 5 samt Tests, Migrationen, Skripten und allen Workflows von 5, die Doku nur für 5; die Pläne bis 061 liegen in
`plans/completed/`. Produktion wird aus `main` gebaut und bleibt davon unberührt. Offen: `fm-host` mischt Traits und Plattformseite
(hinter `cfg(wasm32)`, für die native Ringprüfung unsichtbar); aufteilen in Ring 1 und Ring 2.

**Deploy: eigene Instanz, über GitHub Actions.** `scripts/fm-edge-deploy.sh` legt `flyer-map-7` an (D1 `flyer-map-7-db`, KV
`flyer-map-7-pieces`) und fasst nichts Bestehendes an. Aus dieser Umgebung geht es nicht ganz: der Proxy setzt in jede Anfrage an
`api.cloudflare.com` den gespeicherten Token in den `Authorization`-Kopf, auch in das Hochladen der App-Dateien, das wrangler mit einem
eigenen kurzlebigen Token (JWT) im selben Kopf macht; Cloudflare antwortet 401 (geprüft: ein beliebiger anderer Wert im Kopf ergibt
ebenfalls „Token gültig“). D1, KV und das Schema sind von hier aus angelegt. Gebaut und ausgeliefert wird deshalb in GitHub Actions
(`.github/workflows/fm7-deploy.yml`, bei `[deploy-fm7]` in der Commit-Nachricht oder von Hand) mit dem eigenen Secret
`FM7_CLOUDFLARE_API_TOKEN`; die zwei Secrets des Workers setzt `SECRETS=only` von dort, wo der Einrichtungsschlüssel liegt, damit er nie
durch einen Runner oder ein Log geht.

**Messung der Blockade beim Anlegen: in dieser Umgebung nicht stabil (2026-11-28).** `measure.mjs` verlangt, dass der Hauptthread beim
Anlegen eines Gebiets höchstens 150 ms am Stück blockiert (CPU vierfach gedrosselt). Wiederholt gemessen: der Stand vor dem Fix der späten
Häuser (`6ac7135`) 116/165/137/119 ms, der jetzige 95/162/180/126 ms; über der Grenze also beide, 1 bzw. 2 von 4 Läufen. Das Profil
(`PROFILE=1`) legt rund 950 bis 1 100 ms der Spanne in „(program)“, also in den Browser selbst (Headless-Chromium zeichnet WebGL ohne
Grafikkarte in Software); Rust/Wasm, `derive.js` und MapLibre-JS tragen je einstellige bis niedrige zweistellige Millisekunden bei. Die
Grenze ist deshalb hier kein verlässliches Tor; ob ein Telefon mit Grafikkarte darunter bleibt, zeigt erst die Messung auf echten Geräten.
Nicht verändert: die Grenze selbst. Einmal hing außerdem „Antippen bis Farbe“ (ein angetipptes Haus ohne Farbe nach 10 s, Zeile 91),
nicht wiederholt; ungeklärt.

**Noch nicht da (ehrlich):** Overpass vom Gerät aus (siehe oben), die Messung auf echten Telefonen. Die Probe-Aktion lebt nur im Speicher und
ist nach Neuladen frisch.
