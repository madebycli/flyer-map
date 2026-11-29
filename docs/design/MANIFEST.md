# Design-Manifest Flyer Map

Verbindlich für jede Oberfläche in `fm/crates/fm-app`. Gilt für Menschen und für jede KI, die hier arbeitet. Wer eine Oberfläche baut
oder ändert, liest dieses Dokument vorher, prüft danach jede Regel ab (Checkliste unten) und lässt `node scripts/fm-e2e/design-check.mjs`
laufen. Eine Abweichung braucht die ausdrückliche Zustimmung des Eigentümers; „sah so besser aus“ reicht nicht.

Herkunft: Rückmeldungen des Eigentümers vom 29.11.2026. Die Beispiele sind echte Fehler, die passiert sind.

## 1. Platz bestimmt das Layout, nicht der Zufall

1. **Nichts rutscht in eine zweite Reihe, weil der Platz nicht reicht.** Eine Reihe gleichartiger Elemente (Farbkreise, Orte im
   Startfeld, Reiter, Kennzahlen) wird so gebaut, dass sie immer in eine Reihe passt: feste Spaltenzahl, die Elemente werden kleiner
   oder größer (`grid-template-columns: repeat(n, 1fr)`), nicht umgebrochen. Passt sie auf 360 px nicht, ist es keine Reihe, sondern
   eine Liste oder ein waagerecht wischbarer Streifen, dessen Anschnitt zeigt, dass es weitergeht.
   Fehler, der passiert ist: sieben Farbkreise in der ersten Reihe, der Kreis „Eigene Farbe“ allein in der zweiten.
2. **Kein `flex-wrap` für Bedienelemente.** Umbruch ist nur für Fließtext erlaubt.
3. **Nichts läuft seitlich aus dem Bildschirm** (kein waagerechtes Scrollen der Seite, kein abgeschnittener Text ohne Auslassung).
4. Gebaut und geprüft wird zuerst für **360 px Breite**, dann 390, 820 (Tablet) und 1280 (Desktop), jeweils hell und dunkel.

## 2. Viele Einträge sind eine Liste

1. **Auswahl aus mehr als vier Dingen oder aus unterschiedlich langen Texten: eine Liste**, nie eine Wolke aus Chips. Jede Zeile
   ist volle Breite, gleich hoch, mit Symbol oder Avatar links, Titel, höchstens einer Unterzeile, Aktion rechts.
   Fehler, der passiert ist: „Gruppenleitung · Gruppe Nord“, „Mitglied · Gruppe Süd“ … als 14 Chips unterschiedlicher Breite.
2. **Keine Kreuzprodukte.** Was aus zwei Fragen besteht (Rolle und Gruppe), wird in zwei Schritten gefragt: erst die Rolle (Liste),
   dann der Ort (Liste oder Auswahl mit Suche). Nie alle Kombinationen untereinander.
3. **Ab acht Einträgen gibt es eine Suche** über der Liste.
4. **Viele Einträge rücken nicht ein.** Gruppiert wird mit einer Abschnittsüberschrift über den Zeilen, nicht durch Einrücken oder
   verschachtelte Karten. 20 Einträge sehen aus wie 2 Einträge, nur länger.
5. Chips nur für **höchstens vier kurze Filter** in einer Reihe (zum Beispiel Log-Stufe), alle gleich hoch.

## 3. Bestand auf der Seite, Neues im Fenster

1. Eine Seite zeigt, **was es gibt** (Personen, offene Einladungen, Gebiete, Läufe) als Liste.
2. **Etwas anlegen geschieht in einem eigenen Fenster** (Dialog, auf dem Telefon als Blatt von unten), geöffnet mit einem
   Plus-Knopf oben rechts in der Seite. Das Ergebnis (zum Beispiel der neue Code) erscheint in diesem Fenster, nicht als Karte unter
   einem Formular. Nach dem Schließen steht der neue Eintrag in der Liste.
   Fehler, der passiert ist: Formular „Jemanden einladen“ mitten auf der Seite, darunter der Code als lose Karte.
3. Keine eigenen Reiter für etwas, das zu einer Liste gehört: Einladungen gehören zu **Personen** (Plus-Knopf, offene Einladungen als
   Abschnitt der Liste), nicht in einen Reiter „Zugänge“.

## 4. Text: kurz, sachlich, kein KI-Ton

1. **Beschriftungen sind Wörter, keine Sätze**: „Einladen“, „Rolle“, „Gruppe“, „Gültig bis 6.12.“.
2. **Keine Erklärsätze unter Überschriften.** Was die Oberfläche selbst zeigt, wird nicht beschrieben. Erklärung nur, wo ein Fehler
   droht, als kurze Hilfszeile direkt am Feld oder als Bestätigungsfrage vor etwas, das sich nicht zurücknehmen lässt.
   Fehler, der passiert ist: „Wer den Code bekommt, tritt mit dieser Rolle bei. Ein Code gilt eine Woche.“
3. Keine Füllwörter, keine Begeisterung, keine Gedankenstriche, korrekte Umlaute, Du-Form.
4. Zahlen mit Einheit, deutsch formatiert („1,2 km“, „14:05“, „6.12.“).

## 5. Abstände und Lesbarkeit

1. **Raster 4 px.** Erlaubte Abstände: 4, 8, 12, 16, 24, 32. Seitenrand 16, zwischen Abschnitten 24, innerhalb eines Abschnitts 8 bis
   12, zwischen Überschrift und ihrem Inhalt 8 (die Überschrift gehört sichtbar zum Inhalt darunter, nicht zu dem darüber).
2. **Keine Karte in einer Karte.** Eine Fläche, ein Rand, ein Radius pro Ebene; Radien verschachtelter Flächen sind konzentrisch.
3. **Lesbarkeit auf dem Telefon:** Fließtext mindestens 14 px, Beschriftungen unter Symbolen mindestens 12 px, Titel einer Zeile 16 px;
   ein Listeneintrag hat eine Titelzeile und höchstens eine Unterzeile; Kontrast mindestens 4,5:1; **keine Festbreitenschrift für Bedientext** (nur für Codes).
4. **Tippziele: sichtbar mindestens 40 × 40 px, die Tippfläche 48 × 48 px** (die Fläche reicht über den sichtbaren Knopf hinaus).
5. Gleiches sieht gleich aus: gleiche Höhe, gleiche Radien, gleiche Abstände für gleiche Elemente auf allen Seiten. Bausteine aus
   `fm-app/src/ui/` benutzen, keine Einzelanfertigungen.

## 6. Bewegung

1. Animationen ja: sie zeigen, woher etwas kommt und wohin es geht (Knopf wird Karte, Leiste klappt auf).
2. Nur `transform` und `opacity`, 150 bis 300 ms, Federkurven aus den Tokens; `prefers-reduced-motion` schaltet sie ab.
3. Platz schaffen heißt **zurücktreten, nicht verschwinden**: beim Ziehen der Karte treten Knöpfe zurück und kommen wieder. Nichts,
   was man braucht, ist ohne sichtbaren Weg zurück weg.
4. Eine Animation blockiert nie eine Eingabe und hinterlässt keine Reste (keine Linie beim Zuklappen).

## 7. Karte und Werkzeuge

1. Im Arbeitsmodus gehört der Bildschirm der Karte (Plan 062 §7).
2. Die Kartenknöpfe: Näher, Weiter weg, Mein Standort, **Alle Gebiete zeigen**; der Kompass nur bei gedrehter Karte.
3. Status-Farben sind fest (Erledigt grün, Später gelb, Geht nicht rot, Offen grau) und folgen nicht der Akzentfarbe.

## 8. Prüfen (Pflicht vor jedem Push, der die Oberfläche ändert)

Automatisch: `node scripts/fm-e2e/design-check.mjs` (nach `scripts/fm-web-build.sh --release`). Er öffnet jede Seite und jedes Fenster
auf 360, 390 und 1280 px, hell und dunkel, und schlägt fehl bei:

- Elementen einer Reihe (`[data-row]`), die nicht auf einer Höhe stehen (Umbruch),
- `flex-wrap: wrap` an einem Behälter mit Knöpfen,
- waagerechtem Überlauf der Seite oder eines Blatts,
- Zeilen einer Liste mit unterschiedlicher Höhe (gleiche Art),
- Chip-Gruppen mit mehr als vier Chips,
- sichtbaren Tippzielen unter 40 px (bei Feldern zählt das ganze Feld), Text unter 12 px, Festbreitenschrift außerhalb von Codes,
- Sätzen unter Überschriften (Absatz mit Punkt direkt nach einer Überschrift in Seiten und Fenstern).

Von Hand, mit Bildschirmfotos auf 360 px (hell und dunkel), für jede geänderte Seite:

- [ ] Passt jede Reihe in eine Reihe? Ist etwas allein in eine zweite Reihe gerutscht?
- [ ] Sind Auswahlen mit mehr als vier Einträgen Listen? Gibt es ein Kreuzprodukt?
- [ ] Wird Neues in einem Fenster angelegt, mit Plus-Knopf auf der Seite?
- [ ] Steht irgendwo ein Erklärsatz, den man streichen kann? Streichen.
- [ ] Stimmen die Abstände (Raster 4, Abschnitte 24, Überschrift näher am eigenen Inhalt)?
- [ ] Sind alle Einträge einer Liste gleich hoch und gleich gebaut, auch bei 20 und mehr?
- [ ] Ist alles auf dem Telefon ohne Zoomen lesbar und mit dem Daumen treffbar?
- [ ] Gibt es für alles, was zurücktritt, einen sichtbaren Weg zurück?
