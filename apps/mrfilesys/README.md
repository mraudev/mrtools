# mrfilesys

Dateien und Ordner durchsuchen und verwalten – ähnlich wie der Windows-Explorer.

## Funktionen

- **Tabs** in der Titelleiste: <kbd>Strg</kbd>+<kbd>T</kbd> neu, <kbd>Strg</kbd>+<kbd>W</kbd> schließen,
  Mittelklick auf einen Ordner öffnet ihn im Hintergrund-Tab. Offene Tabs werden beim nächsten Start wiederhergestellt
- **„mrfilesys hier öffnen“** im Kontextmenü des Explorers (in den Einstellungen einschalten; unter Windows 11 unter
  „Weitere Optionen anzeigen“) – läuft mrfilesys schon, öffnet sich der Ordner dort in einem neuen Tab
- **Seitenleiste** mit „Dieser PC“, eigenen **Favoriten**, Schnellzugriff (Desktop, Downloads, Dokumente, …)
  und Laufwerken mit Belegung; jeder Abschnitt lässt sich zuklappen
- **Suche über alle Laufwerke** (<kbd>Strg</kbd>+<kbd>Umschalt</kbd>+<kbd>F</kbd> oder der Globus neben dem Suchfeld):
  findet Dateien und Ordner nach Namensteilen sofort, auch mit `*.pdf` oder Pfadteilen wie `projekte\ bericht`.
  Dafür liest mrfilesys einmal alle Dateinamen der lokalen Laufwerke in einen eigenen Index ein (bei ~2,8 Mio.
  Einträgen ca. 6–15 s im Hintergrund, ca. 250 MB im Speicher). Solange die App läuft, hält sie ihn mit den
  Änderungsmeldungen von Windows laufend aktuell (neu, umbenannt, verschoben, gelöscht – ohne Adminrechte). Er wird
  alle 5 Minuten auf der Platte gespeichert und beim Start neu eingelesen, wenn er älter als 10 Minuten ist
  (was sich bei geschlossener App geändert hat, kennt er sonst nicht); per Knopf lässt er sich jederzeit neu einlesen
- **Favoriten** für Ordner und Dateien: per Kontextmenü oder durch Ziehen auf „Favoriten“ bzw. zwischen zwei
  Favoriten anheften (auch aus dem Explorer), per Ziehen umsortieren. Mitten auf einen Favoriten-Ordner gezogen
  wird wie gewohnt hineinverschoben bzw. -kopiert
- **Adressleiste** mit Breadcrumbs – Klick ins Feld (<kbd>Strg</kbd>+<kbd>L</kbd>) zum Eintippen eines Pfads,
  auch mit Umgebungsvariablen wie `%appdata%`, `%temp%` oder `%userprofile%\Desktop`
- **Liste** (sortierbar nach Name, Datum, Typ, Größe) oder **Kacheln**; auch sehr große Ordner bleiben flüssig.
  Weitere Spalten zuschaltbar (Knopf rechts im Spaltenkopf): Erstellt, Attribute, Abmessungen von Bildern und
  Videos, Länge von Videos und Musik (aus den Windows-Eigenschaften, nur für sichtbare Zeilen gelesen)
- **Zwei Bereiche nebeneinander** (<kbd>Strg</kbd>+<kbd>Umschalt</kbd>+<kbd>D</kbd> oder Knopf in der Befehlsleiste):
  Klick oder <kbd>Tab</kbd> wechselt den aktiven Bereich, <kbd>F6</kbd> kopiert die Auswahl in den anderen,
  <kbd>Umschalt</kbd>+<kbd>F6</kbd> verschiebt; Ziehen zwischen den Bereichen geht auch
- **Suche im aktuellen Ordner samt Unterordnern** (<kbd>Strg</kbd>+<kbd>F</kbd>) – sofort und aktuell aus dem
  Laufwerks-Index. Ordner außerhalb (USB, Netz) werden zur Suche eingelesen und beim Weitertippen wiederverwendet;
  bei jeder neuen Suche werden sie im Hintergrund neu eingelesen (<kbd>F5</kbd> ebenso). In den Treffern
  lässt sich mehrfach auswählen (Strg/Umschalt+Klick, <kbd>Strg</kbd>+<kbd>A</kbd>), kopieren, ausschneiden und löschen.
  **Filter** im Suchfeld, auch ohne Namen: `größe:>1GB`, `größe:1mb-10mb`, `geändert:heute` (gestern, woche, monat,
  jahr, `<2026-01-01`, `1.3.2026`), `typ:bild` (video, audio, dokument, archiv, code, ordner, datei, auch
  `typ:bild,video`) – mit Größenfilter stehen die größten, mit Datumsfilter die neuesten Treffer oben. Ein Klick auf
  die Spaltenköpfe sortiert die Treffer
- **Suche in Dateiinhalten** (Knopf neben dem Suchfeld): durchsucht die Dateien im aktuellen Ordner samt
  Unterordnern parallel nach einem Text (ohne Groß-/Kleinschreibung) und zeigt die Treffer schon während der Suche
  mit den Fundzeilen. Textdateien in UTF-8, UTF-16 oder Windows-1252; Binärdateien, `.git` und `node_modules`
  werden übersprungen. Ein Feld begrenzt auf Dateitypen (`*.ts, md`), per Haken wird auch der Text von PDF-,
  Word-, Excel-, PowerPoint- und OpenDocument-Dateien gelesen. Kein Index – immer aktuell
  (z. B. ~110.000 Dateien in 1,5 s, beim ersten Lesen von der Platte länger)
- Versteckte Dateien ein-/ausblenden (<kbd>Strg</kbd>+<kbd>H</kbd>)
- **Detailbereich** (<kbd>Alt</kbd>+<kbd>P</kbd>) mit Vorschau für Bilder, Videos, Audio, PDF, Text,
  Markdown (gerendert) und Quelltext (farbig hervorgehoben), Eigenschaften und Berechnung der Ordnergröße
- **Rückgängig** (<kbd>Strg</kbd>+<kbd>Z</kbd>) für Umbenennen, Verschieben, Kopieren, Anlegen und Papierkorb
  (holt die Elemente aus dem Papierkorb zurück) – bis zu 50 Schritte
- **Mehrere Dateien umbenennen** (<kbd>F2</kbd> mit mehreren ausgewählten): nach Muster mit Nummer und Datum
  (`Urlaub {n:3}`, `{datum} {name}`) oder Suchen & Ersetzen (auch mit regulären Ausdrücken), Groß-/Kleinschreibung
  ändern – mit Vorschau jedes neuen Namens; Namen dürfen dabei auch getauscht werden
- **ZIP-Archive** öffnen sich wie Ordner (nur lesen): Dateien darin öffnen, kopieren und anderswo einfügen oder auf
  einen Ordner in mrfilesys ziehen entpackt sie. Kontextmenü: „Entpacken“ und „Als ZIP packen“
- **Werkzeuge**: **Doppelte Dateien finden** (gleiche Größe, dann gleicher Inhalt; markieren und in den Papierkorb),
  **Ordner vergleichen** (fehlend, neuer, unterschiedlich – auch die Unterordner) und **angleichen** in eine oder
  beide Richtungen, wahlweise exakt spiegeln; Ersetztes landet im Papierkorb.
  **In mrdiskspace öffnen** zeigt, was im Ordner den Platz belegt (wenn mrdiskspace installiert ist)
- **Kontextmenü**: Öffnen, Öffnen mit …, Terminal hier öffnen, Im Explorer zeigen, Favoriten, Ausschneiden/Kopieren/
  Einfügen, Pfad kopieren, Umbenennen, Papierkorb, endgültig löschen, Eigenschaften
- **Eigenschaften** (<kbd>Alt</kbd>+<kbd>Enter</kbd>, auch für mehrere Elemente): Name, Ort, Öffnen mit, Größe und Größe auf
  dem Datenträger (Ordner werden im Hintergrund durchgezählt), Bildabmessungen, Ziel von Verknüpfungen, alle Zeiten,
  Attribute „Schreibgeschützt“ und „Versteckt“ zum Anhaken, **Prüfsummen** (SHA-256, SHA-1, MD5) mit Vergleich.
  Für Freigabe und Sicherheit öffnet ein Knopf die Windows-Eigenschaften
- **Neu**: Ordner und Textdokument, direkt im Umbenennen-Modus
- **Endgültig löschen** (<kbd>Umschalt</kbd>+<kbd>Entf</kbd>) ohne vorheriges Durchzählen und parallel – bei sehr vielen
  Dateien (z. B. `node_modules`) deutlich schneller als im Explorer. Fortschritt und Abbrechen in der Statusleiste;
  schreibgeschützte Dateien werden mitgelöscht, Verknüpfungen (Symlinks, Junctions) nur als Verweis entfernt
- **Schnelles Kopieren und Verschieben** (Einfügen, Drag & Drop): parallel statt Datei für Datei – bei vielen
  kleinen Dateien rund 20-mal schneller als im Explorer. Verschieben auf demselben Laufwerk ist ein Umbenennen,
  auf ein anderes Laufwerk wird kopiert und die Quelle nur gelöscht, wenn alles geklappt hat. Gibt es Namen im
  Ziel schon, wird einmal gefragt: Ersetzen (Ordner zusammenführen), Überspringen oder Beide behalten.
  Einfügen in denselben Ordner legt „x - Kopie“ an. Fortschritt mit „x von y Dateien“ und Abbrechen in der Statusleiste
- Papierkorb über Windows selbst (wiederherstellbar). Die **Zwischenablage ist mit dem Explorer geteilt**:
  in mrfilesys kopieren, im Explorer einfügen und umgekehrt
- **Drag & Drop** wie im Explorer: auf Ordner in der Liste, in der Seitenleiste oder in der Adressleiste ziehen –
  auf demselben Laufwerk wird verschoben, sonst kopiert (<kbd>Strg</kbd> kopiert, <kbd>Umschalt</kbd> verschiebt).
  Aus dem Fenster heraus in Explorer, Desktop oder andere Apps ziehen, und Dateien von dort hineinziehen
- Ordner werden beim Zurückkehren ins Fenster neu eingelesen
- **Echte Windows-Symbole** wie im Explorer (auch Programm-Icons, Verknüpfungen und Sonderordner)
- **Git-Status** (optional): In Git-Repositories zeigt ein Symbol an Dateien und Ordnern, ob sie geändert,
  vorgemerkt, nicht versioniert, im Konflikt oder ignoriert sind – Ordner mit dem wichtigsten Zustand ihres Inhalts.
  Wahlweise Häkchen für Unverändertes, eingefärbte Dateinamen wie in VS Code und Branch mit ↑/↓ in der Statusleiste.
  Nutzt das installierte Git (`git status`), aktualisiert beim Öffnen, mit <kbd>F5</kbd> und beim Zurückkehren ins Fenster
- **Einstellungen** (<kbd>Strg</kbd>+<kbd>,</kbd> oder Zahnrad): Ansicht und Git-Optionen
- Dunkles/helles Design
- **Automatische Updates**: Prüfung beim Start und alle 4 Stunden, stiller Download, danach „Neu starten“
  oder Installation beim Beenden

## Tastatur

| Taste                              | Aktion                               |
| ---------------------------------- | ------------------------------------ |
| ↑ ↓ ← → Pos1 Ende Bild↑ Bild↓      | Auswahl bewegen (mit Umschalt: erweitern) |
| Buchstaben                         | Zum Eintrag springen                 |
| Enter / Rücktaste                  | Öffnen / übergeordneter Ordner       |
| Alt+← / Alt+→ / Alt+↑, Maustasten 4/5 | Zurück / Vorwärts / Nach oben     |
| F2                                 | Umbenennen (mehrere: mit Vorschau)   |
| Strg+Z                             | Rückgängig                           |
| Strg+Umschalt+D, Tab, F6 / Umschalt+F6 | Zwei Bereiche, Bereich wechseln, in den anderen kopieren / verschieben |
| Entf / Umschalt+Entf               | Papierkorb / endgültig löschen       |
| Strg+C / Strg+X / Strg+V           | Kopieren / Ausschneiden / Einfügen   |
| Strg+Umschalt+C                    | Pfad kopieren                        |
| Strg+Umschalt+N                    | Neuer Ordner                         |
| Strg+T / Strg+W / Strg+Tab, Strg+1…9 | Neuer Tab / Tab schließen / Tab wechseln |
| Strg+A, Strg+Umschalt+T, Alt+Enter, F5 | Alles auswählen, Terminal, Eigenschaften, Aktualisieren |

## Technik

[Tauri 2](https://v2.tauri.app) (Rust, Windows-Shell-API über `windows-sys`) mit Vue 3, TypeScript,
Tailwind CSS 4 und reka-ui – Aufbau und Aussehen wie [mrstart](../mrstart). Die Vorschau lädt Dateien über
das Asset-Protokoll von Tauri.

Entwicklung, Tests und Release: siehe [README im Repository-Root](../../README.md)
(`npm run tauri dev -w apps/mrfilesys`).
