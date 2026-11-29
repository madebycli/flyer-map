---
status: Arbeitsliste (Stand 2026-11-28), wird beim Erledigen nachgeführt; Architektur und Begründungen stehen in Plan 062
---

# 063: Was offen ist

Gesammelt aus der Arbeit am 2026-11-28 (Deploy der eigenen Instanz, Aufräumen, Gespräch mit dem Eigentümer). Jeder Punkt sagt, woher er
kommt und woran er erledigt ist. Erledigtes wird gestrichen, nicht gelöscht, bis es in Plan 062 §11 steht.

## A. Die Instanz `flyer-map-7` (https://flyer-map-7.flyer-map.workers.dev)

1. **„Neue Aktion“ in der App.** Ein Inhaber ohne Aktion sah nur „Lass dir eine Einladung geben“; die erste Aktion musste über die API
   angelegt werden. Angeboten, wenn `decide(ManageAktion, Organisation)` es erlaubt; der Server entscheidet. Erledigt, wenn ein Inhaber im
   Browser-Ablauf eine Aktion anlegt und ein Mitglied den Knopf nicht sieht.
2. **Erste Einrichtung ohne Skript.** Die erste Organisation entsteht nur mit dem Einrichtungsschlüssel über die API (für den Eigentümer
   von Hand gemacht: Konto `inhaber`, Organisation „Flyer Map“). Entweder ein Bildschirm „Einrichten“ (Schlüssel, Name, Passwort), oder ein
   Skript, das dem Eigentümer ein Startpasswort sicher gibt. Erledigt, wenn eine frische Instanz ohne Handarbeit benutzbar ist.
3. **Testdaten aus der echten Instanz entfernen.** Der Rand-Flow hat dort Test-Organisationen („Verein“, „Verein (Test)“, Personen
   `kim*`, „Mio“) angelegt. Erledigt, wenn nur noch die Organisation des Eigentümers da ist (über die D1-Abfrage geprüft).
4. **Rand-Flow gegen die echte Instanz wiederholbar machen.** Der zweite Lauf scheiterte an festen Namen (409, behoben: Name je Lauf), der
   dritte brach danach ohne Meldung ab (Node-Absturz, Ursache offen). Erledigt, wenn er zweimal hintereinander gegen die Instanz grün ist.
5. **Rechenzeit über 10 ms** (Gratistarif: 10 ms CPU je Anfrage), gemessen mit `wrangler tail`: Aktion anlegen 34–59 ms, `GET /v6/me`
   6–45 ms (Median 18), Passwort-Anmeldung 39, Abmelden 34, Einladung einlösen 28, Befehle im Durable Object bis 24, Live-Kanal 10–12.
   Unter 10: Kartenstück hochladen ≤ 5, Snapshot ≤ 6, Einladungen 4–6, Weckzeiten ≤ 8. Cloudflare hat bisher keine Anfrage abgewiesen.
   Klären: Kaltstart (Größe des Worker-Wasm) gegen Arbeit je Anfrage; PBKDF2 über die Plattform-Kryptografie (Plan 062, Risiko 1).
   Erledigt, wenn jede häufige Anfrage im warmen Zustand unter 10 ms liegt oder der Grund dokumentiert ist, warum nicht.
6. **App auf der echten Instanz prüfen:** laden, anmelden, Gebiet zeichnen (Ableiten auf dem Gerät, Hochladen nach KV, Anheften),
   markieren, zweites Gerät. Der App-Flow lief bisher nur lokal in workerd.
7. **Overpass vom Gerät aus** auf der deployten App (Plan 062 §11; aus der Sandbox wird die Verbindung zurückgesetzt). Ergebnis ehrlich in
   den Plan.
8. **Der Eigentümer:** Startpasswort durch einen Passkey ersetzen, die Datei mit den Zugangsdaten löschen; Messung auf echten Telefonen.

## B. Frische Architektur ohne Altlasten (Wunsch des Eigentümers: neues Konto, nichts muss zu Altem passen)

9. Pfade `/v6/...` und `/v7/pieces` vereinheitlichen (z. B. `/api/...`), Protokollversion nicht mehr „v6“ nennen.
10. Die Migrationen des Verzeichnisses aus 6 zu einem sauberen Anfangsschema zusammenfassen (die Instanz ist neu; die Testdaten gehen mit).
11. Die Engine aus der Byte-Gleichheit mit der TypeScript-Engine von v5 lösen (camelCase, JS-Zahlenformat); die goldenen Vektoren bleiben
    als Verhaltensprüfung.
12. Namen und Kommentare „aus 6“, „v5 request“ (im Log des Rands) bereinigen.
13. `fm-host` teilen: Traits (Ring 1) und Plattformseite D1/Worker (Ring 2); heute sieht die native Ringprüfung die Plattformseite nicht.

## C. Prüfungen und Werkzeuge

14. **`measure.mjs`, Blockade ≤ 150 ms**, in dieser Umgebung nicht stabil (alter und neuer Stand reißen sie in 1–2 von 4 Läufen; das Profil
    legt die Zeit in Software-WebGL). Eine Messung finden, die App-Arbeit von Zeichenarbeit trennt, oder auf echten Geräten messen.
    Nachtrag 2026-11-29 (N5–U9): 2 von 6 Läufen über 150 ms (155, 196), die anderen 80–99 ms. Gleicher Ablauf über den Suchbefehl, alter
    gegen neuen Stand je 4 Läufe: 86–96 gegen 79–96 ms. CPU-Profile beider Wege gleich (über 1,1 s „(program)“). Behoben: die Messung fand
    manchmal zu wenige offene Häuser (die Probe-Aktion würfelt nach der Uhr); sie zoomt jetzt auf die offenen Häuser.
15. Zwei einmalige, nicht wiederholte Hänger: Bench-Flow (eine Zeitüberschreitung in einem Mutantenlauf), `measure.mjs` Zeile 91
    (angetipptes Haus ohne Farbe). Beobachten; beim nächsten Auftreten Ort und Zustand festhalten.
16. GitHub Actions: zwei Läufe starteten ohne Runner (sofort „failure“), ein Neustart lief. Beobachten.
17. Actions auf Node 24 umstellen (checkout/setup-node/cache v4 sind als Node 20 markiert).
18. Beim Anheben der Rust-Version (fest: 1.97.0): die neue Clippy-Regel `result_unit_err` (`fm-app/src/core/directory.rs`, `me()`) mit einem
    eigenen Fehlertyp lösen.
19. `fm-app/src/core/mod.rs` hat 356 Zeilen (weiche Grenze 300): teilen.
20. Eine CI für `scripts/rs-check.sh` auf jedem Push (heute prüft nur der Deploy-Workflow vor dem Ausliefern).

## D. Oberfläche (Regel: im Arbeitsmodus gehört der Bildschirm der Karte, Plan 062 §7)

21. Prüfen, ob es in der App gibt: Passwort ändern, Organisation und Aktion umbenennen, Aktion archivieren. Fehlendes nachziehen.
22. Rückmeldungen ohne Erklärtexte halten; Erklärungen nur in der Hilfe.
