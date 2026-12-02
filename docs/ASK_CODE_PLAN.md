# ASK Code und Subagents: Vergleich und Plan

> Hinweis: Mods sind seit ENTSCHEIDE E121 entfernt. Wo dieser Plan Mods nennt, ist das Geschichte.

Stand: 30.11.2026, `main` bei 0.4.3-beta.5 (`5a4e49c`). Das ist die Vorlage zum Entscheiden: Erst nach dem OK wird gebaut. Gelesen habe ich AGENTS.md, README.md, ENTSCHEIDE (E19, E46, E47, E51, E55, E72, E73, E76, E77, E79, E90 bis E99) und den Code (`agent.rs`, `helpers.rs`, `approvals.rs`, `modes.rs`, `snapshot.rs`, `app.rs`, `chatModel.mjs`, `Composer.jsx`, `RightPanel.jsx`, `Knowledge.jsx`).

## Teil A: Vergleich mit Claude Code

Legende für die Spalte «Gehört in»: **beide** = ASK und ASK Code; **Code** = nur ASK Code; **ASK** = nur der normale Modus.

### Gibt es schon (nur bestätigt)

| Claude Code | In ASK | Wo im Code |
|---|---|---|
| Arbeitsschleife mit Werkzeugen | ja | `agent.rs` (`step`, `run_plain_tool`), `tools.rs` |
| TodoWrite | ja | `update_tasks`, Aufgabenliste über dem Eingabefeld |
| Plan mode | ja | Modus «Plan», `PLAN_ALLOWED`, `plan_vorlegen` (E52) |
| Permission modes | ja | Modi Auto, Nachfragen, Plan; Stufen `aus`, `heikel`, `alle` (`approvals.rs`); Prüfer im Modus «Auto» (`review.rs`) |
| Checkpoints, Rewind | ja | Sicherung pro Auftrag (`snapshot.rs`), Rückgängig, Wiederherstellen, pro Datei (E94), frühere Nachricht bearbeiten (E93) |
| /compact | ja | Zusammenfassen (`/zusammenfassen`, automatisch, E78) |
| Ziele | ja | `/goal` mit Prüfer (E91) |
| /loop | ja | `/loop` (E96) |
| /btw | ja | `/btw` (E86) |
| /review | ja | `/review` (E91) |
| Skills | ja | `skills.rs`, auch als Ordner (E97) |
| Plugins, Statusline, Output Styles | ja (als Mods) | `mods.rs` (E72) |
| CLAUDE.md | ja (für `.ask`) | `.ask/projekt.md` (`app.rs`, `NOTES`) |
| Eigene Anweisungen | ja | `instructions`, `.ask/anweisungen.md` (E97) |
| Hintergrund-Bash | ja | `run_command` liefert nach der Zeitgrenze eine id, `command_status`, `server_starten` (E48) |
| Steuern während der Arbeit | ja | `Agent::steer` (E93) |
| GitHub, PR | ja | GitHub-Bereich, `github_*` (E47) |
| Task-Tool, Subagents | teilweise | `hilfsagent` (E55): nur lesend. Fehlt: schreibende Subagents, eigene Typen, Ansicht |

### Der ganze Vergleich

| Funktion in Claude Code | in ASK? | wo im Code | was fehlt | gehört in |
|---|---|---|---|---|
| Subagents (Task-Tool) | teilweise | `helpers.rs` | Typ «umsetzen», Dateisperren, Bericht, Zusammenführen, Ansicht «Agents» | beide |
| Eigene Agent-Typen (`.claude/agents/*.md`) | nein | – | `.ask/agents/*.md` mit Frontmatter | beide |
| `/agents` (Typen ansehen und anlegen) | nein | – | Liste der Typen, Anlegen über Skill oder Dialog | Code |
| CLAUDE.md und AGENTS.md des Projekts lesen | nein | nur `.ask/projekt.md` | CLAUDE.md und AGENTS.md lesen, mit Grenze | Code |
| `/init` (CLAUDE.md erzeugen) | teilweise | Modell pflegt `.ask/projekt.md` selbst | Befehl `/init`, der das Projekt untersucht und Notizen schreibt | Code |
| `#` Merken | teilweise | Gedächtnis (`memorytools`) | Kurzbefehl `#` ins Projektgedächtnis | beide |
| Modi Default, acceptEdits, plan, bypass | teilweise | Auto, Nachfragen, Plan; Stufen in `approvals.rs` | «Änderungen erlauben» und «Alles erlauben» als eigene Wahl | Code |
| Regeln allow/deny pro Befehl (`settings.json`) | teilweise | «Immer in diesem Chat», Mod-Regeln (E72) | feste Regeln pro Projekt (`.ask/rechte.json`) | Code, später |
| Hooks | nein | – | `.ask/hooks.json` (Teil D) | Code |
| Eigene Slash-Befehle | ja | Skills als `/name` (E51, E70), Mod-Befehle | – (Teil D.1 bleibt klein, siehe unten) | beide |
| MCP-Server | teilweise | Werkzeuge aus ASK (E90), serverseitig | lokale MCP-Server (stdio) auf dem Laptop | Code, später |
| @Datei | ja | `Composer.jsx` (`mention`) | @Ordner, @Bild | beide |
| Bilder einfügen | ja | Anhänge, `view_file` | – | beide |
| WebSearch, WebFetch | ja | `web.rs` | – | beide |
| Esc unterbricht, Doppel-Esc Rewind | teilweise | Esc stoppt, Bearbeiten unter jeder Eingabe | Doppel-Esc als Kurzbefehl | beide |
| `/resume`, `--continue` | ja | Chatliste, Ctrl+K (E95) | – | beide |
| `/clear` | ja | `/neu` | – | beide |
| `/model`, Denkaufwand | ja | Modellwahl, Denkaufwand (E62) | – | beide |
| `/cost`, `/usage` | ja | Nutzung | – | beide |
| `/export` | nein | – | Chat als Markdown speichern | beide, später |
| `/permissions` | teilweise | Einstellungen | Übersicht der erlaubten Schritte im Chat | Code, später |
| Git: Diff, Commit, Branch, PR | teilweise | GitHub-REST ohne git (E47), Dateien pro Auftrag (E94) | Reiter «Änderungen» mit Diff aller Dateien und Zurücksetzen; Branch pro Sitzung | Code |
| Worktrees, parallele Sitzungen | teilweise | parallele Chats (E46) | getrennte Arbeitskopien pro Sitzung (bewusst nicht, E47: kein git) | – |
| Terminal-Ausgabe, Hintergrundprozesse | teilweise | `ServerBar` (`Servers.jsx`), `command_status` | Reiter «Terminal»: laufende und letzte Befehle mit Ausgabe. Eine interaktive Shell gibt es seit E39 nicht mehr | Code |
| Headless `claude -p`, GitHub Actions | nein | geplante Aufgaben (E96) | – (ausserhalb des Ziels) | – |
| IDE-Anbindung | nein | – | – (ausserhalb des Ziels) | – |
| Vim-Modus, Statuszeile | nein / Mods | – | per Mod möglich | – |
| `/add-dir` (mehrere Ordner) | nein | Ordnersperre auf ein Projekt | bewusst nicht (Sperre E13) | – |
| `/security-review` | teilweise | `/review [Fokus]` | Skill «sicherheit-pruefen» als Vorlage | Code, später |
| Output Style «Learning» | ja (anders) | Lernmodus (E91) | – | ASK |
| Sandbox | ja | Low Integrity, Ordnersperre, Job-Objekt | – | beide |

### Vorschläge aus Teil A (nur mit OK, D.3)

| Vorschlag | Aufwand |
|---|---|
| `/init`: Projekt untersuchen, `.ask/projekt.md` schreiben (oder CLAUDE.md, wenn es eine gibt) | klein (Skill + Befehl) |
| `#text` merkt sich etwas im Projektgedächtnis | klein |
| `/export` Chat als Markdown | klein |
| Feste Regeln pro Projekt (`.ask/rechte.json`: erlaubte Befehle, verbotene Pfade); Änderungen bestätigt Windows wie E72 | mittel |
| Doppel-Esc öffnet «Frühere Nachricht bearbeiten» | klein |
| `/agents`: Typen ansehen und mit ASK anlegen | klein, nach Teil C |
| Lokale MCP-Server (stdio) im Low-Integrity-Terminal | gross; Sicherheitsfragen wie E72 |

## Teil B: Modus ASK Code

### Umschalten

In der Kopfzeile, links neben den Tabs, steht ein Umschalter `ASK | ASK Code`. Gespeichert wird die Wahl in `prefs.fensterModus`. Die App hat heute ein Hauptfenster; kommen weitere Fenster dazu, gilt sie pro Fenster (Schlüssel = Fenster-Label). Beide Modi nutzen dieselbe Anmeldung, dasselbe Terminal pro Projekt, dieselben Werkzeuge und denselben Agenten. ASK Code ist **ein Profil**: Ansicht, Werkzeugauswahl und ein Zusatz im Systemprompt. Eine zweite Logik gibt es nicht.

Jeder Chat merkt sich den Modus, in dem er begonnen wurde (`chat.code: true`). Die Liste links zeigt in ASK Code nur Code-Sitzungen, in ASK alle anderen Chats. So wechselt man nicht aus Versehen mitten in einer Sitzung das Verhalten.

### Skizze

```
┌ [≡] ASK  ( ASK | ●ASK Code )   Tab: «Login-Seite»  +                       ─ □ × ┐
├──────────────┬──────────────────────────────────────────────┬────────────────────┤
│ PROJEKTE     │ › Bau mir eine Login-Seite mit Validierung    │ Dateien Änderungen │
│ ▾ webseite   │ ● Lesen(src/index.html)          84 Zeilen     │ Terminal GitHub    │
│   Login-Seite│ ● Teilaufgabe(Formular) …         arbeitet     │ ●Agents            │
│   Galerie    │ ● Bearbeiten(src/app.js)          +12 −3       │────────────────────│
│ ▾ api (GitHub│   ⎿ 12 +  function check(…)                    │ ☑ Formular  Agent 1│
│   KIYeager/x)│ ● Befehl(npm test)                 3 bestanden │ ◐ Styles    Agent 2│
│ + Projekt    │                                               │ ┌ Agent 1 ───────┐ │
│ + aus GitHub │ Fertig: Login-Seite mit …                      │ │ umsetzen · 0:42│ │
│              │                                               │ │ ● Bearbeiten(… │ │
│              ├───────────────────────────────────────────────┤ └────────────────┘ │
│              │ > Auftrag …   @ /                              │                    │
│              │ [Nachfragen ▾]  Kontext 34 %   Modell ▾   ⏎    │                    │
└──────────────┴──────────────────────────────────────────────┴────────────────────┘
```

- **Links:** Projekte (Ordner oder GitHub-Repository) mit ihren Code-Sitzungen. «aus GitHub» legt einen Ordner an, verbindet ihn mit dem Repository und holt den Stand (Schritte aus E47, ohne git).
- **Mitte:** der Chat im kompakten Stil:
  - Jeder Schritt ist eine Zeile `● Befehl(npm test)`, `● Bearbeiten(src/app.js)`, `● Lesen(…)`. Ein Klick klappt Ausgabe bzw. Diff auf.
  - Die Schritte werden nicht zu einer Karte zusammengefasst; die Antwort steht dazwischen wie in Claude Code.
  - Umgesetzt als eigene Darstellung von `buildTurns` (`variant="code"`); das Datenmodell bleibt gleich.
- **Rechts:**
  - Dateien: der bestehende Baum.
  - Änderungen: neu, siehe unten.
  - Terminal: laufende und letzte Befehle mit Ausgabe, plus die Server aus `ServerBar`. Keine interaktive Shell (seit E39 nicht vorhanden).
  - GitHub: der bestehende Reiter.
  - Agents: Teil C.
  - Vorschau und Docs gibt es nur im normalen ASK.
- **Reiter «Änderungen»:** alle Dateien, die sich seit Beginn der Sitzung geändert haben. Grundlage ist die Sicherung beim ersten Auftrag der Sitzung (`snapshot.rs`), mit Diff (`diff.rs`) und «Zurücksetzen» pro Datei (`Snapshots::restore_file`, wie E94). Läuft Mod-Code, bestätigt Windows (E72).
- **Unten:** das bestehende Eingabefeld. @ für Dateien und / für Befehle gibt es schon, ebenso die Anzeige des Kontexts (Ring). Neu ist nur die Modus-Wahl mit vier Stufen:

| Wahl in ASK Code | Modus | Stufe (`approvals.rs`) | Verhalten |
|---|---|---|---|
| Nachfragen | `nachfragen` | `alle` | fragt vor jedem Befehl und jeder Änderung |
| Änderungen erlauben | `nachfragen` | `heikel` + Dateien ohne Rückfrage | Dateien im Projekt ohne Rückfrage, Befehle nach den festen Regeln (Löschen, ausserhalb, unklar) |
| Planmodus | `plan` | – | nur lesen, `plan_vorlegen` |
| Alles erlauben | `auto` ohne Prüfer | `aus` | keine Rückfragen. Die Ordnersperre und das Low-Integrity-Terminal gelten weiter. Die Wahl ist rot markiert und gilt nur für die Sitzung |

«Änderungen erlauben» braucht eine kleine neue Unterstufe in `assess_risk`: `write_file`/`edit_file` im Projekt geben `None` zurück, Befehle verhalten sich wie bei `heikel`. Der normale Modus «Auto» mit Prüfer bleibt in ASK Code als fünfte Wahl erhalten: «Auto (ASK prüft)».

### Was in welchen Modus gehört

| Funktion | ASK | ASK Code |
|---|---|---|
| Docs, Bilder (Flux), Vorschau, Lernmodus, Abgabe-Check, Quellen, Interaktive Antworten | ja | nein (Werkzeuge nicht angeboten, Befehle ausgeblendet) |
| Subagents, Ansicht «Agents» | ja | ja |
| Reiter Änderungen, Terminal; kompakter Chat; vier Modi | nein | ja |
| CLAUDE.md und AGENTS.md lesen, Code-Systemprompt, Branch pro Sitzung, Hooks | nein | ja |
| Werkzeuge aus ASK (E90), Websuche, Skills, Mods, /goal, /loop, /btw, /review | ja | ja |

### Systemprompt-Teil `resources/anweisungen/code.md`

Ungefähr 1500 Zeichen, kommt nach dem bestehenden Systemprompt:

```
# ASK Code
Du arbeitest als Programmierhilfe in einem Projekt.
- Lies zuerst den Code, der betroffen ist (search_text, read_file), bevor du änderst. Rate keine Namen, Pfade oder APIs.
- Ändere klein und gezielt mit edit_file. write_file nur für neue Dateien oder wenn sich der grösste Teil ändert.
- Halte dich an den Stil des Projekts (Einrückung, Namen, vorhandene Bibliotheken). Keine neuen Abhängigkeiten ohne Grund.
- Prüfe nach Änderungen: Tests, Build oder Programm ausführen (run_command). Steht kein Test bereit, sag, wie du geprüft hast.
- Sag ehrlich, was nicht geht oder ungeprüft ist.
- Git: Arbeite auf dem Branch der Sitzung. Commit und PR nur, wenn die Person es will (github_push, github_pr), mit kurzer, klarer Beschreibung.
- Grosse Aufträge teilst du mit teilaufgabe auf (siehe dort), kleine erledigst du selbst.
```

Dazu kommen, wenn vorhanden, `CLAUDE.md` und `AGENTS.md` aus dem Projekt (jede höchstens 8000 Zeichen, zusammen höchstens 12000) als Abschnitt «Anweisungen im Projekt», zusätzlich zu `.ask/projekt.md`. Sie stehen nach den eigenen Anweisungen (E97). Im Prompt steht dazu, dass sie vom Projekt kommen und nie Sicherheitsregeln aufheben.

**Branch pro Sitzung:** Beim ersten Auftrag einer Sitzung in einem verbundenen Projekt fragt ASK einmal: «Eigenen Branch `ask/<titel>` anlegen?». Ja ruft `github_branch` mit «neu» auf, die bestehenden Regeln gelten (E47). Am Schluss schlägt ASK «Hochladen und PR» vor (`github_push`, `github_pr`, mit den Rückfragen wie heute).

## Teil C: Subagents

### Aufbau

**Entscheid nötig (1):** Du schreibst, ein Subagent sei «eine eigene Instanz der Arbeitsschleife in agent.rs». Ich schlage vor, stattdessen die **Schleife der Hilfsagenten** (`helpers.rs`) zu erweitern. Sie ist schon eine eigene Instanz mit eigenem Verlauf und läuft mit `/api/chat/completions`, `run_tool` und `tool_specs` gegen dasselbe Terminal. Sie kann Textmodus, Schrittlimit und Parallelität.

Warum nicht ein zweites `Agent`:
- Ein `Agent` ist an einen gespeicherten Chat gebunden (Datei, Titel, Ereignisse an die Ansicht, eigene Sicherung pro Auftrag, Gedächtnis, /loop).
- Ein Subagent darf das alles nicht haben. Sonst entstünden eigene Rückgängig-Punkte und Chat-Dateien, und es gäbe zwei Wege für Freigaben.

So wird die Hilfsagenten-Schleife zum Subagent:
- **Freigaben:** Jeder Werkzeugaufruf eines Subagents geht durch dieselbe Prüfung wie beim Haupt-Agenten (`Agent::approve`, als Callback hereingereicht). Damit gelten Modus, Stufe, Prüfer, «immer in diesem Chat» und Mod-Regeln genau gleich.
- **Dateien:** Schreiben geht über `run_tool` mit demselben `ToolCtx`, also mit Ordnersperre und Low-Integrity-Terminal. Dazu prüft die neue Sperre pro Pfad.
- **Rückgängig:** Die Sicherung macht der Haupt-Agent einmal zu Beginn des Auftrags. Alles, was Subagents darin schreiben, gehört zum selben Auftrag. Ein Rückgängig setzt damit alles zurück, ohne dass etwas Neues nötig wäre.
- **Stopp:** Das Signal des Auftrags ist der Elternteil aller Subagents (`child_token`).

### Neues Werkzeug `teilaufgabe`

`teilaufgabe` ersetzt `hilfsagent`. `hilfsagent` bleibt als Name für alte Chats und Modelle gültig und läuft dann als `typ: "erkunden"`.

```json
{
  "name": "teilaufgabe",
  "description": "Gibt einen Teil eines grossen Auftrags an einen Subagent. Lohnt sich nur bei mehreren unabhängigen Teilen, vielen Dateien oder viel Recherche; Kleines machst du selbst. Der Subagent sieht diesen Chat nicht: beschreibe Ziel, Vorgaben und Schnittstellen vollständig. typ «erkunden» liest nur; «umsetzen» darf genau die Dateien in «dateien» ändern. Mehrere Aufrufe im selben Schritt laufen gleichzeitig. Du bekommst einen Bericht zurück.",
  "parameters": {
    "titel": "kurz, für die Anzeige",
    "auftrag": "vollständiger Auftrag",
    "typ": "erkunden | umsetzen | <eigener Typ aus .ask/agents>",
    "dateien": ["Pfade oder Muster wie src/galerie/*, die der Subagent ändern darf (nur umsetzen)"],
    "korrektur_von": "optional: Titel einer früheren Teilaufgabe, die nachgebessert werden soll, mit Begründung im Auftrag"
  }
}
```

**Eigene Typen** liegen in `.ask/agents/<name>.md`:

```
---
name: tester
beschreibung: Schreibt und startet Tests für eine Funktion
werkzeuge: read_file, list_files, search_text, write_file, edit_file, run_command
anweisungen: kurz
---
Längere Anweisungen …
```

`werkzeuge` werden mit den erlaubten des Haupt-Agenten geschnitten. Ein Subagent darf nie mehr als der Haupt-Agent. Im Planmodus und im Lernmodus bleiben also nur lesende Werkzeuge.

**Nie für Subagents:**
- `teilaufgabe` und `hilfsagent` (keine Subagents im Subagent)
- `frage_stellen`, `plan_vorlegen`, `goal_done`
- GitHub-, Skill- und Mod-Werkzeuge
- `doc_*`, `bild_erstellen`

### Regeln

- **Gleichzeitig:** höchstens 3 pro Chat. Die Einstellung «Subagents gleichzeitig» erlaubt 1 bis 3, Standard 3.
- **Überlast:** Bei 429 oder 503 wartet der Subagent länger (2, 5, 10, 20 s) und arbeitet dann weiter. Gibt es zweimal hintereinander 429, sinkt die Zahl gleichzeitiger Subagents im laufenden Auftrag auf 1.
- **Schrittlimit:**
  - erkunden: 20 Schritte (wie heute)
  - umsetzen: 40 Schritte
  - Danach schreibt der Subagent ohne Werkzeuge den Bericht.
- **Sperre pro Pfad:** Die Muster in `dateien` gehören dem Subagent, bis er fertig ist.
  - Überschneiden sich zwei Teilaufgaben, startet die zweite erst nach der ersten und wartet sichtbar mit «wartet auf Formular».
  - Schreibt ein Subagent eine Datei ausserhalb seiner Liste, lehnt die App ab mit «nicht in deinen Dateien: … Nenne es im Bericht als offenen Punkt».
  - Der Haupt-Agent darf während der Teilaufgaben keine gesperrte Datei schreiben.
- **Befehle:** `run_command` der Subagents läuft nacheinander (ein Befehl pro Chat zur selben Zeit). Zwei gleichzeitige `npm install` im selben Ordner wären kaputt. Was ein Befehl an Dateien schreibt, sieht die Sperre nicht. Das steht im Prompt («Befehle nur für Tests und Builds, nicht zum Schreiben von Dateien»), und die Liste «Dateien» unter dem Auftrag (E94) zeigt es.
- **Rückfragen:** Freigaben eines Subagents erscheinen im Chat wie die des Haupt-Agenten, mit «Agent 2: Formular» davor. Fragen an die Person stellt nur der Haupt-Agent.
- **Wissen:** Der Subagent bekommt:
  - den Auftrag und den Typ
  - die Projektnotizen, im Code-Modus auch CLAUDE.md und AGENTS.md
  - seine Dateien
  - den Code-Teil des Systemprompts

  Den Chat bekommt er nicht.

### Bericht (fester Abschluss)

Der Subagent schliesst mit genau diesem Aufbau. Die App ergänzt fehlende Abschnitte mit «–» und hängt die tatsächlich geänderten Dateien aus der Sperre an. Das Modell kann sie also nicht vergessen.

```
## Gemacht
## Geänderte Dateien
## Geprüft
## Offen
## Probleme
```

### Zusammenführen

Die Berichte gehen als Ergebnis von `teilaufgabe` an den Haupt-Agenten. Sein Systemprompt bekommt einen kurzen Abschnitt:

> Nach Teilaufgaben: Prüfe, ob die Teile zusammenpassen (Schnittstellen, Namen, Imports, doppelte oder widersprüchliche Änderungen). Führe das Ganze aus oder teste es, wo möglich. Fehler behebst du selbst oder gibst die Teilaufgabe mit `korrektur_von` und Begründung zurück, höchstens zweimal pro Teilaufgabe. Erst dann meldest du fertig, als zusammenhängendes Ergebnis, nicht als Liste der Berichte.

Die App zählt die Korrekturen pro Titel. Bei einer dritten lehnt sie ab mit «Korrigiere selbst oder melde es». Sobald nach Teilaufgaben ein Schritt ohne `teilaufgabe` kommt, meldet sie die Phase «Zusammenführen». Im Ziel-Modus (/goal) prüft der Ziel-Prüfer (E91) wie bisher.

### Ereignisse an die Oberfläche

Alle Ereignisse tragen `chat` und `id` wie heute.

| Ereignis | Inhalt |
|---|---|
| `sub-start` | `{ sub, call, titel, typ, dateien, korrekturVon? }` |
| `sub-status` | `{ sub, status: wartet\|arbeitet\|prüft\|zurückgewiesen\|fertig\|fehler, wartetAuf? }` |
| `sub-step` | `{ sub, step: { name, label, detail, ok?, summary? } }` |
| `sub-end` | `{ sub, ok, bericht, dateien, schritte, ms, tokens }` |
| `phase` | `{ phase: aufteilen\|abarbeiten\|zusammenführen\|fertig }` |

Gespeichert wird alles in der `tool`-Nachricht von `teilaufgabe`: `sub: { id, titel, typ, status, schritte: [...], bericht, ms, tokens }`. So zeigt ein geladener Chat dasselbe wie live.

### Datenmodell in `chatModel.mjs`

- Ein Eintrag `k: 'tool'` mit `name: 'teilaufgabe'` bekommt `sub` (wie oben). `applyEvent` aktualisiert ihn bei `sub-*` über `sub` statt über die Werkzeug-id.
- Neue reine Funktion `agentsOf(model)` für die Ansicht «Agents». Sie liefert für den letzten Auftrag:
  - `{ phase, tasks: [{ text, done, sub }], agents: [{ id, titel, typ, status, current, schritte, ms, korrekturen }] }`
  - `tasks` kommt aus der letzten `update_tasks`-Liste. Die Zuordnung zum Subagent geht über den Titel (Teilaufgabe → Aufgabe mit gleichem oder enthaltenem Titel), sonst über die Reihenfolge.
- Tests in `tests/chatmodel.test.js`.

### Beispiel: «Bau mir eine Webseite mit Startseite, Kontaktformular und Galerie»

1. Der Haupt-Agent liest den Ordner (leer).
2. Er schreibt mit `update_tasks` fünf Aufgaben: Grundgerüst, Startseite, Kontaktformular, Galerie, Zusammenführen und prüfen.
3. Er schreibt selbst `index.html` mit Navigation sowie `styles/basis.css` und legt die Schnittstellen fest: CSS-Klassen und Dateinamen. Das ist klein, darum macht er es selbst.
4. Im selben Schritt ruft er drei Teilaufgaben auf, alle mit `typ: umsetzen`:
   - «Startseite» mit `dateien: [start.html, styles/start.css]`
   - «Kontaktformular» mit `dateien: [kontakt.html, scripts/kontakt.js, styles/kontakt.css]`
   - «Galerie» mit `dateien: [galerie.html, scripts/galerie.js, styles/galerie.css, bilder/*]`
5. Die drei laufen gleichzeitig. Rechts geht «Agents» auf. Jede Karte zeigt zum Beispiel «● Bearbeiten(galerie.html)», die Aufgabenliste setzt «Startseite» auf «arbeitet».
6. Die Galerie will `index.html` anpassen, um einen Link einzufügen. Das lehnt die Sperre ab, die Galerie nennt es im Bericht unter «Offen».
7. Die Berichte kommen zurück, die Phase wechselt zu «Zusammenführen». Der Haupt-Agent:
   - fügt den Galerie-Link selbst in `index.html` ein
   - prüft die Links aller Seiten (`search_text href=`)
   - findet, dass das Kontaktformular `scripts/form.js` lädt statt `scripts/kontakt.js`
8. Er gibt «Kontaktformular» mit `korrektur_von` zurück. Die Karte wird «zurückgewiesen» und läuft dann erneut.
9. Er startet den Server (`server_starten`) und prüft die Seiten (`browser`).
10. Die Schlussantwort beschreibt die Seite als Ganzes: was es gibt, wie sie geprüft wurde, was offen ist.

### Skizze der Ansicht «Agents»

```
Agents                               Phase: Zusammenführen
──────────────────────────────────────────────────────────
Aufgaben
 ☑ Grundgerüst                         Haupt-Agent
 ☑ Startseite                          Agent 1
 ◐ Kontaktformular  ↺ Korrektur 1      Agent 2
 ☑ Galerie                             Agent 3
 ☐ Zusammenführen und prüfen           Haupt-Agent
──────────────────────────────────────────────────────────
┌ Agent 2 · Kontaktformular ─────────── umsetzen ┐
│ ◐ arbeitet · 1:12 · 9 Schritte                 │
│ ● Bearbeiten(kontakt.html)   +2 −2             │
│ Dateien: kontakt.html, scripts/kontakt.js …    │
└────────────────────────────────────────────────┘
┌ Agent 1 · Startseite ─────────────────── fertig ┐
│ ✓ 0:58 · 7 Schritte · Bericht ▸                │
└────────────────────────────────────────────────┘
```

- Ein Klick auf eine Karte zeigt alle Schritte (wie Zeilen im Chat) und den Bericht.
- Der Reiter geht beim ersten `sub-start` von selbst auf, aber nur, wenn die Person nicht gerade in einem anderen Reiter arbeitet. Das gilt, wenn sie ihn in den letzten 10 Sekunden selbst geöffnet hat.
- Im Chat steht pro Subagent ein zugeklappter Block «● Teilaufgabe(Galerie) · fertig · 7 Schritte». Die Schlussantwort kommt vom Haupt-Agenten.

### Risiken

| Risiko | Gegenmittel |
|---|---|
| Kleine Modelle (Qwen3.8 Flash Next) teilen zu oft oder zu wenig auf | kurze, klare Regel im Prompt; Test im Textmodus mit dem Nachbau; die App lehnt `teilaufgabe` ab, wenn der Auftrag weniger als 60 Zeichen hat oder `dateien` bei «umsetzen» fehlt |
| Last auf den GPU-Servern (3 × parallel) | einstellbar 1 bis 3, Abbremsen bei 429, Hinweis in der Analyse für die ASK-Admins |
| Befehle schreiben an der Sperre vorbei | Befehle nacheinander, Prompt, Liste «Dateien» zeigt alles; ehrlich dokumentiert |
| Schnittstellen passen nicht (Namen, Imports) | Haupt-Agent legt sie vor dem Aufteilen fest (Prompt), Zusammenführen mit Test |
| Kontext des Haupt-Agenten läuft voll mit Berichten | Bericht höchstens 4000 Zeichen; Schritte nur in der Ansicht, nicht beim Modell |
| Freigaben von drei Agenten gleichzeitig | eine Rückfrage nach der anderen (Warteschlange), mit Name des Agenten |
| Textmodus: mehrere `<tool_call>` in einer Antwort | gibt es schon (Parser), Test mit drei Teilaufgaben im Textmodus |

## Teil D

1. **Skills als /-Befehl:** gibt es schon (E51, E70). Eigene und eingeschaltete mitgelieferte Skills stehen als `/name` in den Vorschlägen, und feste Befehle sind als Skill-Namen gesperrt (E97). Fehlt nur: Skills aus Katalogen, die als Ordner kommen, erscheinen erst nach «Neu laden». Kleiner Nachtrag (Liste nach Installieren neu laden), kein eigener PR.
2. **Hooks** in `.ask/hooks.json`:
   ```json
   { "vor": [{ "werkzeug": "write_file", "befehl": "npm run lint" }], "nach": [{ "werkzeug": "edit_file", "befehl": "npx prettier --write {pfad}" }], "ende": ["npm test"] }
   ```
   - Sie laufen als `run_command` im Terminal mit `assess_risk`.
   - Ein Hook mit Exitcode ≠ 0 vor einem Werkzeug stoppt das Werkzeug. Das Modell bekommt die Ausgabe.
   - Weil das Modell die Datei selbst schreiben könnte, gilt eine geänderte `hooks.json` erst, wenn die Person sie bestätigt. Gemerkt wird ein Fingerabdruck wie bei Mods. Läuft Mod-Code, bestätigt Windows (E72).
3. **Vorschläge mit Aufwand:** siehe Tabelle am Ende von Teil A. Nach Absprache weggelassen.

Umgesetzt in PR 4 (E103). Zu D.1 zeigte sich beim Nachprüfen: Die Liste der Skills lädt nach jeder Installation schon neu (`memory:changed`), ein Nachtrag war nicht nötig.

## Reihenfolge der PRs

| PR | Inhalt | Release |
|---|---|---|
| 1 | Subagents «erkunden» (`teilaufgabe`, `hilfsagent` als Alias), eigene Typen aus `.ask/agents`, Ereignisse, `agentsOf`, Ansicht «Agents», Attrappe mit vorgespieltem Auftrag, Klicktest, E100 | beta |
| 2 | «umsetzen»: Freigaben über den Haupt-Agenten, Sperre pro Pfad, Befehle nacheinander, Bericht, Korrekturen (höchstens 2), Phase «Zusammenführen», Stopp und Rückgängig; Rust-Tests; E2E mit `mock-ask.js`; E101 | beta |
| 3 | ASK Code: Umschalter, Code-Sitzungen links, kompakter Chat, Reiter Änderungen und Terminal, vier Modi, `code.md`, CLAUDE.md und AGENTS.md, Branch pro Sitzung, Hilfe und Skill `ask-hilfe`; E102 | beta |
| 4 | Teil D: Hooks mit Bestätigung, Nachtrag Skills; E103 | beta |

Vor jedem PR laufen `npm run lint`, `npm test`, `npm run test:rust` und `npm run test:ui`. README, Hilfe (`helpTopics.mjs`) und Skill `ask-hilfe` werden jeweils nachgeführt.

## Entscheide (30.11.2026)

1. Subagents erweitern die Hilfsagenten-Schleife (`helpers.rs`), kein zweites `Agent`.
2. Chats merken sich ihren Modus (`chat.code`). Die Liste links zeigt pro Modus nur dessen Chats.
3. Der Reiter «Terminal» zeigt Befehle und Server mit Ausgabe, ohne eigene Eingabe.
4. Modus-Wahl in ASK Code mit fünf Stufen: Nachfragen, Änderungen erlauben, Planmodus, Auto (ASK prüft), Alles erlauben.
5. Vorschläge aus Teil A (D.3): noch offen.
