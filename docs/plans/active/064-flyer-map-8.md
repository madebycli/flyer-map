---
status: aktiv (2026-11-29). Ziel: Flyer Map 8 = Flyer Map 7 poliert, plus der Funktionsumfang von v5, plus die Bedienung, die der Eigentümer
beim Testen am 2026-11-28/29 beschrieben hat. Keine großen neuen Funktionen (Standort teilen, tiefe Statistik kommen danach).
basis: v7 = Commit 8ca3ed9 (Tag nicht pushbar aus dieser Umgebung). Architektur: Plan 062 (gilt weiter).
abhaken: GitHub-Issue „Flyer Map 8: Abhakliste“ (gleiche Nummern). Hier steht, was gemeint ist; dort, wie weit es ist.
---

# Plan 064: Flyer Map 8

## Wie dieser Plan zu lesen ist

Jeder Punkt hat eine Nummer (`B1`, `U3`, …), eine Zeile „was“ und, wo nötig, „gemeint ist“ und „fertig, wenn“. v5 = die TypeScript-App vor
dem Umbau (Code in Commit `63f87f8`, `src/v5/app/`); dort nachsehen, wie es war, aber nicht abschreiben, sondern auf die Architektur von 7
bringen (Regeln in `fm-domain`/`fm-rights`, Oberfläche nur Ansicht, Plan 062 §2). Rechte entscheidet der Server; die Oberfläche bietet an,
was `decide` erlaubt.

Leitlinien des Eigentümers für die Oberfläche:
- Google-Maps-Gefühl: die Karte ist alles, Bedienelemente schwimmen darüber, wenig und klar. Kein Erklärtext in der Oberfläche.
- Symbole statt Beschriftung, wo das Symbol eindeutig ist (z. B. Gebiet zeichnen: Stift-Symbol wie in v5, nicht „Gebiet zeichnen“).
- Die Werkbank (Markierleiste von 7, eine Zeile, die sich auffaltet) bleibt; die Morph-Idee von v5 wandert in den Marker-Knopf (N5).
- Telefon und Tablet (bis iPad-Größe) haben dieselbe, mobile Bedienung. Nur der Desktop darf eine feste Seitenleiste haben.
- Große Sichten (Gebiete, Läufe, Team, Zugänge, Einstellungen) öffnen als Vollbild-Seite (wie in 7 bei Gebiete/Läufe/Team), kleine Dinge
  (ein Haus, eine Bestätigung) als Blatt.
- Nichts Schwebendes verdeckt, was man braucht (2026-11-29): Knöpfe über der Karte, Menükarte, Werkbank, Meldungen und Blasen liegen nie auf
  Inhalt oder Informationen, die man lesen oder antippen muss; Listen lassen sich über schwebende Knöpfe hinaus scrollen, Meldungen stehen
  über den Knöpfen. Gilt für jede Oberfläche; der Bench-Flow prüft es, wo es neu dazukommt.
- Es muss mit vielen Gruppen, Gebieten, Zugängen und Läufen gehen (Hunderte): Listen brauchen Suche, Auswahl braucht Dropdown statt
  Punktreihe.

## B: Fehler

Befund 2026-11-29 (nachgestellt im Browser): gespeicherte Gebiete überlappen nicht, 7 lehnt das ab („Geht so nicht: es überdeckt ein
anderes Gebiet“). Das „mehrlagige“ Bild entsteht beim Zeichnen und beim Lasso: ein Umriss oder eine Schlinge, die sich selbst kreuzt, wird
als Fläche mit wechselnden Löchern gefüllt. B1–B3 haben damit eine gemeinsame Wurzel (Selbstkreuzung zulassen und so zeichnen) plus das
fehlende Andocken an Nachbarn.

- **B1 Gebiete überlappen und „wackeln“.** Zeichnet man ein Gebiet über ein anderes, liegen sie übereinander statt sauber aneinander, die
  Ränder flackern beim Bewegen. v5 (5.6) hatte das gelöst: ein neues Gebiet übernimmt die Grenze des Nachbarn (`fm-area`: `snap`,
  `connect`). Fertig, wenn ein neues Gebiet an ein bestehendes andockt (gemeinsame Kante, kein Überlappen) und nichts flackert.
- **B2 Markierungen außerhalb des Gebiets.** Lasso und Wischen setzen auch Häuser, die nicht im Gebiet liegen, und manche doppelt. Fertig,
  wenn ein Werkzeug nur Häuser des Gebiets trifft, in dem gearbeitet wird, und jedes Haus einmal.
  Stand 2026-11-29 (Wunsch des Eigentümers: gefüllte Fläche wie in v5): das Lasso wird wie in v5 auf einer eigenen Bildschirm-Ebene
  gezeichnet, durchscheinend gefüllt (20 %) nach der Gerade-Ungerade-Regel, mit der auch die Häuser gewählt werden (`geo::contains`), in
  der Akzentfarbe (U10). Eine sich kreuzende Schlinge füllt sauber. Gewählt werden nur Häuser des Gebiets, in dem gearbeitet wird, jedes
  einmal (`Index::houses_in`).
- **B3 Selbst kreuzender Umriss.** Beim Zeichnen kann der Umriss sich kreuzen (Hinweis kommt, Speichern geht trotzdem bzw. das Ergebnis
  ist zerrissen, siehe Bildschirmfoto vom 2026-11-29). Fertig, wenn ein kreuzender Umriss nicht gespeichert werden kann und die Stelle
  zeigt.
- **B4 Wischen zeichnet eine dünne gerade Linie** statt eines Markerstrichs. Gemeint: wie ein Textmarker, breit, halbtransparent, folgt
  dem Finger (v5: Pinselbreiten S/M/L).
- **B5 Werkbank-Knöpfe abgeschnitten.** In der aufgeklappten Zeile werden die Knöpfe oben und an den äußeren Enden abgeschnitten (bei
  Druck/Hervorheben noch mehr), die Rundungen von Knopf und Leiste passen nicht zusammen. Fertig, wenn nichts abgeschnitten wird und die
  Radien konzentrisch sind (äußerer Radius = innerer + Abstand).
- **B6 Werkbank ruckelt beim Auf- und Zuklappen** (Telefon). Fertig, wenn die Bewegung flüssig ist (nur `transform`/`opacity` animieren,
  keine Breiten-/Spalten-Animation, oder eine gemessene Alternative).
- **B7 Zurücksetzen auf „offen“ fehlt.** Ein falsch markiertes Haus lässt sich nicht wieder auf „nicht erledigt“ setzen (außer erneutes
  Tippen im Tippen-Werkzeug). Gemeint: ein vierter Status „Offen“ in der Werkbank (Radierer), wie in v5.
- **B8 Neue Gruppen erscheinen nicht.** Eine angelegte Gruppe ist da, wird aber nirgends angezeigt (keine Gruppenübersicht).
  Ursache (2026-11-29): die Gebiete-Liste ließ Gruppen ohne Gebiet weg. Behoben: sie stehen mit „Noch kein Gebiet“ darin.
- **B9 Wer per Einladung beitritt, fehlt in der Personenliste** (Team), obwohl er einen Namen angegeben hat.
  Ursache (2026-11-29): auf der echten Instanz lud die App die Personen nur beim Betreten der Aktion, und die Team-Seite übernahm eine
  später eintreffende Antwort nicht. Behoben: die Seite folgt der Liste, fragt beim Öffnen neu und wenn jemand online kommt, der nicht
  darin steht (höchstens alle 10 s, eine zu frühe Frage wird nachgeholt). App-Flow prüft es in workerd.
- **B10 Mitglieder können keinen Lauf starten.** Läufe gehören zu den Mitgliedern (Helfern), nicht nur zur Gruppenleitung (`fm-rights`).
- **B11 Läufe erscheinen erst nach Neuladen** bzw. sehr spät (Live-Streifen, Läufe-Liste).
- **B12 Fortschrittsleiste: die Endpunkte sitzen schief** (links unter, rechts über der Linie).
- **B13 Schließen-X in Blättern zu nah am rechten Rand.**
- **B14 Rechenzeit über 10 ms** auf einigen Anfragen (siehe Plan 063 A5) – gehört zur Infrastruktur, hier nur erwähnt.
- **B15 Listen zeigen späte Zahlen nicht** (gefunden 2026-11-29 beim Bau von N1): die Zeilen der Gebiete- und Läufe-Liste waren nach Name
  bzw. Anzahl verschlüsselt (`For key`), nicht nach dem, was sie zeigen. Kamen die Häuser eines Gebiets später (Hintergrund-Thread), blieb
  „0 Häuser · 0 %“ stehen, bis die Liste neu geöffnet wurde (Desktop: sofort sichtbar). Behoben: der Schlüssel enthält, was die Zeile zeigt;
  der Bench-Flow wartet auf dem Desktop, bis die Zahl kommt. Kann ein Teil von B11 sein (Zahlen eines Laufs blieben stehen).

## N: Navigation auf Telefon und Tablet (ersetzt U1, U2, U4; Entwurf vom 2026-11-29, Eigentümer: keine Leiste unten, kein schwebendes
Dock, keine Knöpfe in jeder Ecke)

Leitidee: **die Suchleiste ist die Navigation.** Oben genau eine Leiste, unten genau ein Knopf (der Marker), sonst nichts Festes. Was man
antippt, verwandelt sich (Leiste → Startfeld → Seite; Marker → Wahl → Werkbank); nur `transform`/`opacity` bewegen sich, mit Federn.

- **N1 Startfeld.** Antippen der leeren Suchleiste klappt sie nach unten zu einem Panel gleicher Breite auf: eine Zeile Orte (Gebiete,
  Läufe, Team, Einladen), „Gerade unterwegs“ (laufende Läufe, antippen = folgen), die eigenen Gebiete mit Fortschritt (antippen = hin).
  Tippen macht daraus die Suche (Straßen, Häuser, Gebiete, Befehle wie „zeichnen“, „alles zeigen“). Ersetzt den Menüknopf.
- **N2 Seite aus der Leiste.** Ein Ort öffnet sich als Vollbild-Seite, deren Kopf die verwandelte Suchleiste ist: Zurück, Titel, und das
  Feld filtert die Liste (U11 damit erledigt). Die Hauptaktion der Seite (Neue Gruppe, Gebiet zeichnen) rechts im Kopf.
- **N3 Avatar** in der Leiste: Konto, Einstellungen, Hilfe.
- **N4 Live-Punkt.** „X unterwegs“ als pulsierender Punkt mit Zahl in der Leiste statt einer eigenen Zeile darunter; die Kartenknöpfe
  sitzen so immer direkt unter der Suche.
- **N5 Ein Knopf unten: der Marker** (v5-Form, unten rechts, Linkshänder links). Tippen → kleine Karte darüber: Gebiet (nur bei mehreren),
  dann „Mitmachen“ / „Lauf starten“ / „Ohne Lauf“ (U5). Danach wird der Knopf zur Werkbank; „Fertig“ faltet sie in den Knopf zurück.
  „Gebiet zeichnen“ liegt auf der Gebiete-Seite und in den Befehlen, nicht als zweiter Knopf.
- **N6 Kartenknöpfe schmal:** Standort, Plus, Minus als Säule unter der Suche; der Kompass nur, wenn die Karte gedreht ist; „Alles zeigen“
  als Befehl.
- **N7 Platz auf Zuruf:** Tipp auf eine leere Kartenstelle blendet alles Schwebende aus, ein zweiter holt es zurück; beim Verschieben der
  Karte treten die Elemente zurück und kommen nach dem Loslassen wieder.
- **N8 Desktop** bleibt: Seitenleiste, Liste, Details rechts.

Stand 2026-11-29 (Schritt 1 gebaut, zum Testen):
- N1 erledigt: das Startfeld (Orte Gebiete, Läufe, Team, Einladen – Einladen nur, wer einladen darf; „Gerade unterwegs“; bis zu vier
  Gebiete, in denen man markieren darf, mit Fortschritt). Der Menüknopf ist weg. Tipp auf die Karte oder Escape faltet es zurück.
- N2 erledigt bis auf einen Punkt: der Kopf der Seite ist die Leiste an derselben Stelle (Zurück, Feld filtert die Liste). Die Hauptaktion
  steht vorerst als Knopf oben in der Liste (Gebiete: „Gebiet zeichnen“, „Neue Gruppe“), nicht im Kopf; der Kopf bleibt so ruhig. Escape
  im Feld leert es zuerst, ein zweites geht zurück zur Karte.
- N3: der Avatar öffnet die Einstellungen, die schon Konto (Name, Rolle, Aktion wechseln, Passkey) und Hilfe enthalten; kein eigenes Menü.
- N4 erledigt: Punkt mit Zahl in der Leiste (Telefon, Tablet); ein Tipp öffnet das Startfeld bei den Läufen. Desktop behält die Chips.
- U11 erledigt für Gebiete, Läufe, Personen, Einladungen und die Rollen beim Einladen (gleiche Suche wie die Leiste: jedes Wort, Umlaute
  egal, ein Tippfehler verziehen).
- N5 gebaut (Schritt 2): der Marker-Knopf unten rechts (Linkshänder links), auch auf dem Desktop. Seine Karte fragt das Gebiet (nur bei
  mehreren; die mit laufendem Lauf zuerst, ab sieben ein Suchfeld), dann „Mitmachen“ (Lauf läuft und man darf hinein), „Lauf starten“
  (keiner läuft, man darf starten; das Blatt zum Starten, danach direkt markieren) oder „Ohne Lauf“. Gibt es nichts zu wählen, geht der
  Knopf direkt in die Werkbank. „Neues Gebiet zeichnen“ ist die letzte Zeile der Karte für alle, die zeichnen dürfen; der Stift-Knopf ist
  weg. „Fertig“ beendet auch das Mitmachen.
  Mitmachen heißt: das Gerät meldet seinen Lauf (`ClientMsg::Presence`), nach jedem Wiederverbinden erneut und, wenn der Lauf gerade erst
  auf dem Gerät gestartet wurde, noch einmal, sobald der Server ihn hat. Wer in einem Lauf sein darf, sagt eine Regel in `fm-domain`
  (`judge::may_join`: Lauf läuft, man darf im Gebiet markieren, ein geschlossener Lauf gehört nur dem, der ihn geöffnet hat); der Server
  gibt nur weiter, was sie erlaubt, und leert einen beendeten Lauf. Vorher sandte die App ihren Lauf nie, und der Server nahm jeden an.
  Offen aus U5: Nachtragen in einen beendeten Lauf (D1), Gruppenlink eines Laufs (P6).
- N6 gebaut (Schritt 3), am 2026-11-29 auf Wunsch des Eigentümers ergänzt: „Alle Gebiete zeigen“ steht wieder als Knopf in der Säule.
  Vorher: Kartenknöpfe nur Näher, Weiter weg, Mein Standort; der Kompass erscheint, sobald die Karte gedreht ist, und geht
  mit „Norden oben“ wieder; „Alle Gebiete zeigen“ ist nur noch ein Befehl der Suche.
- N7 gebaut: ein Tipp auf eine leere Kartenstelle (kein Gebiet, kein Blatt offen, es wird nicht gearbeitet) blendet Leiste, Kartenknöpfe
  und Marker aus, der nächste Tipp oder Escape holt sie zurück, ein Tipp auf ein Gebiet ebenso. Beim Ziehen der Karte treten Kartenknöpfe
  und Marker zurück und kommen beim Loslassen wieder. Beim Arbeiten bleibt es, wie es ist (die Werkbank tritt beim Wischen selbst zurück).
- U9 gebaut: die dunkle Meldung (Snackbar) nur noch für Fehler (und künftig Rückgängig). Was gut ging, ist eine kleine helle Notiz über
  dem Knopf unten, die nach gut 2,5 s geht und keine Tipps annimmt; beim Arbeiten dieselben Worte hell über der Werkbank. Wo das Ergebnis
  ohnehin zu sehen ist, wird nichts gesagt (Personen gezählt, Lauf gestartet, „Häuser werden ermittelt“).

Nachtragen in einen beendeten Lauf (Wunsch zu U5) gibt das Modell nicht her (ein Lauf zählt nur Markierungen in seinem Zeitfenster); das
braucht eine Regel in `fm-domain` und ist ein eigener Punkt (**D1**).

## U: Oberfläche und Bedienung

- **U1 (ersetzt durch N1–N3)** Globales Menü statt Tab-Leiste (Telefon, Tablet). Die untere Tab-Leiste (Karte/Gebiete/Läufe/Team) fällt weg. Ein runder
  Menü-Knopf (Morph wie der Markierknopf in v5) öffnet ein Kachel-Raster: Gebiete, Läufe, Team, Zugänge, Einstellungen, Hilfe. Eine Kachel
  öffnet die Sicht als Vollbild-Seite. Desktop behält Rail und Liste.
- **U2 (ersetzt durch N4, N6)** Kartenknöpfe als eine Leiste direkt unter der Suche, ohne Lücke: Standort, Plus, Minus (auch auf dem Telefon), Norden, Alles
  zeigen. Der Live-Streifen (wer unterwegs ist) nimmt nur Platz, wenn ein Lauf läuft.
- **U3 Suchleiste bleibt im Markiermodus.** Markieren und Zeichnen zeigen dieselbe Oberfläche oben (Suche ein, Live-Streifen nach U2).
- **U4 (ersetzt durch N5)** Markiermodus als fester Knopf. Statt „Gebiet antippen → Hier verteilen“: ein immer sichtbarer Marker-Knopf. Er wählt das Gebiet der
  eigenen Gruppe; hat die Gruppe mehrere, eine kurze Auswahl. Vorher fragt er nach dem Lauf (U5).
- **U5 Lauf beim Markieren.** Markiert wird in einem Lauf: Marker-Knopf → „Neuer Lauf“ oder einer der letzten Läufe dieser Gruppe zum
  Weitermachen/Nachtragen. Der Beitrittslink eines Laufs ist ein Gruppenlink (mehrere Personen mit demselben Link).
- **U6 Gebiet zeichnen als Symbol-Knopf** (Stift, wie v5), ohne Text, mit sauberem Abstand.
- **U7 Gruppenwahl als Auswahlliste** (Dropdown mit Suche) statt einer Reihe farbiger Punkte; eigene Farbe wählbar (v5: „Eigene Farbe“).
- **U8 Abstände und Felder** in Blättern und Formularen (Lauf starten, Gebiet speichern) gleichmäßig; Eingabefelder nicht gequetscht.
- **U9 Meldungen (Snackbar) leiser.** Die weiße Meldung stört; nur Fehler und das, was man rückgängig machen kann, als Meldung; der Rest als
  kurze Blase an der Werkbank oder gar nicht.
- **U10 Lassostrich in der Akzentfarbe.**
- **U11 Listen mit Suche:** Zugänge, Personen, Gebiete, Läufe, Gruppen. Mit Hunderten Einträgen schnell findbar.
- **U12 Ein Eintrag öffnet seine Details**, nicht die Karte (Lauf antippen → Lauf-Seite mit Zahlen; Gebiet antippen → Gebiet-Seite). Auf
  der Karte zeigen ist ein Knopf darin.

## P: Aus v5 nach 8 (mindestens der Umfang von v5)

- **P1 Einstellungen wie v5:** Akzentfarbe (Grundfarbe, eigene Farbe), hell/dunkel/System, Bedienhand links/rechts, Bildschirm anlassen,
  Vibration, Ton, Straßenkarte darunter ein/aus, App-Version, Synchronisierung („Jetzt abgleichen“), Diagnose.
- **P2 Gruppen:** Übersicht, anlegen, umbenennen, Farbe (auch eigene), löschen, Gebiete zuweisen.
- **P3 Aktion:** umbenennen; neue Aktion anlegen (für Inhaber/Leitung, auch Plan 063 A1).
- **P4 Gebiete bearbeiten:** umbenennen, Gruppe ändern, Umriss/Eckpunkte bearbeiten, löschen (mit Bestätigung).
- **P5 Zugänge (Links):** anlegen mit Name und Rolle, Liste mit Suche, widerrufen, Eigenschaften ändern.
- **P6 Läufe:** Liste, Lauf-Seite (Gebiet, Personen, Häuser, Zeit, wer hat wie viel), bearbeiten (Personenzahl, wer darf beitreten),
  beenden, Beitrittslink teilen (Gruppenlink, ggf. Passwort, Laufzeit).
- **P7 Team & Aktivität:** wer hat wie viel, letzte Änderungen.
- **P8 Notizen und Sonder-Marker:** Notiz am Haus, als Aufgabe zum Abhaken, Filter; Sonder-Marker (Titel, Hinweis, Status).
- **P9 Abholen:** Sammelgebiet einrichten, Teilgebiete, übernehmen/freigeben, „Gebiet erledigt“.
- **P10 Werkbank-Optionen:** Pinselbreite (S/M/L), „Häuser an der Straße mitmarkieren“, „Nur Straßen mit Häusern“.
- **P11 Vorlagen** (Aktion als Vorlage speichern/laden) – niedrig.

Stand 2026-11-29 (Schritt 4, zum Testen):
- **Finger auf dem Telefon** (Meldung des Eigentümers: Lasso und Wischen gingen nicht): der Browser beendet den Zeiger eines Fingers nach
  der ersten Bewegung (`pointercancel`); die Werkzeuge folgen jetzt den Touch-Ereignissen selbst. Wie in v5: ein Finger, der 170 ms ruht
  (höchstens 6 px), gehört dem Werkzeug (ein Ring zeigt es, kurzes Vibrieren); einer, der sofort zieht, verschiebt die Karte; zwei Finger
  verschieben immer, ein zweiter Finger während des Zeichnens lässt den Strich los.
- **B4** Wischen ist ein breiter, durchscheinender Markerstrich in der Farbe des Status, auf einer eigenen Bildschirm-Ebene (wie v5);
  nach dem Loslassen bleibt er kurz und blendet aus.
- **Strecke wie v5** (Werkzeug „Strecke“, Taste S): Straßenstücke nacheinander antippen; die App zeigt den Weg dazwischen entlang der
  Straßen samt Häusern vorab an (kürzester Weg über das Straßennetz, Fußwege zählen 1,6-fach; aus der v5-Engine nach `fm-field` portiert).
  Über der Werkbank steht „N Häuser · X m“ bzw. „Endpunkt antippen“ oder „Nicht verbunden“; „Setzen“ setzt alles in einem Schritt (ein
  Rückgängig nimmt alles zurück), dasselbe Stück noch einmal nimmt es zurück, Escape verwirft. Häuser einzeln antippen geht auch. Mit
  Strecke gewinnt beim Tippen die Straße vor dem Haus daneben (v5: 14 px).
  Gefunden dabei: ein Gebiet behielt nur Straßenstücke, an denen Häuser stehen; Kreuzungen fehlten, jede Strecke um eine Ecke war „nicht
  verbunden“. Jetzt gehören auch Stücke dazu, deren Mitte im Gebiet liegt (`Field::within`).
- **P10** Werkbank-Optionen: beim Aufklappen der Werkzeuge erscheint darüber „Strich Fein/Mittel/Breit“ (26/44/72 px wie v5),
  „+ Häuser“ (eine Straße nimmt ihre Häuser mit, Standard an) und „Nur mit Häusern“ (Straßen ohne Häuser werden ausgelassen und nicht
  gezeichnet). Auf dem Gerät gespeichert. Tippen auf eine Straße markiert wie in v5 die ganze Straße zwischen zwei Kreuzungen (nicht nur
  ein 10-m-Stück); Wischen nimmt auch die Straßen unter dem Strich mit und zeigt, was es nimmt, schon während der Finger zieht.
  „Nur mit Häusern“ prüft nur Rust (`tools::streets`): das Probedorf hat keine Straße ohne Häuser.
- **P6/U12** Lauf-Seite: ein Lauf (Läufe-Liste, „Gerade unterwegs“, „Lauf ansehen“ im Gebiet) öffnet seine Seite statt der Karte:
  Gebiet, seit wann und wie lange, Häuser, gezählte Personen, gerade online, **wer wie viel** (aus den Markierungen des Gebiets im
  Zeitfenster des Laufs, die Seite lädt sie dafür), Personen zählen, „Wer darf mitmachen“, **Link teilen** (eine Einladung als Mitglied
  dieses Gebiets; Helfer arbeiten laut `fm-rights` nur beim Abholen), Lauf beenden mit Rückfrage, „Auf der Karte“, „Mitmachen“.
  Links tragen den Code hinter `#` (`…/#code=ABCDE-FGHJK`), damit er in keinem Server-Log landet; die Startseite füllt ihn ein und zeigt
  „Mit Einladung beitreten“ zuerst.
- **P5/U8 (Teil)** Einladen: Rollen als Liste mit dem, was sie dürfen, „Für“ nur dort, wo die Rolle passt, der neue Code groß mit
  „Link teilen“ und „Code kopieren“, darunter die offenen Einladungen mit Ort (Gebiete und Gruppen mit Namen), bis wann, teilen und
  zurückziehen. Name und Ändern: Schritt 8 (die frühere Angabe hier, dafür fehle eine Spalte, war falsch: `invites.label` gab es schon).

Stand 2026-11-29 (Schritt 5, zum Testen):
- **Diagnose wie v5 (P1, Wunsch des Eigentümers: „Diagnose für alles“)**: `fm-diag` ist die v5-Crate `flyermap-diag` (Ringpuffer,
  Zähler, Zeiten mit Median/95 %, Brotkrumen, Proben, Bericht, Schwärzen), als Ring-0-Crate übernommen wie in Plan 062 §6 vorgesehen.
  Die App meldet: Start, Abgleich (jede Anweisung des Geräts, Live-Verbindung auf/zu mit Code, Nachrichten und Größe, abgelehnte
  Änderungen mit Grund-Art), Speichern (IndexedDB-Zeiten, Fehler), Netz (jede Route als Vorlage ohne Ids: Anzahl, Status, Zeit, Größe;
  Fehlschläge), Straßen-Engine (Gebiet öffnen: Zeit, Stücke, Bytes, Häuser, Straßen; Stück ableiten: Zeit und Größen), Markieren (Zeit
  bis zur Farbe, Anzahl, Werkzeug, Rückgängig, Ablehnungen), Karte (Stil-Ladezeit, Fehler, Grafikverlust, Ebenen/Quellen/Kacheln,
  Bilder pro Sekunde und langsamstes Bild nur solange jemand hinsieht, lange Aufgaben), unbehandelte Fehler (Art und Ort, Text nur als
  bekannter technischer Anfang). Das Blatt „Diagnose“ (Einstellungen) zeigt zuerst Befunde in Worten, dann Engine, Sync, Netz, Karte,
  Markieren (mit den letzten Schritten), Log (Stufe, Bereich, Suche, aufklappbar, vorige Sitzung). „Bericht kopieren“/„Herunterladen“
  (JSON). Diagnose-Modus (`?diag=1` oder Schalter): ausführliches Log und eine Anzeige „60 fps · sync ✓ · 0✕ 0!“ auf der Karte.
  Geprüft: der Bericht enthält nach einem Fehler mit Name, Koordinaten und Adresse im Text nichts davon.
- **P1** Einstellungen: Akzentfarbe (sieben Farben und eine eigene; nur die Primärfarben folgen, die Status-Farben bleiben),
  Bildschirm anlassen beim Markieren (Wake Lock, nach dem Zurückkehren neu angefragt), Straßenkarte ein/aus (echte Aktion), „Jetzt
  abgleichen“ (echte Aktion), App- und Protokollversion. Ungeprüft im Browser: Straßenkarte aus (die Probe-Aktion hat keine Grundkarte,
  workerd lädt keine).

Stand 2026-11-30 (Schritt 6, zum Testen):
- **D1** Ein beendeter Lauf kann innerhalb eines Tages fortgesetzt werden (`Body::RunResume`, Regel in `fm-domain`: wer dort einen Lauf
  starten darf, solange dort keiner läuft); was seitdem markiert wurde, zählt mit (die Häuser werden aus dem Zeitfenster neu gezählt).
  „Fortsetzen“ auf der Lauf-Seite, „Weitermachen“ im Marker-Knopf. Gefunden dabei: wer die Lauf-Seite schloss, während „Lauf beenden“
  noch unterwegs war, sah den Lauf wieder als laufend (das Gerät gab das Blatt frei, das die Regel des Befehls liest). Ein Blatt bleibt
  jetzt gehalten, bis kein Befehl der Welt mehr unterwegs ist (`fm-client`, Test mit Gegenprobe).
- **P7** Team-Seite: je Person „heute N Häuser“ und wann zuletzt, darunter „Zuletzt“ (die letzten acht Änderungen); die Seite lädt dafür
  die Blätter aller lesbaren Gebiete, solange sie offen ist. Gezählt wird, was das Gerät hält; wer eine Markierung zuletzt setzte, dem
  zählt sie.
- **P8 (Teil)** Hinweise am Haus als Liste von Schaltern und eine Notiz; das Haus bekommt einen Ring auf der Karte. „Hinweise“ im Gebiet:
  alle Hinweise und Notizen als Liste (neueste zuerst, Filter nach Art, Tipp zeigt das Haus), „Nochmal“ ist eine Aufgabe zum Abhaken,
  eine Notiz zum ganzen Gebiet. Sonder-Marker: Schritt 7.
- **P9** Abholen: ein Sammelgebiet listet seine Teilgebiete (frei, bei dir, übernommen, wie weit) und bietet „Teilgebiet zeichnen“ (die
  Zeichnung wird ein Teil davon, ohne Wahl der Art); ein Helfer übernimmt einen Teil, setzt mit „Gebiet erledigt“ alle offenen Häuser in
  einem Schritt (ein Rückgängig nimmt es zurück) und gibt ihn zurück. Neue Person im Ausprobieren: „Helfer“.
  Ungeprüft: dass „Gebiet erledigt“ auf das Blatt wartet (im Bench-Flow ist es beim Tippen immer schon geladen).
- **B5** Die aufgeklappte Werkbank-Zeile lässt jedem Knopf 4 px Platz in ihrem Ausschnitt.
- **B12** Die Welle steht still, beginnt auf der Mittellinie und ihre Länge rastet auf halbe Wellen ein, beide Enden sitzen auf der Linie.
- **B6** hier nicht nachgestellt: das Auf- und Zuklappen bei 4-fach gedrosselter CPU misst im Median 16,7 ms und im 95. Perzentil 33 ms je
  Bild. Ein Versuch mit View Transitions blockierte Tipps auf die Karte und ist zurückgenommen. Offen, bis es auf dem Telefon des
  Eigentümers gemessen ist (Diagnose, Karte: Bilder pro Sekunde).

Stand 2026-11-30 (Schritt 7, zum Testen):
- **P8 Sonder-Marker** (wie v5: etwas abzuholen, mit Titel, Hinweis und Status Offen/Abgeholt/Nachfassen/Nicht da; zählt nie zum
  Fortschritt). In `fm-domain` trägt eine Notiz optional einen Pin (`Notiz.pin`: Titel, Status), ihr Text ist der Hinweis; gespeichert
  wie jede Notiz im Blatt des Gebiets (abwärtsverträglich: das Feld fehlt in alten Notizen). Regeln: nur an einem Haus oder Straßenstück
  (nicht am ganzen Gebiet), ein Titel ist nötig (bis 160 Zeichen), eine Notiz bleibt, was sie war (Sonder-Marker oder nicht), Löschen wie
  jede Notiz. Am Haus: Liste und „Sonder-Marker setzen“ (Fenster), ein Tipp öffnet sein Fenster mit dem Status als Liste und „Löschen“;
  auf der Karte ein Punkt in der Farbe des Status (v5-Farben), solange im Gebiet gearbeitet wird; in den Hinweisen des Gebiets eine
  eigene Art. Abweichung von v5: kein freier Punkt außerhalb der Gebiete und keine frei eingegebene Adresse; der Marker sitzt an einem
  Haus oder einer Straße eines Gebiets (in 7 gehören Notizen zum Blatt eines Gebiets), die Adresse ist die des Hauses.

Stand 2026-11-30 (Schritt 8, zum Testen):
- **P11 Vorlagen** (wie v5, gleiches Dateiformat `verteil-flyer-action-template` Version 1, eine Vorlage aus v5 lässt sich laden):
  Einstellungen → „Als Vorlage speichern“ lädt die Karte der Aktion als Datei herunter (Gruppen mit Farbe, Gebiete zum Verteilen mit
  Gruppe und Umriss; kein Fortschritt, keine Notizen, keine Personen; doppelte Namen bekommen eine Nummer). „Vorlage laden“ liest eine
  Datei (als fremde Eingabe geprüft: Größe, Anzahl, Namen, Farben, Koordinaten) und zeigt den Plan als Liste: neue Gruppen, neue
  Gebiete, neuer Umriss, unverändert, nicht in der Vorlage. „Übernehmen“ führt ihn Schritt für Schritt aus, jeder Schritt wird von den
  Regeln beurteilt; die Karten der neuen und geänderten Gebiete werden neu gemacht. Namen entscheiden, was dasselbe ist; nichts wird
  gelöscht oder in eine andere Gruppe verschoben; dieselbe Datei noch einmal plant nichts. Eine Farbe aus v5 wird die nächste der
  Palette. Sichtbar für wer die Aktion verwaltet (nach den Rechten des Geräts). Abweichungen von v5: keine Vorschau der Umrisse auf der
  Karte vor dem Übernehmen; Sammelgebiete (Abholen) gehören nicht zur Vorlage; „Nur mit Häusern“ ist in 8 eine Einstellung des Geräts und
  wird beim Laden nicht übernommen.
- Die Punkte der Sonder-Marker gehen nur noch an die Karte, wenn sie sich ändern (vorher bei jeder Markierung).
- **P5 (Rest)** Eine Einladung bekommt beim Anlegen einen Namen (für wen, wo sie hängt); in der Liste der offenen Einladungen steht er
  vorn, die Rolle in der zweiten Zeile. Ein Tipp öffnet „Einladung ändern“: Name, und „Gültig ab jetzt“ als Liste (wie bisher, 1 Tag,
  3 Tage, 1 Woche, 4 Wochen). Im Verzeichnis neu: `PATCH /v6/invites/:id` (`label`, `valid_hours`, `max_uses`; wer sie zurückziehen
  darf, darf sie ändern; nie weniger Nutzungen als schon gebraucht; eine zurückgezogene bleibt zurückgezogen; Audit „invite.change“).
  Die Zahl der Nutzungen kann das Verzeichnis ändern, die App bietet es noch nicht an.
- **Fenster über Blättern** standen im Blatt statt in der Mitte des Bildschirms (das Blatt bewegt sich mit `transform`, das macht es zum
  Bezugsrahmen für `position: fixed`) und ragten auf dem Desktop aus der 400 px breiten Seitenleiste (gefunden von design-check an den
  Einstellungen). Jedes Fenster (`Dialog`) wird jetzt über ein Portal direkt in die Seite gehängt; bench-flow prüft, dass es mittig steht.
- Messung „Tippen bis Farbe“ (measure, 4-fach gedrosselt, je ein Lauf): vor den Sonder-Markern Median 54 ms, mit ihnen 71 ms, mit dem
  Zwischenspeicher 57 ms. Einzelne Läufe streuen; die Richtung passt zur Ursache.

Stand 2026-11-30 (Schritt 9, zum Testen; Meldung des Eigentümers: „Straßen-Engine geht nicht, keine Straßen“, Version 18):
- **Ursache (aus seinem Diagnose-Bericht):** die App fragte für die Rohdaten genau einen Overpass-Server (`overpass-api.de`), bekam 502
  und gab sofort auf; das Gebiet blieb ohne Karte, gesagt wurde nichts Verständliches, und die Diagnose meldete „Alles unauffällig“.
  Kein Browser-Test ging den echten Weg (Overpass vom Gerät); die Probe-Aktion nimmt eine erfundene Quelle.
- **Wie v5:** fünf Server nacheinander (v5-Liste), weiter bei 429, 5xx, Zeitüberschreitung (45 s je Server) oder keiner Antwort; eine
  Antwort, die nur ein Teil ist (`remark` über Zeit/Speicher), gilt als Fehler; ein 4xx bricht ab. Die Meldung nennt, was jeder Server
  sagte („overpass-api.de 502 · lz4.overpass-api.de Zeitüberschreitung“). Anfrage als Formular (`application/x-www-form-urlencoded`) ohne
  Cookies.
- **Fortschritt wie v5, unter der Suchleiste:** je Gebiet eine Zeile mit Name, Schritt („Kartendaten laden · Teil 2 von 4 · Server“,
  „Straßen berechnen“, „Hochladen“, „Häuser zählen“) und Balken; schlägt es fehl, die Meldung, „Noch einmal“ und „Ausblenden“. Gebiete
  ohne Karte, die die Person machen darf, stehen dort als „Ohne Karte: …“ mit „Kartendaten laden“ (eines nach dem anderen).
- **Diagnose:** neue Befunde „Kartendatenquelle nicht erreichbar“ (Fehler, auch aus den Zählern älterer Versionen) und „Live-Verbindung
  ist N× abgerissen“ (ab 3).
- **Geprüft:** Unit-Tests (Quelle, Fortschritt, Befunde) mit 6 roten Gegenproben; App-Flow in workerd: ein Gebiet ohne Karte wird unter
  der Suchleiste genannt, „Kartendaten laden“, der erste Server antwortet 502, der zweite liefert, der Schritt ist sichtbar, danach hat
  das Gebiet Häuser. **Ungeprüft:** ob die anderen Overpass-Server Anfragen aus dem Browser zulassen (CORS); hier nicht erreichbar.
  Lässt einer sie nicht zu, gilt er als „keine Antwort“ und der nächste wird gefragt.
- **Genauere Logs (Meldung des Eigentümers: „Logs sehr grob“):** Seite im Hintergrund/sichtbar (mit Dauer), Netz weg/da, Netzart
  gewechselt, eingefroren/fortgesetzt; jeder Verbindungsversuch (Nummer, wie lange getrennt, Seite sichtbar, Netz da); beim Abbruch der
  Code, ob sauber, wie lange offen; ein Netzfehler mit seiner Art (abgebrochen, Zeitüberschreitung, kein Netz/CORS) statt eines
  geschwärzten Texts; jeder Schritt beim Kartenmachen mit Teil, Server und Dauer, am Ende Häuser und Gesamtzeit. Keine Namen, keine Orte.
- **Gefunden dabei (App-Flow, mit den neuen Logs):** der gespeicherte Postausgang behielt einen angenommenen Befehl (`settling`), bis
  zufällig die nächste Änderung kam; „Abmelden“ fragte dann nach einer Änderung, die längst beim Server war. Jetzt wird er neu
  geschrieben, sobald die gespeicherte Kopie der Aktion den Stand hat. Und ein Test wählte „ein zweites Haus“ aus dem, was der Desktop
  geladen hatte, nicht das Telefon; er nimmt jetzt eines, das beide haben.
- measure (4-fach gedrosselt, „neues Gebiet“, längste Blockade des Haupt-Threads, Grenze 150 ms): mit der Statuszeile auch im
  Ausprobieren 137/195/156 ms, ohne sie 115/95/135 ms. Im Ausprobieren entsteht die Karte lokal in etwa einer Sekunde; dort zeigt die
  Zeile keine Schritte mehr und „Ohne Karte“ wird nicht berechnet: 104/109/108 ms. Auf dem echten Weg (Overpass) bleibt der Fortschritt.
- **JS-Logik nach Rust (Wunsch des Eigentümers): folgt als eigener Schritt.** Geplant: `share.js`, `sound.js`, `wake.js`, `locate.js`,
  `store.js`, `diag.js`, `derive.js`, `passkey.js` nach Rust; doppelt ist heute der Code aus dem Link (JS-Muster statt
  `fm_protocol::normalize_code`). Bleiben: `map.js` (MapLibre), `web/derive-worker.js`, `web-sw/sw.js`.
- Zum zweiten Bericht (nach „Lauf beenden“): der Lauf war beendet (`laeufe_active` 0). Die Live-Verbindung riss 7× ab (1006) und war
  erst gut 6 Minuten später wieder offen; ob das an der App im Hintergrund lag oder ein Fehler ist, ist aus dem Bericht nicht zu sagen.

## S: Später, nicht in 8

- Standorte der anderen im Lauf (nur mit Zustimmung), Statistik mit Verlauf/Diagramm/Kilometern, Standort-Verlauf eines Laufs.

## Reihenfolge

Geändert am 2026-11-29 auf Wunsch des Eigentümers: das Bedienkonzept kommt vor den übrigen Fehlern. Erledigt vorher: B7, B10, U3, U6, B13
und (Zeichnen/Lasso) B1 zum Teil (Einrasten an Nachbargrenzen), B2 (Lasso als Linie), B3 (kreuzende Ecke wird nicht gesetzt).

1. Navigation N1–N7 und U9 (Stand 2026-11-29: gebaut; der Menüknopf von U1 war eine Zwischenstufe).
2. Fehler: B8, B9, B11; B1 vollständig (verbundenes Zeichnen mit `fm_area::connect`).
3. Ports: P1, P2, P3, P4, P5, P6, P10, dann P7, P8, P9, P11.
4. Polieren: B4, B5, B6, B11, B12, B13, U7, U8, U10, U12.

Jeder Schritt endet mit Prüfungen (AGENTS.md) und einem Deploy auf `flyer-map-7`, damit der Eigentümer testen kann; im Issue wird der Punkt
auf „zum Testen“ gesetzt, der Eigentümer hakt „abgenommen“ ab.
