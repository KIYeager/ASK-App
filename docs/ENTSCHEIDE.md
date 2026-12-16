# Entscheide

Entscheide, die ohne Rückfrage getroffen wurden, mit Begründung. Neueste unten.

## E1 Build-Ordner ausserhalb von OneDrive

Das Repo liegt in OneDrive. `node_modules`, das gebaute Python und der Installer umfassen Zehntausende Dateien und mehrere hundert MB, die sonst auf SharePoint synchronisiert würden. Alles Gebaute liegt deshalb in einem lokalen Build-Ordner (`ASK_BUILD_DIR`, Standard `%LOCALAPPDATA%\ASK-Desktop-Build`): Python unter `python`, der Installer unter `dist`. `scripts/setup.ps1` installiert die npm-Pakete mit `npm ci` in `deps` und legt im Projekt nur eine Junction `node_modules` an. OneDrive folgt Junctions nicht.

Korrektur während der Arbeit: Zuerst lag die Junction im Projekt und `npm install` lief im Projektordner. npm hat die Junction dabei durch einen echten Ordner ersetzt, sodass rund 450 MB `node_modules` etwa anderthalb Stunden im OneDrive-Ordner lagen, bis es auffiel. Der Ordner ist entfernt; darum gilt jetzt: `npm install` nie direkt im Projektordner ausführen, sondern `scripts/setup.ps1`. Besser wäre es, das Repo ganz ausserhalb von OneDrive abzulegen (siehe README, offene Punkte).

## E2 Anweisungen über den Systemprompt von open-terminal

*Abgelöst durch E19: Die App schickt den Systemprompt selbst mit jeder Anfrage.*

Siehe MACHBARKEIT, Abschnitt 2. `/system` wirkt ab Open WebUI 0.8.11 und steht in der Systemnachricht; `AGENTS.md` wirkt für persönliche Terminals unter Windows erst ab 0.12.0. Die App schreibt deshalb keine `AGENTS.md` in den Arbeitsordner. Eine vorhandene `AGENTS.md` der Lernenden bleibt unangetastet und wirkt zusätzlich.

## E3 Skills als Kopie in `.ask/skills/`

Die Anleitungen werden beim Öffnen eines Ordners nach `<ordner>/.ask/skills/` kopiert (nur wenn sich die Version geändert hat). Das Modell findet sie so mit kurzen relativen Pfaden, und neuere ASK-Versionen sehen sie über `/skills` als echte Skills. `.ask/` ist ohnehin der Ordner der App (`tasks.json`).

## E4 Echter API-Key nur im Hauptprozess, Platzhalter in ASK

*Teilweise abgelöst durch E19: Der Key bleibt im Hauptprozess, in ASK steht gar nichts mehr.*

In den ASK-Einstellungen steht als Key nur `ask-desktop`. Der echte Key wird bei jedem Start neu erzeugt, über eine Pipe an das Startskript gegeben und von Electron in die Anfragen der ASK-Ansicht eingesetzt. Er liegt damit weder auf der Festplatte noch in ASK, in der Prozessliste oder in der Umgebung der Befehle. Ein Browser ausserhalb der App kennt den Key nicht und kommt nicht an das Terminal.

## E5 Fester Port pro Nutzer

«Freier Port» wird so umgesetzt: Beim ersten Start wählt die App zufällig einen freien Port zwischen 20000 und 39999 und merkt ihn sich. Ist er später belegt, nimmt sie einen neuen und aktualisiert die Verbindung in ASK. So bleibt die Verbindung in ASK meist unverändert, was vor allem beim manuellen Einrichten wichtig ist.

## E6 Low Integrity Level ist Pflicht

Kann der gewählte Ordner nicht mit Low gekennzeichnet werden (z. B. FAT-USB-Stick, fremder Besitzer), lehnt die App ihn ab, statt ohne Schreibschutz zu laufen. Für Lernende ist ein Ordner unter dem eigenen Benutzerprofil der Normalfall; dort klappt es.

## E7 Pipe-Runner statt ConPTY für Modellbefehle

Die ConPTY-Ausgabe enthält Steuersequenzen und hat im Test Ausgaben verschluckt. Für `POST /execute` nutzt die App den Pipe-Runner von open-terminal mit UTF-8. Das interaktive Terminal in ASK bleibt bei ConPTY, weil es dort um Bedienung durch Menschen geht.

## E8 Keine Umgehung fehlender ASK-Freigaben

*Gegenstandslos seit E19: Die App trägt nichts mehr in ASK ein. Siehe dort zur Absprache mit der ASK-Administration.*

Das Backend von Open WebUI würde `terminalServers` auch ohne Berechtigung speichern. Die App schreibt die Verbindung nur, wenn ASK die Berechtigung «Direkte Tool-Server» und «Direkte Integrationen» meldet (Admins haben immer Zugriff). Sonst erklärt sie, was fehlt.

## E9 Electron statt Tauri

Tauri nutzt unter Windows WebView2. Damit lassen sich Header von WebSocket-Verbindungen nicht verändern, Berechtigungsabfragen wie Local Network Access nicht pro Origin beantworten und mehrere Webansichten nur umständlich in einem Fenster anordnen. Electron bringt mit `session.webRequest`, `WebContentsView` und eigenen Berechtigungs-Handlern alles mit, was für die Key-Einsetzung und die Seitenleiste nötig ist, und liefert überall dieselbe Chromium-Version. Der Nachteil ist die Grösse (rund 100 MB mehr), was bei einer Schul-App vertretbar ist. Version: Electron 44.6.0 (stabil, zum Zeitpunkt der Wahl gut zwei Wochen alt).

## E10 Python aus dem offiziellen NuGet-Paket

Mitgeliefert wird Python 3.14.8 aus dem NuGet-Paket «python» der Python Software Foundation (SHA512 gegen den NuGet-Katalog geprüft). Gründe: normale Ordnerstruktur ohne `._pth`-Datei, darum findet `python skript.py` Module im selben Ordner wie gewohnt; pip ist dabei; die Programmdateien sind von der PSF signiert, was bei verwalteten Schulgeräten (Defender, AppLocker) eher durchgeht als unsignierte Builds. Verworfen: das «embeddable»-Paket (isolierter Suchpfad, Skriptordner fehlt in `sys.path`, kein pip), python-build-standalone (unsigniert), PyInstaller (liefert keinen Interpreter, mit dem das Modell eigene Skripte ausführen kann). 3.14 statt 3.15, weil 3.15 erst seit Oktober 2026 draussen ist und noch nicht alle Pakete fertige Wheels haben könnten.

## E11 pandas und matplotlib zusätzlich

Zusätzlich zu python-docx, openpyxl, python-pptx, pypdf und reportlab sind pandas und matplotlib dabei. Modelle greifen für CSV-Auswertungen fast immer zu pandas und für Diagramme zu matplotlib; fehlen sie, scheitert der erste Versuch. Entfernt werden dafür Testsuiten von pandas, numpy und matplotlib, die Typ-Stubs von jedi (Ursache des Pfadlängenproblems) und debugpy. Grösse des Python-Ordners: rund 290 MB.

## E12 Notebooks abgeschaltet

Die Notebook-Funktion von open-terminal öffnet Dateien direkt über `os.path.abspath` und umgeht damit die Ordnersperre. Sie ist für den Arbeitsablauf nicht nötig und bleibt aus (`OPEN_TERMINAL_ENABLE_NOTEBOOKS=false`).

## E13 Weitere Sperren: AppData und alle Cloud-Sync-Ordner

Neben den im Auftrag genannten Ordnern sind auch `AppData` (Einstellungen anderer Programme) und Netzwerkpfade gesperrt. OneDrive- und SharePoint-Ordner werden zusätzlich zu den Umgebungsvariablen und dem Namen über die Registry erkannt (`HKCU\Software\SyncEngines\Providers\OneDrive\*\MountPoint` und die `Tenants`-Einträge). So fallen auch synchronisierte SharePoint-Bibliotheken unter `%USERPROFILE%\<Organisation>` darunter, deren Pfad «OneDrive» nicht enthält. Gesperrt ist auch ein Ordner, der einen solchen Ordner enthält.

## E14 Schutz der Originale nur über die Anweisung

Die Low-Kennzeichnung vererbt sich auf bereits vorhandene Dateien im Arbeitsordner (getestet). Das Modell kann sie also ändern. Ein zusätzlicher Schutz einzelner Dateien wäre möglich, würde aber nur für Dateien gelten, die vor dem Öffnen im Ordner lagen, und wirkt dadurch unberechenbar. Darum gilt: Windows schützt alles ausserhalb des Ordners, innerhalb gilt die Anweisung «nicht überschreiben, nichts löschen ohne Nachfrage», und der Ersthinweis verlangt das Arbeiten mit Kopien.

## E15 Office-Umwandlung über die App

Word, Excel und PowerPoint lassen sich aus einem Low-Prozess nicht per COM steuern (getestet, ebenso startet Windows PowerShell 5.1 unter Low nicht). Damit das Modell Dokumente trotzdem «nach PDF wandeln und kontrollieren» kann, legt das Prüfskript einen Auftrag in `.ask/` ab; die App selbst (normale Stufe) wandelt die Datei mit dem installierten Office in PDF um. Sie akzeptiert nur `.docx`, `.xlsx` und `.pptx` aus dem Arbeitsordner, öffnet sie schreibgeschützt mit deaktivierten Makros und schreibt nur nach `.ask/pdf/`.

## E16 ASK erst laden, wenn das Terminal läuft

*Gegenstandslos seit E19: Die ASK-Seite dient nur noch der Anmeldung.*

Open WebUI holt Werkzeuge (`/openapi.json`) und Systemprompt (`/system`) eines persönlichen Terminals nur beim Laden der Seite. Lädt ASK schneller als das Terminal startet, fehlen dem Modell die Werkzeuge bis zum nächsten Neuladen. Die App lädt ASK deshalb erst, wenn das Terminal läuft (höchstens 20 s Wartezeit, bei einem Fehler sofort). Nach einem Ordnerwechsel lädt sie ASK neu, weil der Ordnerpfad im Systemprompt steht. Ein Neustart des Terminals im selben Ordner braucht kein Neuladen: Port und Platzhalter-Key bleiben gleich.

## E17 Installer pro Nutzer mit einem Klick

NSIS mit `oneClick`, `perMachine: false` und `allowElevation: false`: Installation nach `%LOCALAPPDATA%\Programs\ask-desktop` ohne Admin-Abfrage, Verknüpfungen in Startmenü und auf dem Desktop, Deinstallation über «Apps» in den Windows-Einstellungen. Einstellungen in `%APPDATA%\ASK` bleiben bei der Deinstallation erhalten. Mitgeliefert werden nur die Chromium-Sprachdateien Deutsch und Englisch.

## E18 Einzelne EXE mit Zwischenspeicher zusätzlich

Neben dem Installer baut `npm run dist:portable` eine einzelne `ASK-<Version>.exe`. Das Target `portable` von electron-builder wurde verworfen: Es entpackt bei jedem Start rund 650 MB in den Temp-Ordner, erst nach `7z-out`, dann als Kopie (Start im Test 124 s), und `useZip` scheitert an der festen 4-Minuten-Grenze für makensis. Stattdessen packt `scripts/build-portable.js` den Ordner `win-unpacked` mit einem eigenen Starter (`scripts/starter.nsi`, zlib, ohne Prüfsumme) und ruft makensis ohne Zeitgrenze auf. Der Starter entpackt beim ersten Start mit Startbild nach `%LOCALAPPDATA%\ASK-Desktop\app\<Version>-<Build>`, über einen Ordner `.neu`, der erst nach vollständigem Entpacken umbenannt wird. Spätere Starts rufen `ASK.exe` direkt auf. Ein Mutex verhindert, dass zwei Doppelklicke gleichzeitig entpacken. Die App löscht beim Start mit der Einzelinstanz-Sperre ältere Stände und `.neu`-Ordner, die älter als eine Stunde sind (`src/main/portable.js`, mit `original-fs`, weil das fs von Electron `app.asar` als Ordner behandelt).

## E19 Eigene Chat-Oberfläche statt eingebetteter ASK-Seite

Die App zeigt ASK nicht mehr als Webseite mit eingetragenem Terminal, sondern hat einen eigenen Chat im Stil eines Terminal-Agenten. Die ASK-Seite dient nur noch der Anmeldung (auch über das Microsoft-Konto); danach liest die App `localStorage.token` aus der Seite und schickt die Aufträge mit diesem Token an `/api/chat/completions` (gestreamt, mit `tools`). Die Werkzeuge (`run_command`, `command_status`, `read_file`, `write_file`, `edit_file`, `list_files`, `find_files`, `search_text`, `update_tasks`) führt der Hauptprozess über open-terminal aus, mit dem echten Key; Low Integrity, Ordnersperre und Job-Objekt bleiben wie bisher (E6, E13). Lange Befehle liefern ihre Ausgabe laufend, Stoppen beendet den Prozessbaum.

Gründe: eine Oberfläche, die man selbst gestalten kann; Werkzeugaufrufe sichtbar und verständlich; keine Abhängigkeit von den ASK-Freigaben «Direkte Integrationen» und «Direkte Tool-Server», vom Laden der Werkzeuge beim Seitenaufbau (E16) und von der Open-WebUI-Version (ab 0.8.11). Folgen: Chats liegen im Arbeitsordner (`.ask/chats`), nicht in ASK; Funktionen der ASK-Webseite wie Datei-Upload oder Wissensdatenbanken gibt es in der App nicht.

Weil ASK die Werkzeugliste nicht unbedingt an das Modell weitergibt, hat die App einen Textmodus: Lehnt ASK `tools` mit HTTP 400 ab oder schreibt das Modell `<tool_call>{…}</tool_call>` in den Text (Format von Qwen), beschreibt die App die Werkzeuge im Systemprompt, wertet die Aufrufe aus dem Text aus und schickt Ergebnisse als `<tool_response>`. Ältere Werkzeugergebnisse gehen gekürzt an das Modell, damit lange Aufträge in das Kontextfenster passen.

Offen: Die ASK-Administration sollte wissen, dass die App das Modell über die Schnittstelle anspricht und Befehle auf den Laptops ausführt. Das Recht dazu hat jedes Konto, das ASK im Browser benutzen kann; ob die Schule diese Nutzung will, ist eine Absprache, keine technische Sperre.

## E20 Office wandelt nur Kopien um

Rückmeldung aus einem echten Auftrag: Eine Datei in `ausgabe/` liess sich nach einer PDF-Prüfung nicht mehr überschreiben, und die Umwandlung brach mit `RPC_E_DISCONNECTED` ab. Office öffnete bisher das Original; hängt oder stürzt Office dabei ab, kann die Datei gesperrt bleiben. Die App kopiert die Datei deshalb vor jeder Umwandlung in den Temp-Ordner, entfernt aus der Kopie einen Verweis auf eine externe Word-Vorlage (`attachedTemplate`, sonst sucht Word sie im Netz oder schickt Anmeldedaten an einen fremden Rechner), aktualisiert Inhaltsverzeichnisse und versucht es bei einem Verbindungsabbruch einmal neu. Zusätzlich lehnt `run_command` Programme mit Fenster ab; das Modell hatte Word selbst gestartet. Andere Verweise nach aussen (verknüpfte Felder, externe Bilder) werden weiterhin abgelehnt.

## E21 Weniger Schritte, Ziel-Modus

Ein Modell, das «jede Datei prüfen und jeden Fehler beheben» soll, schreibt sich bei Simulationen eigene Prüf-, Diagnose- und Kalibrierskripte und braucht Dutzende Schritte. Der Systemprompt verlangt deshalb gezieltes Prüfen (Office mit `pruefen.py`, Python durch Ausführen, HTML/JavaScript prüft die Person im Browser) und Dateien in einem Zug. In der Anzeige klappt ein fertiger Auftrag seine Schritte zu einer Zeile zusammen. Statt einer festen Schrittgrenze gibt es einen Schleifenschutz.

`/goal` setzt ein Ziel, das im Chat gespeichert wird. Das Modell bekommt es im Systemprompt und ein Werkzeug `goal_done`; hört es auf, ohne `goal_done` aufzurufen, schickt die App eine Aufforderung weiterzuarbeiten, höchstens zweimal ohne Arbeitsschritt dazwischen. So endet ein Auftrag nicht mehr nach einer blossen Ankündigung, und ein Modell, das auf eine Antwort wartet, läuft nicht endlos weiter.

## E22 GitHub über die Schnittstelle, ohne Git

Ein Projekt soll sich auf GitHub ablegen lassen, damit man es in einer anderen Sitzung oder mit einem anderen Programm weiterbearbeiten kann. Git selbst ist auf den Schullaptops nicht sicher vorhanden und läuft unter Low Integrity nur eingeschränkt (Unix-Werkzeuge von Git for Windows starten nicht). Die App gleicht deshalb über die REST-Schnittstelle von GitHub ab (Git Data API: Blobs, Tree, Commit, Ref), im Hauptprozess, nicht im Terminal. Das Modell bekommt fünf Werkzeuge: `github_status`, `github_clone`, `github_pull`, `github_push`, `github_create`.

- **Token.** Ein persönliches Token (Recht «repo»), das die Person einmal mit `/github` einträgt. Es wird mit Windows-Verschlüsselung (Electron `safeStorage`, DPAPI) in den Einstellungen gespeichert und verlässt den Hauptprozess nie: weder das Modell noch das Terminal sehen es. Sonst könnte das Modell über Befehle mit dem Token auf alle Repositories der Person zugreifen.
- **Bestätigung.** Hochladen und Anlegen fragt die Person in einem Dialog mit Repository, Nachricht und Dateiliste. Beim Hochladen kann sie mit einem Häkchen die Rückfrage für dieses Repository abschalten (gespeichert in den Einstellungen, im `/github`-Dialog zurücksetzbar); ein Hochladen lässt sich auf GitHub über die Historie zurücknehmen. Anlegen fragt immer, weil dabei privat oder öffentlich entschieden wird. Neue Repositories sind privat, ausser das Modell verlangt ausdrücklich öffentlich; dann steht «ÖFFENTLICHES» im Dialog. Holen braucht keine Bestätigung, weil es nie lokale Änderungen überschreibt.
- **Abgleich.** `.ask/github.json` merkt sich Repository, Branch, letzten Commit und den Blob-SHA jeder Datei beim letzten Abgleich. Damit lässt sich für jede Datei sagen, ob sie hier, auf GitHub oder an beiden Orten geändert wurde. Beidseitig geänderte Dateien bleiben unangetastet und werden als Konflikt gemeldet; die Person entscheidet. Ist GitHub neuer als der letzte Abgleich, lehnt `github_push` ab, bis geholt wurde. Es gibt kein Zusammenführen innerhalb einer Datei.
- **Ausgeschlossen.** `.ask`, `.git`, `node_modules`, `__pycache__` und `.venv` werden nie hochgeladen. Dateien über 50 MB und Ordner mit mehr als 3000 Dateien lehnt die App ab.

Nicht gewählt (GitHub): ein mitgeliefertes Git (rund 50 MB mehr, Anmeldung über den Git Credential Manager mit Fenster, Token wäre im Terminal) und das Token als Umgebungsvariable im Terminal (das Modell könnte es auslesen).

## E23 Anhänge als Dateien, Bilder zusätzlich direkt

Eingefügte oder hineingezogene Dateien speichert die App unter `.ask/anhaenge/<Chat>/`, bevor sie die Nachricht schickt. So arbeitet das Modell mit denselben Werkzeugen wie bei jeder anderen Datei (lesen, in ein Dokument übernehmen). Zuerst lagen sie sichtbar in `eingang/`; bei jedem eingefügten Bildschirmfoto wäre dieser Ordner gewachsen, und ein Anhang ist Material für einen Auftrag, kein Ergebnis. Darum liegen sie jetzt versteckt, verschwinden mit dem Chat und nach 14 Tagen (wie die Hilfsskripte); was das Modell daraus macht, speichert es im Arbeitsordner. Die Nachricht an das Modell nennt die Pfade. Vorhandene Dateien werden nie überschrieben, ein gleicher Name bekommt « (2)».

Qwen3.8 Flash Next versteht Bilder, und die ASK-Webseite schickt sie mit. Die App schickt Bilder deshalb zusätzlich als `image_url` (data-URL) in der Nachricht, wie Open WebUI. Damit der Verlauf nicht mit jedem Schritt wächst, gehen nur die Bilder der letzten zwei Eingaben mit Bildern mit; ältere stehen nur noch als Pfad im Text. Bilder über 2048 Pixel werden für das Modell verkleinert, die gespeicherte Datei bleibt im Original. Gibt ASK beim Modell `capabilities.vision: false` an oder lehnt es eine Anfrage mit Bild ab, wiederholt die App sie ohne Bilder und schickt künftig nur Pfade.

Nicht gewählt: Dateien über die Datei-Schnittstelle von Open WebUI hochladen. Die Inhalte gingen dann zusätzlich in die Wissensverarbeitung von ASK, und das Modell könnte die Datei im Ordner nicht bearbeiten.

## E24 Direkt im Ordner arbeiten, mit Sicherung und «Rückgängig»

Bisher legte das Modell Ergebnisse in `ausgabe/` ab und überschrieb Dateien der Person nie; Änderungen an einem Dokument ergaben eine Kopie in `ausgabe/`. Das schützte Originale, passte aber schlecht zu Projekten (eine Website von GitHub, ein Programm), in denen Dateien an ihrem Platz geändert werden sollen. Claude Code arbeitet direkt im Ordner und verlässt sich auf Rückfragen, Git und Checkpoints. Die ASK-App fragt nicht vor jeder Änderung, und Lernende haben kein Git; ihre Checkpoints erfassten zudem nur Änderungen über die eigenen Werkzeuge, Word- und Excel-Dateien ändert das Modell aber über Python-Skripte.

Deshalb arbeitet das Modell jetzt direkt im Ordner (neue Dateien dort, wo sie hingehören; vorhandene Dateien unter demselben Namen ändern), und die App sichert vor jedem Auftrag den ganzen Ordner (`snapshot.js`):

- Jede Dateifassung liegt einmal in `.ask/sicherung/objekte/` (Name = SHA-1 des Inhalts), ein Stand ist eine Liste Pfad → Prüfsumme. Dateien mit gleicher Grösse und Änderungszeit wie im letzten Stand werden nicht neu gelesen; ein Auftrag kostet so Platz nur für die Dateien, die sich seither geändert haben.
- Nach dem Auftrag vergleicht die App den Ordner mit dem Stand davor und zeigt «Dateien: 1 geändert · 2 neu» mit «Rückgängig». Rückgängig setzt geänderte und gelöschte Dateien zurück und löscht neu angelegte, nach einer Rückfrage mit der Liste der Dateien. Vorher sichert die App den jetzigen Stand, damit nichts unwiderruflich verloren geht. Das Modell bekommt einen Hinweis im Verlauf.
- Den Knopf gibt es nur beim letzten Auftrag mit Änderungen, weil das Zurücksetzen eines älteren Auftrags auch alle späteren Änderungen zurücksetzen würde.
- Nicht gesichert: `.ask`, `.git`, `node_modules`, `__pycache__`, `.venv`, Office-Sperrdateien (`~$…`), Dateien über 100 MB und Dateien, die gerade exklusiv geöffnet sind (Hinweis im Chat). Ordner mit mehr als 5000 Dateien sichert die App nicht. Stände älter als 14 Tage und nicht mehr gebrauchte Fassungen werden beim Öffnen des Ordners gelöscht.

Dazu kommen Projektnotizen in `.ask/projekt.md` (wie `CLAUDE.md`): Die App hängt sie an den Systemprompt jedes Chats im Ordner (höchstens 6000 Zeichen), das Modell pflegt sie, die Person kann sie über das Ordner-Menü bearbeiten. So weiss ein neuer Chat, wie das Projekt aufgebaut ist, ohne alles neu zu lesen.

Nicht gewählt: Sicherung nur der Dateien, die `write_file` und `edit_file` ändern (erfasst keine Skripte), und eine Kopie des ganzen Ordners pro Auftrag (zu viel Platz).

## E25 Das Modell sieht, was es erstellt

`pruefen.py` prüft Office-Dateien über ihren Inhalt, nicht über ihr Aussehen, und HTML konnte das Modell gar nicht ausführen. Qwen3.8 Flash Next versteht Bilder; die App gibt ihm deshalb zwei Werkzeuge (`visual.js`), die im Hauptprozess laufen, nicht im Terminal:

- `view_file`: PNG und JPEG verkleinert die App mit `nativeImage`, GIF, WebP, BMP und SVG zeichnet sie in einem unsichtbaren Fenster. Word, Excel und PowerPoint wandelt sie mit Office in PDF um (dieselbe abgesicherte Umwandlung wie für `pruefen.py`, E20), PDF-Seiten zeichnet pdf.js (3.11.174, mitgeliefert in `src/vendor/pdfjs`, ohne eigenen Worker) 1240 Pixel breit. Höchstens 6 Seiten pro Aufruf.
- `browser_test`: eine HTML-Datei im Arbeitsordner in einem unsichtbaren Offscreen-Fenster mit 1280 × 800 Pixeln, Sandbox, eigener flüchtiger Sitzung, ohne Popups, Downloads, Berechtigungen und Navigation weg von der Datei; Laden höchstens 15 s. Klicks (CSS-Selektor oder Position), Tasten und Text gehen als echte Eingabeereignisse an die Seite. Zurück kommen Fehler und Warnungen der Konsole, Titel, sichtbarer Text und das Bildschirmfoto. Netzwerk bleibt erlaubt, damit Seiten mit Bibliotheken von einem CDN laufen; ins Netz kommt das Modell ohnehin über Python.

Werkzeugergebnisse dürfen bei `/api/chat/completions` nur Text sein. Die Bilder gehen deshalb nach den Werkzeugergebnissen als eigene Nachricht («[Ansicht] Bilder zu …», im Chat nicht als Eingabe angezeigt) an das Modell, nur aus den letzten zwei Ansichten, damit der Verlauf nicht mit jedem Schritt wächst. Lehnt ASK eine Anfrage mit Bild ab, gilt wie bei Anhängen (E23): künftig nur Text. Der Systemprompt verlangt, Aussehen einmal zu prüfen und höchstens einmal nachzuprüfen, damit das Modell nicht endlos Bilder anfordert.

Nicht gewählt: Bildschirmfotos mit einem mitgelieferten Browser wie Playwright (mehrere hundert MB) und das Ansehen über das Terminal (Low Integrity, kein Office, kein Fenster).

## E26 Websuche als Werkzeug, Aufgabenliste über der Eingabe, Browser live

**Websuche.** (Seit E113 steuert der Schalter «Web» den ganzen Internetzugang, nicht nur die Vorabsuche.) Der Schalter «Web» lässt ASK nur einmal vor der ersten Antwort suchen; während der Arbeit behalf sich das Modell mit curl auf DuckDuckGo und bekam rohes HTML (viele Tokens, Fehler beim Herauslesen, manchmal blockiert). Jetzt gibt es zwei Werkzeuge im Hauptprozess (`web.js`): `web_search` ruft die Websuche von ASK auf (`/api/v1/retrieval/process/web/search`, mit `query` und `queries` für ältere und neuere Open-WebUI-Versionen; ein 403 meldet nicht ab, sondern schaltet auf DuckDuckGo um), `web_fetch` holt eine Seite über das Netzwerk von Chromium (Proxy von Windows) und macht daraus Text (ohne Skripte, Navigation, Kopf und Fuss; Überschriften, Listen und Tabellen bleiben erkennbar), höchstens 3 MB, 12’000 Zeichen pro Aufruf. Gesperrt sind andere Protokolle als http(s) und Adressen im lokalen Netz und auf dem Rechner, auch nach einer Weiterleitung, damit das Modell nicht über die App an Geräte im Schulnetz oder an das Terminal kommt. Die Seiten, die das Modell gelesen hat, erscheinen als Quellen unter der Antwort.

**Aufgabenliste.** Claude Code zeigt die Aufgaben über dem Eingabefeld, unter der Statuszeile des laufenden Auftrags, und wiederholt sie nicht im Verlauf. Die App macht es ebenso: Die Liste stammt aus dem letzten `update_tasks` des Chats (nicht mehr aus der Datei `.ask/tasks.json`), ist während des Auftrags offen und danach eine Zeile; Ctrl+T klappt sie auf. Die Seitenleiste hat keinen Aufgabenbereich mehr.

**Browser live.** `browser_test` lief unsichtbar, die Person sah nur das Bildschirmfoto am Ende. Das Offscreen-Fenster liefert ohnehin laufend Bilder; die App schickt davon etwa 8 pro Sekunde (JPEG, 640 Pixel breit) mit Schritten und Konsolenmeldungen an die Seitenleiste. Gezeigt wird genau das Fenster, das das Modell bedient (1280 × 800), nicht eine verkleinerte Kopie mit anderem Layout. Eingreifen kann die Person dort nicht, damit sie dem Modell nicht dazwischenklickt.

## E27 Echter Browser-Bereich statt Live-Bildern

Die Live-Bilder aus dem unsichtbaren Fenster (E26) ruckelten (8 pro Sekunde) und waren in der grossen Ansicht unscharf, und eingreifen konnte man nicht. Claude zeigt im Browser-Fenster die echte Seite und schickt nur dem Modell Bildschirmfotos. Die App macht es jetzt ebenso: `browser_test` lädt die Seite in eine WebContentsView im App-Fenster (eigene flüchtige Sitzung `ask-browser`, keine Popups, Downloads und Berechtigungen, Navigation nur innerhalb der Datei) über dem Bereich `#browser-host` rechts. Das Modell steuert sie mit denselben Eingabeereignissen, das Bildschirmfoto kommt mit `capturePage` aus dieser Ansicht (höchstens 1600 Pixel breit). Die Person kann direkt klicken und tippen; Eingaben, die nicht kurz nach einer eigenen Eingabe der App kommen, zählt die App als Eingriff der Person und meldet sie dem Modell. Die Seite bleibt nach dem Test offen.

Folgen: Die Seite ist so gross wie der Bereich (halbes Fenster oder ganzes Fenster) statt fest 1280 × 800; das Modell bekommt die Grösse im Ergebnis. Während eines Dialogs oder des Denk-Reglers wird die Ansicht ausgeblendet, weil sie über der Oberfläche liegt. Ist das Fenster minimiert oder unsichtbar, rendert Windows die Seite nicht; dann testet die App wie bisher im unsichtbaren Fenster mit 1280 × 800 und zeigt Bilder davon im Bereich (12 pro Sekunde, 960 Pixel breit).

## E28 Frühere Chats nur mit Schalter

Ein neuer Chat wusste nichts von früheren Chats im selben Ordner. Ein Schalter «Chats» (Einstellung `chatMemory`, Standard aus) gibt dem Modell eine Liste der letzten 15 Chats des Ordners im Systemprompt und die Werkzeuge `chat_search` und `chat_read` (`history.js`). Gelesen wird der Verlauf als Text: Eingaben, Antworten und Werkzeugaufrufe als Kurzzeile, ohne Werkzeugausgaben, Bilder und automatische Nachrichten, damit er kurz bleibt. Standard aus, weil alte Chats Dinge enthalten können, die nicht in den neuen Auftrag gehören, und weil jede Liste den Systemprompt verlängert; ausgeschaltet fehlen auch die Werkzeuge. Nur der aktuelle Ordner: Chats anderer Projekte bleiben getrennt. Dauerhaftes Wissen über ein Projekt gehört weiterhin in die Projektnotizen (E24).

## E29 Der Browser wird ein allgemeiner Browser

`browser_test` öffnete nur lokale HTML-Dateien. Das Modell schrieb deshalb für eine Webseite eine Hilfsdatei mit Weiterleitung; die Sperre gegen Navigation blockierte sie, die Seite blieb schwarz, und die App meldete «keine Fehler». Danach hing der Aufruf 24 Minuten, weil das Warten auf die Seite kein Zeitlimit hatte und der Stopp den Browser nicht erreichte.

Das Werkzeug heisst jetzt `browser` und öffnet Webseiten und HTML-Dateien (`ziel`); ohne `ziel` arbeitet es auf der offenen Seite weiter, sonst liesse sich nichts über mehrere Schritte bedienen. Dazu kommen Klick nach sichtbarem Text, Eingabe in ein bestimmtes Feld, Scrollen, die Liste der Bedienelemente, ein Knopf «Browser» und eine Adressleiste. Jeder Zugriff auf die Seite hat ein Zeitlimit von 10 s, der ganze Aufruf von 2 Minuten, und der Stopp bricht ihn sofort ab. Leere Seiten werden gemeldet.

Navigation: Webseiten sind frei, Dateien nur im Arbeitsordner. Das Modell kann keine Adressen im lokalen Netz öffnen; landet es über einen Link oder eine Weiterleitung dort, bekommt es weder Text noch Bild. Die Person kann solche Adressen selbst öffnen.

Anmeldung: Die Sitzung liegt in `persist:ask-browser`, getrennt von ASK und Chrome, damit das Modell mit einer Anmeldung weiterarbeiten kann. Das Modell gibt keine Passwörter ein. Popups sind als kleine Fenster erlaubt, weil Anmeldungen über Microsoft und Google sie brauchen; neue Tabs öffnen in derselben Ansicht. Downloads und Berechtigungen (Kamera, Standort usw.) bleiben gesperrt, ausser Vollbild.

Risiko: Das Modell handelt auf Webseiten mit der Anmeldung der Person, und Text auf einer Seite kann versuchen, ihm Anweisungen zu geben (Prompt Injection). Dass es vor dem Abschicken nachfragt und solchen Text nicht befolgt, steht nur im Systemprompt; das ist keine technische Sperre. Darum der Hinweis, wichtige Konten dort nicht anzumelden, und der Knopf «Anmeldungen löschen».

## E30 Alten Terminal-Eintrag aus ASK entfernen

Versionen vor E19 schrieben eine Verbindung «ASK Desktop» mit dem Platzhalter-Key `ask-desktop` in die ASK-Einstellungen (`ui.terminalServers`). Den echten Key setzte nur das Fenster der App ein. Seit E19 entfernte niemand den Eintrag, und auf der ASK-Webseite meldete Open Terminal `Invalid API key`, sobald die App auf dem gemerkten Port lief.

Die App entfernt den Eintrag deshalb einmal pro Anmeldung. Das ist die einzige Stelle, an der sie noch in die ASK-Einstellungen schreibt, und sie gilt nur für Einträge mit diesem Namen, diesem Key und einer Adresse auf `127.0.0.1`. Die Terminals der Person bleiben unberührt; auch die, welche die alten Versionen deaktiviert haben, schaltet die App nicht wieder ein, weil sich nicht mehr erkennen lässt, welche das waren. Ein Fehler beim Aufräumen wird nicht gemeldet und meldet niemanden ab; der nächste Start versucht es wieder. Die Auswahl im normalen Browser (`localStorage.selectedTerminalId`) erreicht die App nicht.

## E31 Bilder mit Flux aus ASK

ASK hat neu das Server-Werkzeug «Flux Bild» (`flux_bild`, Funktion `bild_erstellen`): Bilder erstellen und bearbeiten mit Format, Qualität, Stil, Anzahl, Wikipedia-Referenzfotos und TF-Bern-Logo. Die App führt ihre Werkzeuge selbst aus (E19); ein Server-Werkzeug kann sie nicht aufrufen, nur ASK bitten, es zu verwenden (`tool_ids`). Server- und App-Werkzeuge in derselben Anfrage zu mischen ist heikel: ASK würde auch die Aufrufe der App-Werkzeuge selbst ausführen wollen. Darum bekommt das Modell der App ein eigenes Werkzeug `bild_erstellen` mit denselben Angaben (dazu `vorlage` und `datei`), und die App schickt dafür eine eigene, kurze Anfrage an ASK: dasselbe Modell, nur mit Flux, Systemprompt «rufe bild_erstellen mit genau diesen Argumenten auf». Zum Bearbeiten geht die Vorlage als Bild in der Nachricht mit.

Wie das Bild zurückkommt, liess sich beim Bau nicht prüfen; Flux lief nur im Beta-Arbeitsbereich, und dort gab es Probleme. Soweit von älteren Open-WebUI-Versionen bekannt (ASK läuft auf 0.13), führt Open WebUI Werkzeuge mit nativen Werkzeugaufrufen nur aus, wenn die Anfrage zu einem Chat gehört (Chat, Nachricht, Sitzung), und Werkzeuge melden Bilder meist als Ereignis «files», das ASK in die Nachricht im Chat schreibt. Die App macht es darum wie die Webseite: Sie legt einen vorübergehenden Chat «ASK Desktop: Bild» an, schickt die Anfrage mit `chat_id`, `id` und `session_id`, liest die Antwort aus dem Chat (bis ASK keine laufende Aufgabe mehr meldet oder der Text steht) und löscht den Chat danach. Kommt die Antwort doch gestreamt, wertet sie den Strom aus; lässt sich kein Chat anlegen, geht es ohne. Gesucht wird an allen üblichen Stellen: Dateien vom Typ Bild, Links auf `/api/v1/files/…` und `/cache/image/…`, eingebettete Bilder (`data:image/…`), auch in HTML-kodierten Werkzeugergebnissen; Bild-Links auf andere Server nur, wenn sonst nichts da ist, Wikipedia-Bilder (Referenzfotos) nie. Das Token geht nur an ASK, nie an andere Server.

Gespeichert wird im Arbeitsordner wie bei anderen Dateien (E24): neue Bilder unter `bilder/` mit einem Namen aus der Beschreibung, nie über ein bestehendes; ein bearbeitetes Bild ersetzt seine Vorlage, ausser sie ist ein Anhang unter `.ask` (dann nach `bilder/`) oder das Dateiformat ändert sich (dann daneben). Das Modell sieht das Ergebnis nicht von selbst, nur mit `view_file`; die Person sieht es gross im Chat. Angeboten wird `bild_erstellen` nur, wenn ASK das Werkzeug in der Liste `/api/v1/tools/` für das Konto führt (geprüft bei jeder Anmeldung). Ein Aufruf dauert höchstens 5 Minuten; Stopp hält auch die Aufgabe in ASK an.

Kommt kein Bild, sagt die App, was ASK geantwortet hat, und legt die ganze Antwort (eingebettete Bilder gekürzt) unter `.ask/arbeit/<Chat>/flux-….json` ab. Damit lässt sich der Weg anpassen, sobald Flux mit dem echten ASK läuft. Getestet ist der Ablauf mit einem Nachbau von ASK, der beide Wege spielt (Hintergrund mit Datei im Chat, gestreamter Link).

## E32 Tastaturfokus bleibt im Chat

Schreibt die Person im Chat, während das Modell im Browser-Bereich arbeitet, sprang die Eingabe in den Browser. Zuerst rief die App beim Bedienen `focus()` auf der Seite auf; das ist seit dem 30.10.2026 weg. Es reichte aber nicht: In Electron holen schon das Laden einer Seite und jeder Mausklick, den die App an die Seite schickt, den Tastaturfokus in den Bereich, wenn das App-Fenster im Vordergrund ist. Der Test lief bis dahin mit dem Fenster im Hintergrund und bemerkte es nicht.

Die App gibt den Fokus jetzt nach dem Laden, nach jedem Klick (nach 30 ms) und nach jeder Aktion an die Oberfläche zurück, sofern der Bereich ihn hat. Ausnahme: Die Person klickt während des Aufrufs selbst in den Browser; dann bleibt er dort. Ob der Bereich schon vor dem Aufruf den Fokus hatte, zählt nicht, denn auch Einblenden und frühere Aufrufe holen ihn dorthin, ohne dass die Person dort ist. Tasten (`sendInputEvent`) und Text (`insertText`) erreichen die Seite auch ohne Fokus, auch in ein zuvor angeklicktes Feld.

## E33 Was das Modell schreiben kann, ist für die App nicht vertrauenswürdig

Das Terminal läuft mit niedriger Integritätsstufe, die App selbst mit den normalen Rechten der Person. Alles, was die App aus dem Arbeitsordner liest und danach mit ihren Rechten ausführt, ist darum ein Weg aus dem Schutz hinaus, sobald das Modell (zum Beispiel nach einer manipulierten Webseite oder Datei) es darauf anlegt. Eine Durchsicht am 25.11.2026 fand drei solche Wege; alle sind geschlossen:

- **Rückgängig.** Die Liste der gesicherten Dateien lag in `.ask/sicherung`. Ein Eintrag wie `..\..\AppData\…\Startup\x.bat` liess die App beim Zurücksetzen ausserhalb des Ordners schreiben. Sicherung und GitHub-Verbindung liegen jetzt unter `%LOCALAPPDATA%\ASK-Desktop\projekte\<Kennung>` (nicht im Laufzeitordner des Terminals, der ebenfalls beschreibbar ist); vorhandene Daten aus `.ask` übernimmt die App einmal. Zusätzlich prüft sie jeden Stand beim Lesen: nur relative Pfade ohne `..`, Laufwerk oder Datenstrom, nur echte Prüfsummen, und kein Schreiben über eine Verknüpfung aus dem Ordner hinaus (`src/main/safe.js`).
- **Doppelklick.** «Öffnen» startete jede Datei im zugehörigen Programm, auch eine vom Modell angelegte `Bericht.bat`. Ohne Rückfrage öffnet die App jetzt nur noch Dokumente, Bilder, Medien und Text; bei allem anderen fragt sie nach.
- **Office-Umwandlung.** Die Prüfung auf externe Verweise suchte mit Mustern im XML und liess sich mit einfachen Anführungszeichen, einem Ziel auf `/hyperlink` oder klein geschriebenen Feldnamen umgehen; Word hätte dann Inhalte von fremden Rechnern geholt und dabei Anmeldedaten mitgeschickt. Die Datei wird jetzt in der App gelesen (`src/main/ooxml.js`): Verweise nach ihrem Typ, Felder nach dem ersten Wort der Anweisung, auch wenn Word sie auf mehrere Stücke verteilt, in allen Teilen des Dokuments. Was sich nicht lesen lässt, gilt als abgelehnt. Die alte Prüfung im PowerShell-Skript bleibt als zweite Stufe.

Dazu gehört der Abgleich mit GitHub: Repository und Branch aus der gespeicherten Verbindung gehen in Adressen der GitHub-API mit dem Token der Person und werden darum geprüft; Pfade aus einem Repository, die aus dem Ordner hinausführen, legt die App nicht an. `.gitignore` gilt beim Hochladen (was schon auf GitHub liegt, bleibt dabei, wie bei git), und eine Datei, die hier und auf GitHub verschieden geändert wurde, ersetzt das Hochladen nur nach einer eigenen Rückfrage.

Nicht geschlossen: Die Kennzeichnung «Low» bleibt an jedem Ordner, der einmal Arbeitsordner war (README, Bekannte Grenzen).

## E34 Enter während eines Auftrags reiht ein

*Geändert mit E93: Enter steuert jetzt, Alt+Enter reiht ein.*

Bisher stoppte Enter einen laufenden Auftrag; wer eine Folgefrage tippte und Enter drückte, brach die Arbeit ab und schickte nichts. Jetzt reiht Enter eine Nachricht ein, die nach dem Auftrag von selbst hinausgeht. Gestoppt wird nur mit Esc oder ■; dann, nach einem Fehler und beim Wechsel des Chats steht die wartende Nachricht wieder im Eingabefeld, damit nichts ungewollt abgeschickt wird.

Ordnerwechsel während eines Auftrags lehnt die App ab: Der laufende Auftrag schrieb seinen Chat sonst in den neuen Ordner. Mehrere Starts des Terminals kurz hintereinander laufen nacheinander, und nur der letzte startet wirklich; eine einzelne verpasste Probe gilt nicht mehr als Ausfall.

## E35 Langer Verlauf

Die App weiss nicht, wie gross das Kontextfenster des Modells in ASK ist. Sie schickt darum ältere Arbeitsschritte von Anfang an gekürzt mit (Ergebnisse und lange Argumente, etwa den Inhalt einer geschriebenen Datei; die Datei liegt ja im Ordner) und kürzt stärker, sobald ASK meldet, dass der Verlauf zu lang ist. Reicht auch das nicht, sagt sie, dass ein neuer Chat nötig ist. Der gespeicherte Chat bleibt immer vollständig. Eine Zusammenfassung des Verlaufs durch das Modell gibt es nicht.

## E36 Eingabe ändern, Chat-Menü, Kontextanzeige, Einstellungen, Tastatur

- **Eingabe ändern oder neu senden** gibt es nur für die letzte Eingabe. Sie nimmt die Eingabe und alles danach aus dem Chat und setzt den Ordner nach Rückfrage mit derselben Sicherung zurück wie «Rückgängig» (E24); lehnt die Person das Zurücksetzen ab, bleibt auch der Chat, wie er ist. So kann der Chat nie etwas anderes behaupten, als im Ordner liegt.
- **Chat-Menü**: Umbenennen und Anheften stehen in der Chat-Datei selbst (`title`, `pinned`), damit sie mit dem Ordner mitgehen. Die Suche im Inhalt läuft über alle Ordner der Liste, mit derselben Suche, die das Modell mit `chat_search` benutzt (E28).
- **Kontextanzeige**: Die Grösse des Kontextfensters kennt die App nur, wenn ASK sie zum Modell angibt oder sie einmal in einer Fehlermeldung genannt hat (dann merkt sich die App die Zahl pro Modell). Sonst zeigt sie nur die Tokenzahl, ohne Prozent.
- **Aufgabenliste**: Sie gehörte in der Oberfläche schon zum Chat (aus dessen Arbeitsschritten). Die Datei `.ask/tasks.json` für den ganzen Ordner las niemand mehr; das Werkzeug schreibt sie nicht mehr.
- **Tastatur**: Was sich anklicken lässt, ist mit Tab erreichbar; Dialoge halten den Fokus und geben ihn beim Schliessen zurück. Die gedämpfte Schrift ist heller (Kontrast etwa 4.7:1 statt 3:1).

## E37 Updates über ein öffentliches Release-Repository

Neue Versionen kamen bisher nur als Datei, die jemand auf dem eigenen Windows-Rechner bauen (`setup.ps1`, `npm run dist`) und verteilen musste. Neu baut der Workflow `.github/workflows/release.yml` bei jedem Tag `v<Version>` auf `windows-latest` und veröffentlicht in einem eigenen, öffentlichen Repository `KIYeager/ASK-Releases`; die App aktualisiert sich mit electron-updater.

Warum ein zweites Repository: ASK-App ist privat. electron-updater könnte private Releases nur mit einem Token in der App lesen, und ein Token in jeder Kopie der App wäre öffentlich. Im öffentlichen Repository liegen nur die fertigen Dateien. Gefunden wird die neueste Version über `github.com/<repo>/releases.atom` und `releases/latest`, nicht über die API von GitHub; die API erlaubt ohne Token nur 60 Anfragen pro Stunde und Adresse, und im Schulnetz teilen sich viele Laptops eine Adresse.

Die installierte App fragt vor dem Herunterladen und vor dem Neustart (Wunsch: die Lernenden entscheiden), nie während eines Auftrags. «Beim Beenden» installiert beim nächsten Schliessen. Vor dem Neustart beendet die App das Terminal, damit keine Python-Prozesse Dateien im Programmordner sperren. Die einzelne EXE (E18) prüft mit derselben Quelle, zeigt aber nur einen Link: Sie müsste ihren eigenen Starter ersetzen, und dafür gibt es in electron-updater nichts.

Beta: Tags wie `v0.3.0-beta.1` werden Vorabversionen. Der Schalter «Beta-Versionen erhalten» setzt `allowPrerelease`. Jedes Release hat nur `latest.yml`; electron-updater sucht bei einer Vorabversion zuerst `beta.yml` und nimmt dann `latest.yml` desselben Releases. Wer den Schalter wieder ausschaltet, behält die Beta, bis eine grössere normale Version kommt (kein Zurückstufen).

Die Angabe des Repositorys steht einmal in `resources/app-config.json` (`updates`); electron-builder schreibt daraus `app-update.yml` in die installierte App, die einzelne EXE setzt sie zur Laufzeit. electron-builder lädt selbst nichts hoch (`--publish never`), das macht `gh release create` im Workflow mit dem Secret `RELEASES_TOKEN` (Fine-grained Token nur für ASK-Releases). Installer und EXE bleiben unsigniert; electron-updater prüft die Signatur nur, wenn `publisherName` gesetzt ist, und die Prüfsumme aus `latest.yml` (SHA-512) schützt vor beschädigten Downloads, nicht vor einem fremden Release im Repository.

**Nachtrag (E130):** Die App sucht nicht mehr selbst nach Updates; neue Versionen kommen über das Unternehmensportal. ASK-Releases bleibt, bis alle Laptops die Version aus dem Unternehmensportal haben.

## E38 Neue Version beim Merge, Beta oder Vollversion per Label

Eine neue Version soll ohne eigenen Befehl entstehen, und bei jeder soll man bewusst wählen, ob sie Beta oder für alle ist. Darum hat jeder PR nach `main` genau eines der Labels `beta`, `release` oder `kein-release`; die Prüfung «Release-Art gewählt» (`release-label.yml`) ist rot, bis eines gesetzt ist, und zeigt die Version, die beim Merge entsteht. Ein Label statt eines Ankreuzfelds, weil es sich zuverlässig auslesen lässt und auch nach dem Merge am PR sichtbar bleibt; `kein-release`, damit Doku- und Test-PRs nicht jedes Mal eine Version an alle schicken.

Beim Merge setzt der Job «version» in `release.yml` die nächste Version (`scripts/release.js --auto`), macht Commit und Tag auf `main` (`git push --atomic`, mit dem `GITHUB_TOKEN`) und ruft danach im selben Lauf den Bau auf. Im selben Lauf, weil ein Tag, den der `GITHUB_TOKEN` setzt, keine weiteren Workflows auslöst. Merges kurz nacheinander warten aufeinander (`concurrency`), damit jede Version auf dem Commit der vorherigen aufbaut.

Nummern: Eine Beta zählt auf die nächste Vollversion hin (0.2.0 → 0.2.1-beta.1 → 0.2.1-beta.2 → mit `release` 0.2.1). Eine eigene Nummer steht als Zeile `Version: 0.3.0` im PR-Text, damit man dafür nicht pro Version ein Label anlegen muss. Den Text für den Update-Dialog nimmt die App aus dem Tag: PR-Titel oder die Zeile `Release-Text:`. `npm run release` von Hand bleibt für Arbeit direkt auf `main`.

Voraussetzung: Workflows dürfen auf `main` schreiben (Einstellung «Read and write permissions», bei geschütztem `main` eine Ausnahme für GitHub Actions).

Dabei behoben: v0.2.0 scheiterte beim Veröffentlichen mit `no matches found for '-'` von `gh release create`. Die Argumente gingen als `@flags` an gh, und `$flags` war nach `if` nur ein Text statt einer Liste. Vermutlich hat PowerShell den Text beim Splatting nicht als Argument übergeben; nachgestellt ist das nicht. Jetzt bekommt gh eine ausdrückliche Liste `[string[]]`, und der Workflow schreibt den Aufruf ins Log.

**Nachtrag (E130):** Der Schalter «Beta-Versionen erhalten» ist weg, ebenso die Labels `beta`, `release`, `kein-release` mit den Workflows «Release» und «Release-Art». Die Version setzt `npm run neue-version`.

## E39 Python als ein Archiv, einmal entpackt

Das erste echte Update (0.2.1 auf 0.2.2) dauerte über 3 Minuten, ohne dass man etwas sah: Der Installer lief still, entfernte zuerst die alte Version und schrieb dann alles neu. Wer in dieser Zeit auf die Verknüpfung klickte, bekam «geändert oder verschoben», und Windows bot an, sie zu löschen. Der Installer legt bei Updates und bei einer Installation über eine bestehende keine fehlende Verknüpfung neu an; sie blieb weg.

Von den 11'990 Dateien des Installers gehörten 11'951 zum mitgelieferten Python, der Rest von ASK sind 39 Dateien. Jede einzelne Datei kostet beim Löschen und Schreiben Zeit, dazu prüft der Virenscanner jede. Darum liegt Python jetzt als ein Archiv in der App (`resources\python-pack\python.zip`, gepackt von `scripts/pack-python.js` mit `tar.exe`), und die App entpackt es vor dem ersten Terminal-Start nach `%LOCALAPPDATA%\ASK-Desktop\python\<id>` (`src/main/python.js`): mit `tar.exe` von Windows (bsdtar, ab Windows 10 1803 vorhanden), zuerst nach `<id>.neu`, erst danach umbenannt, mit Fortschritt in der Statuszeile. Die `id` hängt nur von `build-python.ps1` und `requirements.txt` ab; ändert sich Python nicht, entpackt ein Update nichts. Ältere Fassungen räumt die App weg, die Deinstallation (nicht ein Update) entfernt den Ordner (`scripts/installer.nsh`).

Damit die vorkompilierten `.pyc` nach dem Entpacken gültig bleiben, entstehen sie mit `--invalidation-mode unchecked-hash`: Python vergleicht sie nicht mit den Zeitstempeln der Quellen (ein ZIP speichert diese nicht immer sekundengenau), und ohne Schreibrecht (Low Integrity) würde sonst jeder Import neu übersetzen.

Sicherheit: Der Starter des Terminals läuft mit normalen Rechten aus diesem Ordner. Er liegt neben `laufzeit`, nicht darin, und bekommt keine Low-Kennzeichnung; Prozesse mit niedriger Integritätsstufe können ihn lesen, aber nicht ändern (wie den Stand der einzelnen EXE unter `ASK-Desktop\app`, E18).

Weiter: Beim Neustart für ein Update läuft der Installer nicht mehr still, sondern zeigt sein Fortschrittsfenster und startet ASK danach (`quitAndInstall(false, true)`); der Dialog sagt vorher, dass ASK sich schliesst und von selbst wiederkommt. Fehlt die Verknüpfung im Startmenü, legt die installierte App sie beim Start mit `shell.writeShortcutLink` wieder an.

Der Wechsel selbst ist noch einmal langsam: Das Update auf die erste Version mit Archiv entfernt die alten 12'000 Dateien, und der erste Start entpackt Python. Ab dann schreibt ein Update rund 40 Dateien.

## E40 Ein Klick, dann Balken und Countdown

Beim Test von 0.2.3-beta.2 war nach «Jetzt aktualisieren» nicht zu sehen, dass etwas geschieht: Den Download (rund 210 MB) zeigte nur ein kleiner Eintrag unten in der Statuszeile, der bei schmalem Fenster abgeschnitten wird, und erst nach dem Download kam die zweite Frage «Jetzt neu starten?». Wer nicht so lange wartet, schliesst ASK oder klickt woanders.

Jetzt gibt es nur noch die eine Frage vor dem Download. Danach zeigt ein Balken oben in der App den Download in Prozent (dazu die Taskleiste), mit dem Hinweis, dass man weiterarbeiten kann. Ist das Update geladen, zählt der Balken 10 Sekunden herunter und startet dann neu (Installer mit Fortschrittsfenster, E39); «Jetzt neu starten» und «Später» stehen im Balken. «Später» installiert beim Schliessen von ASK und startet nicht mehr von selbst. Startet während des Countdowns ein Auftrag, hält die App an und zählt nach dem Auftrag neu. Ein Neustart mitten in einem Auftrag ist damit weiter ausgeschlossen, und es braucht keinen zweiten Dialog.

Dass beim Test nach «Jetzt neu starten» kein Fortschrittsfenster kam, lag an der installierten 0.2.2: Das Update führt immer die alte Version aus, und die installierte noch still. Das Fenster von E39 zeigt erst ein Update aus 0.2.3-beta.2 heraus.

**Nachtrag (E130):** Balken, Countdown und Update-Dialog sind mit dem Updater entfernt.

## E41 Rückfrage vor heiklen Schritten

Bisher stand nur im Systemprompt, dass das Modell vor dem Löschen fragen soll. Jetzt prüft die App jeden Werkzeugaufruf, bevor sie ihn ausführt (`src/main/approvals.js`). Als heikel gelten Befehle, die löschen (`del`, `erase`, `rd`, `rmdir`, `rm`, `Remove-Item`, `format`, in Einzeilern `os.remove`, `shutil.rmtree`, `.unlink()` usw.), Befehle mit Pfaden ausserhalb des Ordners (Laufwerk, `..\`, UNC, `%USERPROFILE%` und ähnliche) und `write_file` auf eine vorhandene Datei, die das Modell nicht im selben Auftrag selbst geschrieben hat. Die Arbeitsschleife hält an, die Oberfläche zeigt die Rückfrage im Chat (nicht als Fenster, damit die Person sieht, worum es geht), die Antwort kommt über `chat:approve` zurück. «Immer in diesem Chat» gilt für diese Art Schritt bis zum nächsten Chat. Abgelehnt bekommt das Modell als Ergebnis, dass die Person den Schritt abgelehnt hat. Stoppen gilt als Nein.

Stufen in den Einstellungen: «Nie», «Heikle Schritte» (Standard) und «Immer» (zusätzlich vor jedem Befehl und jeder Änderung an vorhandenen Dateien). Bewusst nicht erkannt wird, was ein Skript intern tut: Ein `python aufraeumen.py`, das Dateien löscht, läuft ohne Rückfrage. Das liesse sich nur mit einer Sperre im Terminal lösen; die Sicherung mit «Rückgängig» (E24) deckt den Fall ab.

## E42 Neue Oberfläche mit React und Vite, Hülle bleibt Electron

Die Oberfläche war eine einzelne `app.js` mit 1’664 Zeilen, die das DOM von Hand baute. Sie ist jetzt mit React gebaut (Vite, Ausgabe nach `src/renderer/dist`, nur das kommt in die App). Der Chat ist ein reines Datenmodell (`src/renderer/src/lib/chatModel.mjs`): gespeicherte Chats und Live-Ereignisse ergeben dieselben Einträge, gruppiert in Aufträge; das Modell hat eigene Tests. Text wird während des Streamens alle 80 ms gesammelt angewendet. Die Schnittstelle zum Hauptprozess (`window.ask`, `src/preload/shell.js`) ist gleich geblieben und nur erweitert. Was parallel in der alten Oberfläche dazukam (E34 Warteschlange, E36 Bearbeiten, Chat-Menü, Kontext und Einstellungen, E40 Update-Balken), ist übernommen. Für die Entwicklung im Browser gibt es eine Attrappe mit Beispieldaten.

Gestaltung nach Variante E aus dem Redesign: freundlicher Chat mit Sprechblasen und einklappbarer Karte für die Arbeitsschritte, rechts ein Arbeitsbereich mit Dateien, Vorschau und Browser, Akzent TF Blau, Hell und Dunkel. Modell, Denkaufwand und Websuche stehen im Eingabefeld. Zusatzinfos (Kopieren, Token-Zeile, Gedanken) erscheinen erst beim Darüberfahren bzw. mit Ctrl+O, damit der Chat ruhig bleibt.

Geprüft wurde auch ein Wechsel zu Tauri 2, Electrobun oder Wails. Dagegen sprach: Der Hauptprozess (rund 5’100 Zeilen Node.js) müsste in Rust oder Go neu geschrieben werden (bei Electrobun mindestens alle Electron-Schnittstellen ersetzt), mehrere Webansichten in einem Fenster brauchen bei Tauri auch in 2.11 das Feature `unstable`, und Bildschirmfotos und Fernsteuerung des Browser-Bereichs gingen nur über eigene WebView2-Anbindungen. Der Platzgewinn (rund 85 MB) ist klein neben den 290 MB Python. Siehe auch E9.

## E43 Projekte

Die linke Leiste gruppierte Chats nach den zuletzt verwendeten Ordnern (höchstens 8). Jetzt gibt es Projekte: Ein Projekt ist genau ein Arbeitsordner mit Namen und Farbe, gespeichert in den Einstellungen (`projects`). Ein neues Projekt bekommt einen Ordner `ASK-Projekte\<Name>` (Zeichen, die Windows nicht erlaubt, werden ersetzt; Gerätenamen wie `CON` bekommen einen Zusatz). Ein vorhandener Ordner wird beim Öffnen zum Projekt. Aus der Liste entfernen löscht nichts. Bestehende Einstellungen werden beim ersten Start übernommen (jeder Ordner aus `recent` wird ein Projekt). Chats zwischen Projekten verschieben geht bewusst nicht: Anhänge, Skripte und Sicherung eines Chats liegen im Ordner des Projekts.

## E44 Das Modell kann fragen

Fehlte dem Modell eine Angabe, schrieb es eine Frage als Antwort und der Auftrag war zu Ende; im Ziel-Modus stiess die App es dann wieder an. Jetzt hat es das Werkzeug `frage_stellen` (Frage, 2 bis 6 Antworten zum Anklicken, optional mehrere wählbar), wie AskUserQuestion in Claude Code. Die Arbeitsschleife wartet auf die Antwort, die als Werkzeugergebnis zurückgeht; der Auftrag läuft danach weiter, ohne neue Eingabe und ohne neue Sicherung. Im Chat steht die Frage als Karte, beantwortet wandert sie in die Arbeitsschritte. Eine Eingabe im normalen Eingabefeld gilt als Antwort. Der Systemprompt sagt, wann fragen (wirklich fehlende Angaben, Konflikte, gesperrte Dateien) und wann nicht (was sich mit den Werkzeugen selbst herausfinden lässt). In automatischen Tests beantwortet die App Fragen mit der ersten Antwort und erlaubt Rückfragen.

## E45 Weitere Korrekturen aus einer zweiten Durchsicht

Eine zweite Durchsicht des Hauptprozesses fand vieles, das E33 und E34 schon behoben hatten (Ordnerwechsel während eines Auftrags, Stopp beim Start eines Befehls, gleichzeitige Terminal-Starts, verpasste Proben, atomares Speichern, 403, Pfade von GitHub, Doppelklick auf Programme). Dazu kamen: «Rückgängig» ging nach einem Auftrag mit über 5000 Dateien nicht mehr (Vergleichen und Zurücksetzen haben jetzt keine Obergrenze, nur das Sichern) und lief nicht gegen einen gleichzeitig gestarteten Auftrag gesperrt. Neue Chats setzen den Textmodus und «keine Bilder» zurück, ebenso ein Modellwechsel. `localhost.` mit Punkt am Ende galt nicht als lokale Adresse, und bei Flux-Bildern wurde das Ziel einer Weiterleitung nicht geprüft. Eine hier gelöschte Datei, die auf GitHub unverändert ist, kommt beim Holen nicht zurück. Angehängte Dateien mit Gerätenamen wie `nul.txt` bekommen einen anderen Namen. Die Vorschau liest von grossen Textdateien nur den Anfang. `$` in Ordnernamen verfälschte den Systemprompt. Tests: `tests/haertung.test.js`, `tests/rueckfrage.test.js`.

## E46 Parallele Chats, auch über Projekte

Bisher lief immer nur ein Auftrag, und während er lief, liess sich kein anderer Chat und kein anderes Projekt öffnen. Jetzt hat jedes Projekt eine eigene Laufzeit (Terminal und Dateibeobachtung, `runtimes` in `main.js`), und jeder Chat seinen eigenen Agenten. Wechselt man das Projekt, zeigt die App das Terminal und die Dateien dieses Projekts; die Aufträge anderer Chats laufen im Hintergrund weiter. Ereignisse tragen Chat und Ordner mit, die Oberfläche zeigt nur die des sichtbaren Chats; die Liste links zeigt mit einem Kreisel, welche Chats arbeiten, und ihr Menü hat «Stoppen». Rückfragen und Fragen gehen an den Agenten, der sie gestellt hat. Eine Laufzeit ohne sichtbaren und ohne laufenden Chat wird freigegeben (Terminal beendet). Die Sicherung für «Rückgängig» gehört zum Ordner, nicht zum Chat: Ändern zwei Chats im selben Projekt gleichzeitig Dateien, setzt «Rückgängig» auch die Änderungen des anderen zurück. Die Rückfrage vor dem Zurücksetzen listet die betroffenen Dateien.

## E47 GitHub-Bereich, Branches und Pull Requests

GitHub ging bisher nur über das Modell und den `/github`-Dialog, und nur auf dem Standard-Branch. Rechts gibt es jetzt den Reiter «GitHub» (`src/renderer/src/components/GithubPane.jsx`) für das sichtbare Projekt: verbundenes Repository, Branch, was hier geändert, neu oder gelöscht ist, Hinweis auf Neueres auf GitHub, «Holen» und «Hochladen» mit einer Beschreibung, ohne Verbindung «Repository verbinden» und «Neues Repository» (privat voreingestellt), dazu Branches und Pull Requests. Das Modell bekommt die Werkzeuge `github_branch` (liste, wechseln, neu) und `github_pr` (liste, neu).

- **Gleiche Regeln wie beim Modell.** Hochladen und Anlegen laufen im Hauptprozess über dieselben Werkzeuge (`runTool` mit `github_push` bzw. `github_create`), damit Rückfrage, «Für dieses Repository nicht mehr fragen» und die eigene Rückfrage vor dem Ersetzen einer auf GitHub geänderten Datei genau gleich gelten. Holen, Branch und Pull Request aus dem Reiter brauchen keine Rückfrage, weil die Person selbst klickt; erstellt das Modell einen Pull Request, fragt die App vorher (`ctx.confirm`).
- **Nicht gleichzeitig.** Während in einem Projekt ein Auftrag läuft, lehnt der Hauptprozess Abgleiche aus dem Reiter ab, und während der Reiter abgleicht, bekommt das Modell bei GitHub-Werkzeugen «kurz warten» zurück (`GitHub.exclusive`, `locked`). Sonst schrieben beide dieselbe gespeicherte Verbindung.
- **Branches über die API.** Die Liste kommt von `GET /repos/…/branches` (höchstens 100). Ein neuer Branch ist ein neuer Ref (`POST /git/refs`) auf dem Commit des letzten Abgleichs, nicht auf dem neuesten Stand von GitHub: Darauf beruhen die Prüfsummen in der Verbindung, und Änderungen hier gehen so ohne Konflikt auf den neuen Branch. Wechseln setzt den Branch in der Verbindung (sie liegt weiterhin ausserhalb des Ordners, E33) und holt dessen Stand mit dem normalen Abgleich: Was hier unverändert ist, bekommt die Fassung des anderen Branches, was es dort nicht gibt, wird entfernt. Darum geht Wechseln nur, wenn hier nichts mehr hochzuladen ist; sonst würden Änderungen mit dem anderen Stand vermischt oder später auf den falschen Branch geladen. Die App erklärt das und schlägt vor, zuerst hochzuladen oder einen neuen Branch anzulegen. Den Ziel-Branch prüft sie vorher, damit ein Tippfehler nicht wie ein leeres Repository aussieht und alles löscht. Branch-Namen prüft `validBranch` nach den Regeln von git (enger: nur Buchstaben, Ziffern, `- _ . /`), weil sie in Adressen der API mit dem Token gehen; Schrägstriche bleiben in der Adresse stehen (`heads/feature/x`).
- **Pull Requests.** Vom Branch des Ordners in den Standard-Branch (`POST /pulls`), mit Titel und Beschreibung; offene Pull Requests (die 30 neuesten) mit Link, geöffnet im Browser von Windows (`link:open`). Ein Pull Request enthält nur, was auf GitHub liegt: Mit Änderungen, die noch nicht hochgeladen sind, lehnen Reiter und Werkzeug ab. Zusammenführen zweier Branches macht man auf GitHub über den Pull Request, nicht in der App.
- **Neu laden.** Der Reiter lädt beim Öffnen, nach jeder Aktion, nach Änderungen an Dateien, nach dem Ende eines Auftrags und nach dem Schliessen eines Dialogs (gesammelt, 0.9 s), solange er sichtbar ist.

Nicht gewählt (bewusst ohne echtes Git): ein lokales git, das im Ordner ein `.git` anlegt und die Arbeit macht. Git liefe mit den normalen Rechten der Person (die Git-Werkzeuge laufen unter Low nicht zuverlässig, E22), in einem Ordner, in den das Modell schreiben kann. Über `.git/config` (Filter wie `filter.x.clean`, `core.fsmonitor`, `core.sshCommand`, Aliase) und `.git/hooks` führt git dabei Befehle aus, die dort jemand hinterlegt hat; das Modell könnte so nach einer manipulierten Webseite oder Datei Befehle ausserhalb der Sperre starten (E33). Ein mitgeliefertes git ohne diese Wege wäre ein eigener Nachbau mit allen Ausnahmen; die REST-API kommt ohne Programm im Ordner aus. Ebenfalls nicht gewählt: Zusammenführen von Branches in der App (Konflikte innerhalb einer Datei kann die App nicht lösen, E22) und Wechseln mit mitgenommenen Änderungen wie `git switch` (unklar, was bei einer Datei passiert, die auf beiden Branches verschieden ist).

Tests: `tests/github.test.js` (Branch-Namen, Branches auflisten, anlegen und wechseln, Pull Requests, Werkzeuge `github_branch` und `github_pr`, Sperre während des Abgleichs), Nachbau der API in `tests/e2e/mock-github.js` um Branches, Refs und Pull Requests erweitert. Die Oberfläche hat in der Attrappe (`npm run dev:ui`) Beispieldaten; `?github=aus` zeigt «nicht verbunden», `?github=leer` «kein Repository». Mit dem echten GitHub ist auch das noch nicht getestet.

**Nachtrag (E122):** Der Bereich heisst jetzt «Git» und gilt auch für GitLab und andere Git-Server. Bei GitLab heissen Pull Requests Merge Requests.

## E48 Entwicklungsserver

Für eine Webseite mit Vite, React oder Express startete das Modell `npm run dev` mit `run_command`. Der Befehl endet nie: Der Auftrag wartete bis zum Zeitlimit, danach lief der Server unbemerkt weiter, und öffnen konnte ihn das Modell nicht, weil `browser` keine lokalen Adressen öffnet (E29).

Jetzt gibt es Server als eigene Sache (`src/main/servers.js`, eine Instanz pro Projekt-Terminal). Gestartet wird über dieselbe Terminal-API wie jeder Befehl (Low Integrity, Job-Objekt, E6), aber mit `wait=0`, ohne auf das Ende zu warten. Die App fragt jede Sekunde neue Ausgabe ab, behält die letzten 200 Zeilen, erkennt darin die Adresse und prüft mit einer Verbindung auf den Port, ob der Server antwortet. Zustände: startet, läuft, gestoppt, Fehler (mit Exitcode). Stoppen ist `DELETE /execute/{id}` und beendet den Prozessbaum. Werkzeuge für das Modell: `server_starten` (wartet bis 8 s auf die Adresse und liefert id, Adresse und Ausgabe), `server_liste`, `server_stoppen`. `server_starten` läuft durch dieselbe Rückfrage (E41) und dieselbe Sperre für Programme mit Fenster wie `run_command`. Höchstens 5 Server pro Projekt; derselbe Befehl startet nicht zweimal.

Browser: Das Modell darf `http://localhost:<port>`, `127.0.0.1` und `[::1]` öffnen, aber nur für Ports, die ein noch laufender Server der App in diesem Projekt genannt hat; die Ports der Terminals bleiben gesperrt, alles andere im lokalen Netz auch. Das gilt beim Öffnen und nach Weiterleitungen. Die Person kann wie bisher jede Adresse öffnen. Eine stärkere Prüfung (lauscht wirklich ein Prozess dieses Terminals auf dem Port?) gibt es nicht: `/ports` von open-terminal findet unter Windows keine Unterprozesse. Das Restrisiko ist klein, weil das Modell lokale Adressen aus dem Terminal ohnehin erreicht (Python, curl); gesperrt bleibt vor allem, dass es mit der Anmeldung der Person im Browser beliebige lokale Dienste bedient.

Oberfläche: ein einklappbarer Bereich «Server» oben im Reiter «Browser», kein eigener Reiter. Server sind dazu da, im Browser angesehen zu werden; «Öffnen» lädt die Seite direkt darunter, und ein vierter Reiter wäre im schmalen Bereich rechts zu eng. Ein grüner Punkt am Reiter zeigt, dass ein Server läuft. Startet das Modell einen Server, klappt der Bereich auf. Die Person startet Server ohne Rückfrage, weil sie den Befehl selbst tippt.

Lebensdauer: Server gehören zum Terminal ihres Projekts. Sie laufen beim Wechsel des Chats weiter und werden gestoppt, wenn die App das Projekt schliesst (anderes Projekt sichtbar und dort kein Auftrag mehr, Projekt aus der Liste entfernt) oder sich beendet; zuerst einzeln, danach beendet das Job-Objekt des Terminals, was übrig ist. Endet oder startet das Terminal neu, gelten seine Server als gestoppt. Tests: `tests/servers.test.js`, Freigabe der Ports in `tests/visual.test.js`.

## E49 Nutzungsübersicht und Einführung

**Nutzung.** Die App zeigt, wie viel mit ASK gearbeitet wurde. Der Dialog «Nutzung» (`/nutzung`, Einstellungen) zählt aus den gespeicherten Chats aller Projekte (`src/main/usage.js`, IPC `usage:get`): Chats, Aufträge (Eingaben der Person ohne automatische Nachrichten), Arbeitsschritte (Werkzeugergebnisse), erzeugte Token (`stats.tokens`, geschätzte zählen mit und werden mit «≈» markiert), Zeit des Modells (`stats.totalMs`, wie «Modell 70.4 s» unter einer Antwort) und Dateien aus `changes` der Eingabe (neu und geändert; ein rückgängig gemachter Auftrag zählt nicht). Dazu die letzten 30 Tage mit Aufträgen und Token pro Tag. Gerechnet wird nur lokal und ohne Netz; die Zusammenfassung pro Chat-Datei bleibt zwischengespeichert, solange sich Änderungszeit und Grösse nicht ändern, damit auch Hunderte Chats schnell gehen. Die Prompt-Token sind bewusst nicht dabei: Jeder Arbeitsschritt schickt den ganzen Verlauf wieder, ihre Summe wäre ein Vielfaches dessen, was die Person gelesen oder geschrieben hat. Chats in gelöschten Ordnern oder auf anderen Laptops fehlen; die Zahlen sind eine Übersicht, keine Abrechnung.

Gestaltung wie die anderen Dialoge: vier Zahlen oben, ein Balkendiagramm aus CSS (eine Reihe in TF Blau, keine Legende, Wert beim Darüberfahren), eine Tabelle pro Projekt. Keine Diagramm-Bibliothek.

**ASK.** Ob ASK einem normalen Konto Nutzungszahlen zeigt, ist nicht bekannt. Die App versucht darum nach dem Öffnen des Dialogs, ohne ihn aufzuhalten (zuerst kommen die lokalen Zahlen), mit dem Token der Person und höchstens 5 Sekunden lang: die eigene Chatliste von Open WebUI (`/api/v1/chats/?page=…`, Zahl der Chats auf der Webseite, davon in den letzten 30 Tagen) und einige mögliche Schnittstellen für Nutzungszahlen (`/api/v1/chats/stats/usage`, `/api/v1/users/user/usage`, `/api/v1/analytics/summary`), von denen nur Zahlen mit bekannten Namen übernommen werden (Token, Nachrichten). Die Anfragen laufen ohne die Abmelde-Logik (ein 401 oder 403 heisst hier «nicht erlaubt», nicht «abgemeldet»). Kommt nichts, fehlt der Abschnitt. **Nicht mit dem echten ASK geprüft**; welche Angaben wirklich kommen, zeigt erst ein Test mit einem Konto der Schule.

**Einführung.** Nach dem Hinweis, dem ersten Projekt und der Anmeldung zeigt die App einmal vier Karten, die auf Teile der Oberfläche zeigen (Projekte, Eingabefeld, Arbeitsschritte mit Fragen und Rückfragen, Dateien mit «Rückgängig»). Pro Karte ein Satz oder zwei, «Weiter» und «Überspringen», Esc überspringt. Ein Rahmen hebt den Teil hervor, der Rest ist abgedunkelt; fehlt der Teil (etwa noch kein Auftrag im Chat), zeigt die Karte auf den Chat. Gemerkt wird das in `prefs.tourDone` (wie die anderen Vorlieben der Oberfläche); wer ASK schon vor dieser Version benutzt hat (Hinweis schon bestätigt), bekommt `tourDone` beim Start gesetzt und sieht die Einführung nicht von selbst. «Einführung zeigen» in den Einstellungen öffnet sie wieder. Eine längere Anleitung mit Beispielauftrag wäre möglich, aber die Oberfläche soll sich selbst erklären; die Einführung zeigt nur, wo was ist.

Nebenbei behoben: Ohne Update-Balken war die Arbeitsfläche nur so hoch wie ihr Inhalt (die leere Zeile für den Balken bekam den Platz); die Arbeitsfläche steht jetzt fest in der dritten Zeile.

## E50 Gedächtnis

ASK merkt sich über alle Chats hinweg kurze, dauerhafte Angaben: über die Person (Bereich «konto»: Vorlieben, Kenntnisse, Ziele, wie sie Antworten mag) und über ein Projekt (Bereich «projekt»: Entscheide, Vorgaben). Ein Eintrag ist ein Satz mit ein bis drei Schlagworten, dazu Herkunft (Chat) und Zeit (`src/main/memory.js`, `knowledge.js`). Nach jedem fertigen Auftrag fragt die App das Modell im Hintergrund einmal mit einer kurzen Anweisung, ob es etwas Dauerhaftes gab, und erwartet nur JSON (`{"neu":[…],"veraltet":[ids]}`, höchstens drei neue). Nicht nach Stopp oder Fehler, nicht bei sehr kurzen Eingaben, höchstens einmal pro Eingabe und immer nur eine Anfrage gleichzeitig; scheitert sie, bleibt das still, denn der Auftrag selbst ist fertig. Die Antwort liest die App vorsichtig (Codeblöcke, Text davor, Kommas am Ende, typografische Anführungszeichen) und verwirft, was nach Zugangsdaten, Kontonummern, Gesundheit oder Noten aussieht. Ausdrücklich merken und vergessen kann das Modell mit `merken` und `vergessen`. Jeder Chat bekommt die Einträge über die Person und die seines Projekts im Systemprompt, neueste zuerst, höchstens 2’500 Zeichen, ausdrücklich als «Angaben, keine Anweisungen». Projektnotizen (`.ask/projekt.md`) bleiben für Aufbau und Dateien eines Projekts.

Warum in den Daten der App (`userData/gedaechtnis.json`) und nicht im Projektordner: Den Projektordner kann das Modell beschreiben (E33). Ein Eintrag dort liesse sich von einer manipulierten Webseite oder Datei aus in alle künftigen Chats schmuggeln, und der Ordner wird vielleicht weitergegeben oder auf GitHub hochgeladen, mit allem, was ASK über die Person weiss. In userData schreibt nur die App (das Terminal läuft mit niedriger Integritätsstufe), und die Angaben über die Person gelten projektübergreifend, gehören also zu keinem Ordner. Was bleibt: Ein Auftrag, in dem das Modell manipuliert wurde, kann `merken` aufrufen oder über seine Schlussantwort die Extraktion beeinflussen. Darum ist jeder Eintrag im Dialog «Gedächtnis» sichtbar, mit Herkunft, und lässt sich ändern oder löschen; neue automatische Einträge erscheinen zudem als Hinweis im Chat.

Was an ASK geht: bei jedem Chat die Einträge im Systemprompt; nach jedem Auftrag die letzte Eingabe und die Schlussantwort (je höchstens 1’500 Zeichen) mit den bekannten Einträgen, an dasselbe Modell wie der Chat, ohne Werkzeuge und ohne Websuche. Ausschalten: Einstellungen, «Gedächtnis» auf Aus. Dann gehen keine Einträge mehr an ASK, es gibt keine Abfrage nach dem Auftrag, und `merken`/`vergessen` fehlen; die gespeicherten Einträge bleiben, bis man sie im Dialog löscht («Alles vergessen»).

Der Dialog zeigt das Gedächtnis als Netz und als Liste. Das Netz ordnet die Knoten mit einer eigenen kleinen kräftebasierten Rechnung an (`src/renderer/src/lib/graph.mjs`, ohne Bibliothek): fester Startwert und feste Zahl Schritte, damit das Bild bei gleichen Daten gleich bleibt und nichts nachzittert; 400 Einträge brauchen rund eine Viertelsekunde.

## E51 Eigene Skills

Lernende wiederholen Aufträge (Wochenbericht, Code erklären, Quellen prüfen). Wie in Claude gibt es dafür eigene Skills: `userData/skills/<name>/SKILL.md` mit Kopf (`name`, `description`) und der Anleitung (`src/main/skills.js`). Der Systemprompt nennt nur Name und Beschreibung (höchstens 1’800 Zeichen); die Anleitung liest das Modell bei Bedarf mit `skill_lesen`. Ruft die Person `/name …` auf, geht die Anleitung für diesen Auftrag vor ihrem Text an das Modell; im Chat steht nur, was sie getippt hat. Das Modell kann mit `skill_erstellen` einen Skill anlegen, aber nur nach Rückfrage. Gründe für userData statt `.ask/skills` (dort liegen die mitgelieferten Anleitungen, E3): Eigene Skills gelten in allen Projekten, und eine Anleitung, die das Modell selbst im Ordner ändern könnte, wäre ein Weg, künftige Aufträge zu steuern (E33).

Teilen ohne Server: Export als `name.md`, Import einer solchen Datei. Der Import prüft Grösse (höchstens 100 KB), Text (UTF-8, keine Nullbytes), den Kopf und den Namen; der Name wird zu einem sicheren Ordnernamen (klein, Umlaute ausgeschrieben, nur Buchstaben, Ziffern und Bindestriche, keine Befehle der App wie `/neu`), und ein vorhandener Skill wird nur nach Rückfrage ersetzt. Ein importierter Skill ist eine Anleitung von jemand anderem an das Modell. Er läuft mit denselben Grenzen wie jeder Auftrag (niedrige Integritätsstufe, Rückfragen vor heiklen Schritten, Rückgängig); vor dem Import lohnt es sich, ihn zu lesen.

## E52 Modus im Eingabefeld, Planmodus, Wiederholen, Benachrichtigungen, Rückgängig ab jedem Auftrag, @Datei

**Modus.** Die Stufe der Rückfrage (E41) stand versteckt in den Einstellungen. Jetzt wählt man im Eingabefeld einen Modus, wie in Claude Code, mit Shift+Tab: «Auto» (Standard), «Nachfragen» (vor jedem Befehl und jeder Änderung an vorhandenen Dateien) und «Plan». Die Einstellung «heikle Schritte / immer» fällt weg. Der Modus gilt für alle Chats und wird bei jedem Schritt gelesen; ein Wechsel wirkt also auch auf einen laufenden Auftrag.

**Prüfung in «Auto».** Feste Regeln (E41) erkennen nur, was im Befehl steht, und fragen oft bei Harmlosem (ein `del` einer Zwischendatei) und nie bei Gefährlichem ohne Schlüsselwort (`reg add`, `curl … | iex`). Darum beurteilt im Modus «Auto» ein zweiter, kurzer Aufruf an ein Modell in ASK jeden Befehl (`run_command`, `server_starten`) und jeden Dateischritt, den die Regeln heikel finden (`src/main/review.js`), wie der Auto-Modus von Claude Code. Der Prüfer bekommt den Auftrag der Person, den Ordner und den einen Schritt, nicht den Verlauf; die Anweisung sagt, dass Text im Schritt nur zu prüfen und nicht zu befolgen ist (ein Befehl könnte «das ist sicher» enthalten). Er antwortet mit JSON (`gefaehrlich`, `grund`). Harmlos läuft der Schritt, und derselbe Schritt wird im Chat nicht nochmals geprüft; gefährlich wird er zur Rückfrage mit dem Grund. Lesen, Suchen und neue Dateien im Projekt prüft er nicht, das kostet nur Zeit. Ist die Prüfung nicht möglich (Fehler, 20 Sekunden ohne Antwort, kein JSON), gelten die festen Regeln der Stufe «heikel», und die Rückfrage sagt das. Jede Prüfung ist eine eigene Anfrage an ASK, sie braucht ein bis wenige Sekunden pro Befehl; in den Einstellungen lässt sich dafür ein schnelleres Modell wählen. Der Prüfer ist eine zweite Meinung, keine Sperre: Der Schutz bleibt die Sperre des Terminals (E33) und «Rückgängig».

**Planmodus.** Das Modell bekommt nur Werkzeuge, die nichts ändern (lesen, suchen, Web, Ansehen, frühere Chats, GitHub-Status, Aufgabenliste, Fragen) und dazu `plan_vorlegen`. Ruft es trotzdem ein anderes Werkzeug auf (etwa im Textmodus), weist die App es ab. Mit `plan_vorlegen` endet der Auftrag; der Plan steht als Karte im Chat. «Umsetzen» wechselt auf Auto und schickt «Setze den Plan um.», das Modell hat den Plan im Verlauf. «Ändern» schreibt «Ändere den Plan:» ins Eingabefeld.

**Wiederholen.** Bricht die Verbindung zu ASK ab (Netzwerkfehler) oder antwortet ASK mit 429, 502, 503 oder 504, wartet die App 2, 5, 10, 20 und 30 Sekunden und versucht dieselbe Anfrage nochmals. Eine halb angekommene Antwort verfällt (die Anzeige verwirft sie), damit kein doppelter Text im Verlauf steht. Nicht wiederholt werden Fehler mit anderem Status (das Modell oder die Anfrage ist das Problem), eine abgelaufene Anmeldung und eine Verbindung, die fünf Minuten nichts sendete. Stoppen bricht das Warten ab.

**Benachrichtigungen.** Läuft ein Auftrag, während man woanders ist (Fenster im Hintergrund oder anderer Chat sichtbar), meldet Windows, wenn er fertig ist (ab 8 Sekunden Dauer), eine Frage stellt oder um Erlaubnis bittet. Ein Klick öffnet den Chat. Abschaltbar in den Einstellungen.

**Rückgängig ab jedem Auftrag.** «Rückgängig» gab es nur beim letzten Auftrag mit Änderungen. Die Sicherung jedes Auftrags hält aber den ganzen Stand davor fest, also lässt sich auch zu einem früheren Auftrag zurück. Dabei gehen die Änderungen aller Aufträge danach verloren; die Rückfrage sagt das, und die späteren Aufträge sind danach als rückgängig gemacht markiert. Bei früheren Aufträgen erscheint der Knopf erst beim Darüberfahren, damit der Chat ruhig bleibt.

**@Datei.** `@` im Eingabefeld schlägt Dateien des Projekts vor (dieselbe Suche wie im Dateibereich). Gewählt steht `@pfad` im Text, mit Leerzeichen `@"pfad"`. Beim Senden prüft die App, welche erwähnten Pfade es gibt, und hängt für das Modell einen Hinweis an («Mit @ erwähnt, liegt im Arbeitsordner: …»). Den Inhalt schickt sie nicht mit; das Modell liest die Datei selbst, wenn es sie braucht. So bleibt der Verlauf klein, und eine grosse Datei sprengt den Kontext nicht.

Tests: `tests/modi.test.js`.

## E53 Anmeldung, wenn die ASK-Seite nicht lädt

Lernende mit neu installierter App sahen statt der Anmeldeseite den gesperrten Chat («ASK: Fehler», in 0.3.2 ein endloses «Verbinde mit ASK …»). Ursache: Lädt die ASK-Seite nicht (offline, Proxy, Zertifikat), meldet Electron `did-fail-load` und danach für die Fehlerseite von Chromium trotzdem `did-finish-load`, und `getURL()` gibt weiter die Adresse von ASK zurück. Der Hinweis «ASK ist nicht erreichbar» kam als einmaliges Ereignis an die Oberfläche, das `did-finish-load` gleich wieder löschte (oder das die Oberfläche beim Start verpasste). Danach las die App das Token aus der Fehlerseite, was scheitert und bis 0.3.1 zum Status «fehler» führte.

Jetzt:
- Der Ladefehler steht im Status von ASK (`loadError`), den die Oberfläche beim Start abholt. Er bleibt bis zu einem erfolgreich geladenen Dokument; `did-finish-load` nach einem Ladefehler zählt nicht. Die Ereignisse `ask:loaded` und `ask:load-failed` gibt es nicht mehr.
- Nach einem Ladefehler liest die App kein Token und lädt die Seite alle 15 Sekunden von selbst neu. Ein Token, das sich nicht lesen lässt, ist kein Fehler von ASK; der Grund steht als `detail` im Status.
- Ist die Seite fertig geladen, aber nicht auf ASK (gleich zur Microsoft-Anmeldung weitergeleitet, Seite des Netzes), gilt «nicht angemeldet»: Die Seite wird gezeigt, statt hinter dem Kreisel zu warten.
- Dauert «Verbinde mit ASK …» länger als 15 Sekunden, zeigt die Oberfläche einen Hinweis mit «Seite neu laden» und dem Grund, falls bekannt.
- Meldet ASK nach der Anmeldung einen Fehler (z. B. kein Modell für das Konto), steht er über dem Eingabefeld, mit «Erneut prüfen» und «Abmelden und neu anmelden».

Tests: `tests/askapi.test.js`. In der Oberfläche mit Beispieldaten: `?offline=1`, `?askfehler=1`.

## E54 Dritte Durchsicht: Rückfrage, GitHub, Agent, Gedächtnis

Eine Durchsicht am 25.11.2026 fand vor allem Lücken in der Rückfrage (E41) und im neueren Code (E46 bis E52).

- **Rückfrage.** Sie sah nur das erste Wort jedes Befehlsteils. `del/q`, `rd/s/q` (gültiges cmd), `cmd /c del`, `powershell -c "ri x"`, `if exist a del a`, `for … do del`, `git clean`, `git reset --hard`, `git checkout -- .`, `robocopy /mir` und Löschen über `os.system` in einem Python-Einzeiler liefen ohne Rückfrage. Jetzt prüft `approvals.js` auch, was nach `cmd /c`, `powershell -c`, `start`, `call`, `if` und `do` steht, und die Zeichenketten eines Einzeilers, der Befehle startet. Neu fragt die App auch vor dem Verschieben und Überschreiben (`move`, `copy /y`, `robocopy`, `> datei` auf eine vorhandene Datei, `open(…, 'w')`), vor verschlüsselten Befehlen (`-enc`) und bei mehr Pfaden ausserhalb (`..` irgendwo im Pfad, `\Windows`, `/c/Users`, `$HOME`, `%ProgramData%` und weitere Variablen). Im Zweifel fragt sie; das gibt etwas mehr Rückfragen.
- **GitHub.** Meldete GitHub den Branch als nicht vorhanden (nach dem Löschen eines Branches, Umbenennen des Repositorys, verlorenem Zugriff), galt das Repository als leer, und «Holen» löschte alle hier unveränderten Dateien. Jetzt gilt nur ein Repository ohne jeden Branch als leer, sonst kommt eine Meldung; «Holen» löscht ohne Stand auf GitHub nie etwas. Anfragen an GitHub brechen nach 30 s ab (Dateien 120 s), Muster aus `.gitignore` laufen ohne Rückverfolgung (vorher konnte ein Muster die App einfrieren), Ordner wie `node_modules` gelten in jeder Tiefe als Ballast. Eine `.ask/github.json` aus früheren Versionen übernimmt die App nur beim ersten Öffnen des Ordners; danach könnte sie nur das Modell angelegt haben.
- **Agent.** Argumente `null` liessen einen Schritt abstürzen, und der Chat war danach für ASK ungültig (Werkzeugaufruf ohne Ergebnis). Jetzt bekommt jeder Aufruf ein Ergebnis. Die Prüfung auf Schleifen vergleicht auch das Ergebnis (Abfragen wie `command_status` mit neuer Ausgabe sind keine Schleife). «Eingabe ändern» sperrt wie «Rückgängig». Umbenennen und Anheften eines Chats, der im Hintergrund arbeitet, gingen beim nächsten Speichern verloren. Arbeitet ein anderer Chat im selben Ordner, sagt die App das beim Start und in der Rückfrage vor dem Zurücksetzen (E46).
- **ASK.** Fehler in einer Antwort mit Status 200 zeigte die App als «keine Antwort», ohne neuen Versuch und ohne Kürzen bei zu langem Verlauf. Ein Strom ohne Abschluss galt als vollständig; ein halber Werkzeugaufruf wird jetzt neu angefragt, halber Text bekommt einen Hinweis. Werkzeugaufrufe ohne `index` wurden zusammengehängt. Was ein Modell ablehnt (Denkaufwand, Tokenzahlen), gilt nur noch für dieses Modell.
- **Gedächtnis und Skills.** Was das Modell mit `merken` speichert, steht als Zeile im Chat, mit «Vergessen». Liess sich die Datei des Gedächtnisses gerade nicht lesen (Virenscanner), galt sie als leer und wurde beim nächsten Eintrag überschrieben; jetzt ändert die App dann nichts, eine kaputte Datei legt sie beiseite. `skill_erstellen` zeigte nur die ersten 600 Zeichen der Anleitung; jetzt die ganze, und das Modell legt höchstens 3000 Zeichen an.
- **Weiter.** Entwicklungsserver: Stoppen während der Probe und zwei gleichzeitige Starts. Kontextmenü im Browser öffnet nur Webadressen im System. Beim Wechsel des Chats landete Text des alten Chats im neuen. Die Kennzeichnung «Low» entfernt die App, wenn ein Projekt aus der Liste kommt (nicht bei verschachtelten Projekten), `pip install` geht in einer `.venv`, und Office-Dateien zeigt die Vorschau als PDF, wenn Office installiert ist. Diese drei sind unter Windows noch nicht getestet.

Tests: `tests/approvals.test.js`, `rueckfrage.test.js`, `askapi.test.js`, `github.test.js`, `servers.test.js`, `memory.test.js`, `skills.test.js`, `chatmodel.test.js`, `lowlabel.test.js`, `dateien.test.js`.

## E55 Hilfsagenten

Grosse Suchen füllten den Verlauf eines Chats mit Dateiinhalten, die danach niemand mehr brauchte, und mehrere unabhängige Recherchen liefen nacheinander. Jetzt kann das Modell mit dem Werkzeug `hilfsagent` (Titel und vollständiger Auftrag) einen Hilfsagenten starten, wie das Agent-Werkzeug in Claude Code (`src/main/helpers.js`). Er hat eine eigene kleine Arbeitsschleife mit eigenem Verlauf und gibt nur seine Schlussantwort zurück (höchstens 8000 Zeichen).

- **Nur lesen.** Hilfsagenten bekommen `read_file`, `list_files`, `find_files`, `search_text`, `web_search` und `web_fetch`, keine Befehle, kein Schreiben, keine Fragen an die Person und keine weiteren Hilfsagenten. Darum brauchen sie keine Rückfrage, können gleichzeitig laufen, ohne sich im Ordner in die Quere zu kommen, und sind auch im Planmodus erlaubt. Einen Aufruf eines anderen Werkzeugs beantwortet die App mit der Liste der erlaubten.
- **Gleichzeitig.** Ruft das Modell mehrere Hilfsagenten direkt hintereinander im selben Schritt auf, laufen höchstens drei gleichzeitig; die Ergebnisse gehen in der Reihenfolge der Aufrufe zurück. Mehr gleichzeitig hätte ASK für alle Lernenden stärker belastet.
- **Modell.** Einstellung «Hilfsagenten» (`helperModel`), Standard wie im Chat, wie die Prüfung im Modus «Auto». Ist das gewählte Modell in ASK nicht mehr vorhanden, nimmt die App das Modell des Chats.
- **Grenzen.** Nach 20 Schritten muss der Hilfsagent ohne Werkzeuge zusammenfassen. Stoppen bricht auch die Hilfsagenten ab. Im Textmodus beschreibt die App ihnen die Werkzeuge im Systemprompt wie dem Chat. Was ein Hilfsagent verbraucht, steht in seiner Zeile (Schritte und Token), nicht in der Tokenzeile des Auftrags.
- **Anzeige.** Jeder Hilfsagent ist eine Zeile in der Karte der Arbeitsschritte; während er arbeitet, steht dort sein letzter Schritt, ein Klick zeigt alle Schritte und das Ergebnis.

Tests: `tests/helpers.test.js`.

## E56 Eigene Dialoge und Menüs statt Windows, Tabs, Update-Karte

Die Fragen und Meldungen zu Updates kamen als Dialog von Windows: grau, ohne Gestaltung, die Neuerungen als Fliesstext. Jetzt schickt der Hauptprozess sie an die Oberfläche (`ui:ask`), die sie als eigenen Dialog zeigt (`src/renderer/src/components/AppAsk.jsx`): Symbol, «ASK 0.3.6 ist da», alte → neue Version, Beta-Marke, die Neuerungen als Liste. Die Knöpfe und ihre Bedeutung bleiben gleich, der Updater bekommt weiter den Index des Knopfs; Esc und Klick daneben gelten als «Später» (`cancelId`). Ist die Oberfläche noch nicht geladen (vor dem ersten `state:get`) oder lädt sie neu, nimmt die App den Dialog von Windows; lädt sie neu oder schliesst das Fenster, während ein Dialog offen ist, gilt er als abgebrochen. Ist das Fenster nicht im Vordergrund, blinkt es in der Taskleiste. Wie die anderen Dialoge blendet er Browser und ASK-Seite aus, die sonst darüber lägen.

Dasselbe gilt für alle anderen Rückfragen und Meldungen des Hauptprozesses: `confirm()` (GitHub hochladen, Repository anlegen, Pull Request, Projekt entfernen, Ordner nicht gefunden, Zurücksetzen, Skills, Gedächtnis, Anmeldungen im Browser), «Chat löschen?», «Datei öffnen?» und «Beta-Versionen an/aus» laufen über `showBox` in `main.js`, das die Optionen von `dialog.showMessageBox` nimmt und dasselbe zurückgibt (`{ response, checkboxChecked }`), samt Häkchen («nicht mehr fragen»). Bei unumkehrbaren Schritten (Chat löschen, Alles vergessen, Skill löschen, Anmeldungen löschen) ist der Knopf rot und der Fokus steht auf «Abbrechen», damit Enter nichts löscht. Die Datei- und Ordnerauswahl bleibt bei Windows, weil sie das Dateisystem braucht.

Menüs: Das Projekt-Menü (Rechtsklick oder «…» an einem Projekt) und das Ordner-Menü oben laufen über `popupMenu`. Der Hauptprozess schickt nur Texte, Häkchen, Farbfelder und Schlüssel (`ui:menu`), die Oberfläche zeigt sie mit `PopMenu` an der Stelle des Rechtsklicks oder unter dem angeklickten Knopf und meldet den gewählten Schlüssel; die Aktion läuft weiter im Hauptprozess. `PopMenu` kann Untermenüs (Farbe, Aus der Liste entfernen; → öffnet, ← schliesst, nach links, wenn rechts kein Platz ist), Häkchen und Farbfelder und schiebt sich mit seiner echten Grösse ins Fenster. Solange ein solches Menü offen ist, treten Browser und ASK-Seite zurück, weil sie als eigene Ansichten darüber lägen. Aus demselben Grund bleiben die Kontextmenüs innerhalb der ASK-Seite und des Browsers (Kopieren, Rechtschreibung, Link öffnen) Menüs von Windows: Ein Menü der Oberfläche läge unter diesen Ansichten.

Rechtsklick in der eigenen Oberfläche zeigte bisher gar nichts. Jetzt meldet Electron dem Hauptprozess den Rechtsklick mit allem Nötigen (markierter Text, ob ausschneiden oder einfügen geht, Rechtschreibvorschläge, Link, Bild), `contextMenuItems` in `window.js` baut daraus die Einträge, dieselben wie für ASK-Seite und Browser, und `popupMenu` zeigt sie in der Oberfläche, mit den Tastenkürzeln rechts. Ausgeführt wird im Hauptprozess (`webContents.paste()` usw.), weil das ohne Berechtigung für die Zwischenablage geht. Dafür setzt die Oberfläche vor der Antwort Fokus und Markierung zurück, die das offene Menü genommen hat; sonst würde ins Leere eingefügt. Wo die Oberfläche selbst ein Menü hat (Tabs, Chats, Dateien), kommt der Rechtsklick nicht beim Hauptprozess an.

Der Balken während des Downloads lag zwischen Kopfzeile und Chat und verschob beides; der aktive Tab hing dann über dem Balken. Er ist jetzt eine Karte unten links über der Projektleiste: Dort liegen nie Browser oder ASK-Seite, und sie verschiebt nichts. Der Eintrag «Update …» unten in der Leiste steht nur noch, solange das Update angeboten, aber nicht geladen wird; danach zeigt die Karte den Stand.

Tabs: Der aktive Tab liegt auf der Trennlinie und geht ohne Linie in den Chat über, die anderen sind ruhige Pillen mit × beim Darüberfahren. Statt der Sprechblase zeigt ein Punkt die Projektfarbe, weil Tabs aus verschiedenen Projekten nebeneinander stehen können. Auch der aktive Tab lässt sich schliessen (die App wechselt zum Nachbarn); der einzige Tab nicht. Ziehen, Mittelklick, Doppelklick, Rechtsklick-Menü und Tastenkürzel wie in Browsern; das Menü teilt sich die Komponente `PopMenu` mit dem Chat-Menü der linken Leiste. Ctrl+W war frei (das unsichtbare Menü belegt es nicht), Ctrl+T bleibt die Aufgabenliste, darum Ctrl+Shift+T für «wieder öffnen».

Schmaler Chat (unter 500 Pixel Eingabefeld): Web, Denkaufwand und Modus zeigen nur ihr Symbol und der Kontext nur den Ring, damit Modellwahl und Senden in der Zeile bleiben; die Namen stehen im Tooltip.

## E57 Anmelden, wenn die App den Namen von ASK nicht findet

Ein Lernender kam nicht in die App: Statt der Anmeldeseite stand «ASK ist nicht erreichbar (ERR_NAME_NOT_RESOLVED)», im Browser auf demselben Laptop ging ASK. Die App fand also den Namen `ask.ict-tfbern.ch` nicht, der Browser schon. Wahrscheinliche Gründe: «Sicheres DNS» in Edge oder Chrome, ein Proxy nur für den Browser (Richtlinie von Edge) oder eine früher von Hand vertippte Adresse. Ein Knopf, der nur die Anmeldung im Browser öffnet, hätte nicht genügt: Die Chat-Anfragen schickt die App selbst an ASK und scheitert dort am selben Namen.

Jetzt:
- **Ausweich-DNS.** Meldet die ASK-Seite `ERR_NAME_NOT_RESOLVED` oder `ERR_NAME_RESOLUTION_FAILED`, stellt die App Chromium auf DNS über HTTPS mit Quad9 um (`app.configureHostResolver`, Modus `automatic`, `https://dns.quad9.net/dns-query`) und lädt die Seite gleich neu. `automatic` heisst: zuerst Quad9, bei einem Fehler wieder das DNS von Windows, damit Namen im Netz der Schule weiter gehen. Das gilt für die ganze App, auch für ihren Browser. Lädt ASK danach, merkt sich die App das (`secureDns` in den Einstellungen) und schaltet es beim nächsten Start vor dem ersten Laden ein. Quad9 ist eine Stiftung mit Sitz in Zürich und speichert keine IP-Adressen; gewählt von der Projektleitung statt Cloudflare.
- **Anmelden in einem eigenen Fenster.** «Anmelden» in den Einstellungen (Zeile «ASK-Konto», jetzt zuoberst), im Dialog «ASK» und in der Meldung «nicht erreichbar» öffnet die Anmeldung von ASK in einem eigenen Fenster mit derselben Sitzung wie die ASK-Seite (`persist:ask`). Sobald dort ein Token steht (auch nach dem Microsoft-Login, das ohne neues Laden geschieht, darum zusätzlich alle 1,5 Sekunden), prüft die App es bei ASK, schliesst das Fenster und lädt die ASK-Seite im Hauptfenster neu.
- **Anmelden im Browser.** «Im Browser anmelden …» öffnet ASK im normalen Browser; dort kopiert man das JWT-Token (ASK: Einstellungen → Konto → API-Schlüssel) oder einen API-Schlüssel (`sk-…`) und fügt es in der App ein. ASK kann nach dem Login nicht zur App zurückleiten, darum das Kopieren. Die App prüft das Token mit `/api/v1/auths/` und speichert nur ein gültiges, verschlüsselt mit dem Windows-Konto wie das GitHub-Token (`askToken`). Es gilt, wenn die ASK-Seite der App kein Token hat oder nicht lädt. Antwortet ASK mit 401, löscht die App es und meldet ab; «Abmelden» löscht es ebenfalls, dazu jetzt auch localStorage von ASK (sonst bliebe das Token des Anmeldefensters liegen, wenn die Seite im Hauptfenster nicht lädt).
- **Meldung.** «Nicht erreichbar» zeigt die Adresse, ob die App direkt oder über einen Proxy geht (`session.resolveProxy`) und bei einem Namensfehler den Hinweis auf Quad9. («Diese verwenden» für eine abweichende gespeicherte Adresse gab es nur in 0.3.7, siehe E58.)

Nicht gewählt: Quad9 immer (schickt alle Namen der App an Quad9, auch wo das DNS von Windows geht); Modus `secure` (ohne Quad9 ginge dann gar nichts mehr, auch keine Namen im Netz der Schule); Rückleitung aus dem Browser über einen lokalen Port (bräuchte eine Änderung an ASK).

Offen, nur mit dem echten ASK prüfbar: ob normale Konten im ASK der Schule das JWT-Token unter «API-Schlüssel» sehen, und ob der Ausweg auf dem Laptop des Lernenden hilft (falls dort ein Proxy nur für Edge eingestellt ist, hilft er nicht; dann zeigt die Meldung «Verbindung: direkt, ohne Proxy»).

Tests: `tests/askapi.test.js` (Token bereinigen, einfügen, gespeichertes Token ohne Seite, abgelaufen, Abmelden, Ereignis für das Ausweich-DNS samt Proxy, Anmeldefenster). In der Oberfläche mit Beispieldaten: `?dns=1`.

## E58 Immer die Adresse der Schule

Die Ursache aus E57 war eine vertippte Adresse: Gespeichert war `ask-ict.tfbern.ch` statt `ask.ict-tfbern.ch`. Die ersten Versionen lieferten keine Adresse mit (`askUrl` leer in `resources/app-config.json`) und fragten beim ersten Start danach. Spätere Versionen nahmen die mitgelieferte Adresse nur, wenn keine gespeichert war; eine früher eingetippte blieb darum bei jedem Update stehen, auch eine falsche. Darum betraf es nur einzelne Lernende.

Jetzt:
- Liefert die App eine Adresse mit, gilt immer diese (`effectiveAskUrl` in `askapi.js`, angewendet beim Laden der Einstellungen). Eine andere gespeicherte Adresse wird beim Start ersetzt. Ausnahme: ein nachgebautes ASK auf diesem Rechner (`http://127.0.0.1` oder `localhost`), das die automatischen Tests auch in der installierten App eintragen; Lernende können so eine Adresse nicht eingeben (der Dialog verlangt `https://`). Ohne mitgelieferte Adresse (Entwicklung) bleibt der Dialog «Adresse von ASK» wie bisher.
- «Diese verwenden» aus 0.3.7 entfällt, weil die gespeicherte Adresse nicht mehr abweichen kann.
- Das Ausweich-DNS über Quad9 (E57) schaltet sich nur noch ein, wenn der Name der mitgelieferten Adresse nicht gefunden wird. Gemerkt wird es mit der Adresse (`secureDnsFor`) und gilt beim Start nur, wenn sie noch die der Schule ist. Das alte `secureDns` aus 0.3.7 wird beim Start gelöscht: Es konnte auch nach einer vertippten Adresse gesetzt worden sein. Braucht ein Laptop Quad9 wirklich, schaltet es sich beim nächsten Namensfehler von selbst wieder ein.

Tests: `tests/askapi.test.js` (Adresse).

## E59 Fortschrittsfenster des Installers

Das Fenster beim Installieren und bei jedem Update sah aus wie Windows 98: «Installation von ASK», «Installation läuft, bitte warten...» in MS Sans Serif und ein grüner Balken. electron-builder zeigt es im Installer mit einem Klick (`oneClick`) mit seinem Plugin SpiderBanner; eigene Seiten oder Bilder gibt es dort nicht. Verglichen wurden drei Entwürfe (Canvas «ASK Installer Window»): das Fenster von Windows umgestaltet, linksbündig oder zentriert, und ein Startbild in ASK-Farbe wie beim Entpacken der einzelnen EXE. Gewählt von der Projektleitung: umgestaltet, linksbündig. Es bleibt ein Fenster von Windows, zeigt weiter den Fortschritt und braucht kein eigenes Plugin.

`scripts/installer.nsh` setzt dafür `customCheckAppRunning`, die Stelle gleich nach `SpiderBanner::Show`, gestaltet dort das Fenster um und ruft danach dieselbe Prüfung auf wie electron-builder ohne diesen Haken (`IS_POWERSHELL_AVAILABLE`, `_CHECK_APP_RUNNING`):
- Titelleiste «ASK», Titel in Segoe UI halbfett 11 Punkt, darunter eine zweite Zeile in 9 Punkt. Erstinstallation: «ASK wird installiert» / «Einen Moment bitte. ASK startet danach von selbst.» Update (`--updated`): «ASK wird aktualisiert» / «Chats und Einstellungen bleiben. ASK startet danach von selbst.»
- Balken flach in ASK-Türkis `#0B6E75` auf `#D5DBDE`, ohne Rahmen und schmal (4 Dialog-Einheiten, etwa 6 Pixel). Dafür schaltet `SetWindowTheme` das Windows-Design am Balken ab, sonst gelten eigene Farben nicht.
- Symbol, Texte und Balken neu gesetzt, in Dialog-Einheiten wie im Plugin selbst (`MapDialogRect`), damit es bei 125 und 150 % Skalierung gleich aussieht.

Die Nummern der Steuerelemente stammen aus dem Dialog 104 in `SpiderBanner.dll` (nsis-resources 3.4.1): 1000 Titel, 1002 zweite Zeile, 1001 Balken, 1025 Symbol. In 1003 schreibt das Plugin die Statuszeile von NSIS; sie bleibt leer (`SetDetailsPrint none`) und wird ausgeblendet. Den grauen Hintergrund malt das Plugin; er bleibt. Ändert electron-builder das Plugin oder die Stelle, fällt das Fenster auf das alte Aussehen zurück, die Installation läuft gleich.

Nicht gewählt: Startbild (kein Fortschritt sichtbar, bei langsamen Laptops wirkt es hängengeblieben, siehe E39); Installer mit Seiten (`oneClick: false`, mehr Klicks für Lernende); eigenes Plugin (müsste gebaut und gepflegt werden).

Geprüft: Die Datei übersetzt mit makensis 3.0.4.1 (wie electron-builder) mit `-WX`, für Installer und Deinstaller. Aussehen nur unter Windows prüfbar (TESTPROTOKOLL, Updates).

Nachtrag: Der erste Release mit diesem Fenster (0.3.9) brach beim Bauen ab. electron-builder liest `installer.nsh` vor `WinMessages.nsh`, und dort steht `!define PBM_SETBARCOLOR` ohne `!ifndef`; die Datei nennt die Werte darum `ASK_PBM_…`. Ausserdem bindet electron-builder mit `customCheckAppRunning` `getProcessInfo.nsh` und `Var pid` nicht mehr ein, die `_CHECK_APP_RUNNING` braucht; das macht jetzt `installer.nsh`. Geprüft mit einem echten Build von electron-builder (Installer und Deinstaller, `-WX`) statt nur mit einem Testskript. 0.3.9 wurde nie veröffentlicht.

## E60 Tauri 2 statt Electron, Hauptprozess in Rust

Ersetzt E9 und den Teil von E42 zur Hülle. Die App läuft jetzt mit Tauri 2 (2.12) und WebView2 statt Electron. Der frühere Hauptprozess (`src/main/*.js`, rund 9’700 Zeilen Node.js) ist vollständig nach Rust portiert: die Logik ohne Fenster in den Crate `ask-core` (`src-tauri/core`, ein Modul pro früherer Datei, mit den portierten Unit-Tests), Fenster, Webansichten, Dialoge, Benachrichtigungen und Updates in die Tauri-Hülle (`src-tauri/src`). Node.js gibt es zur Laufzeit nicht mehr. Die Oberfläche (React, Vite) bleibt unverändert; `window.ask` kommt aus `src/renderer/src/bridge.js` statt aus dem Preload und ruft den einen Befehl `ipc(channel, args)` mit denselben Kanälen wie früher auf.

Wie die Gründe aus E9 und E42 gelöst sind:
- **Mehrere Webansichten in einem Fenster** (Oberfläche, ASK-Anmeldung, Browser der App): mit dem Tauri-Feature `unstable` (multiwebview). Jede Ansicht hat einen eigenen Datenordner unter `%LOCALAPPDATA%\ASK-Desktop\webview\` statt der Partitionen `persist:ask` und `persist:ask-browser`. Das Feature heisst «unstable», weil sich die Schnittstelle noch ändern kann; die Fassung ist in `Cargo.lock` fest.
- **Token lesen, Bildschirmfotos, Klicks und Tasten im Browser-Bereich, PDF zeichnen:** über das DevTools-Protokoll von WebView2 (`CallDevToolsProtocolMethod`: `Runtime.evaluate`, `Page.captureScreenshot`, `Input.dispatch*`), ohne offenen Debug-Port (`src-tauri/src/cdp.rs`).
- **Berechtigungen pro Ursprung** (ASK: Zwischenablage, Benachrichtigungen, Mikrofon, Kamera; Browser: keine) über das Ereignis `PermissionRequested` von WebView2. «Local Network Access» kennt WebView2 nicht als eigene Berechtigung. Header von WebSocket-Verbindungen muss die App nicht mehr ändern (E19).
- **Nur die eigene Oberfläche darf den Hauptprozess aufrufen:** Der Befehl `ipc` ist nur mit der Berechtigung `allow-ipc` erreichbar, und die hat nur die Webansicht «ui» (`src-tauri/capabilities/ui.json`).

Übergang für installierte Apps: Der Release-Workflow legt neben den Tauri-Updates (`latest.json`, `beta.json` im Release «updater» von ASK-Releases, signiert mit `TAURI_SIGNING_PRIVATE_KEY`) weiterhin ein `latest.yml` für electron-updater in jedes Release. Die letzte Electron-Fassung (0.3.x) findet so den neuen Installer und startet ihn wie jedes Update. Der Installer entfernt zuerst die Electron-App (`src-tauri/windows/hooks.nsh`, deren Deinstallation mit `--updated`, damit das entpackte Python bleibt). Einstellungen, Gedächtnis und Skills liegen wie bisher in `%APPDATA%\ASK`, Chats in den Projektordnern; das GitHub-Token liest die App einmal im Format von Electron (`safeStorage`, Schlüssel aus «Local State») und speichert es danach direkt mit DPAPI (`src-tauri/core/src/secrets.rs`). Die Anmeldung bei ASK und im Browser der App geht verloren (andere Datenordner): Man meldet sich einmal neu an. Installiert wird neu nach `%LOCALAPPDATA%\ASK` statt `%LOCALAPPDATA%\Programs\ask-desktop`.

Übernahme von E57 bis E59 (entstanden parallel in der Electron-Fassung, 0.3.7 bis 0.3.9):
- **Anmelden ohne die ASK-Seite (E57)** wie dort: Fenster «Bei ASK anmelden» mit demselben Datenordner wie die ASK-Seite (`src-tauri/src/askview.rs`, Token alle 1,5 Sekunden gelesen, `AskSession::watch_login`), Token aus dem Browser einfügen (`ask:use-token`, verschlüsselt mit DPAPI als `askToken`), Meldung «nicht erreichbar» mit Adresse und Proxy (`web::proxy_for`: Umgebung und Internetoptionen von Windows statt `session.resolveProxy`). WebView2 meldet «Name nicht gefunden» als eigenen Fehler; die Hülle gibt ihn mit dem Code von Chromium (-105) weiter, damit Oberfläche und askapi gleich bleiben.
- **Ausweich-DNS (E57) nur für die Anfragen der App.** Electron stellte mit `app.configureHostResolver` die ganze App auf DNS über HTTPS um, auch die ASK-Seite. WebView2 lässt das zur Laufzeit nicht zu. Hier fragt die App für ihre eigenen Anfragen an ASK (Anmeldung prüfen, Modelle, Chats) nach einem Namensfehler zuerst Quad9 über DNS-over-HTTPS (RFC 8484, `src-tauri/core/src/doh.rs`, ohne zusätzliches Crate) und bei einem Fehler wieder Windows, nur für den Namen der Adresse der Schule, gemerkt wie dort mit `secureDnsFor`. Die ASK-Seite selbst und das Anmeldefenster benutzen weiter das DNS von Windows; lädt sie deshalb nicht, geht die Anmeldung über «Im Browser anmelden …». Ob Quad9 auf dem betroffenen Laptop hilft, ist wie in E57 nur dort prüfbar.
- **Adresse der Schule (E58)** gleich: `askapi::effective_ask_url`, angewendet beim Laden der Einstellungen; `secureDns` aus 0.3.7 wird gelöscht.
- **Fortschrittsfenster (E59)** entfiel zunächst (0.3.11-beta.1 zeigte den Assistenten von NSIS mit Seiten); seit E64 wieder wie in der Electron-Fassung.

Weiteres: Benachrichtigungen mit Klick über `tauri-winrt-notification`; das Kontextmenü in ASK und im Browser ist das von WebView2 (mit Rechtschreibprüfung), nicht mehr ein eigenes; Ctrl +/-/0, Ctrl+R und die Entwicklerwerkzeuge (Ctrl+Shift+I für ASK, Ctrl+Shift+J für die App) gehen über ein kleines Skript in der Oberfläche. Grösse: Installer ohne Chromium rund 85 MB kleiner; das mitgelieferte Python (rund 290 MB) bleibt der grösste Teil. Die End-to-End-Tests (`tests/e2e`) steuerten Electron direkt und sind noch nicht auf Tauri umgestellt; bis dahin gilt die Prüfliste im Testprotokoll von Hand.

## E61 Terminal-Server in Rust, Python nur noch für das Modell

Das mitgelieferte Python hatte zwei Aufgaben: den lokalen Terminal-Server (open-terminal 0.14.2 mit FastAPI, uvicorn, pydantic und dem Jupyter-Paketstapel, dazu der Starter `python/ask_terminal`) und die Werkzeugkiste des Modells (pandas, matplotlib, python-docx, openpyxl, python-pptx, pypdf, reportlab). Der Server läuft jetzt in Rust (Crate `ask-terminal`, `src-tauri/terminal`), gestartet als `ASK.exe --terminal`: dieselbe HTTP-Schnittstelle, die die Werkzeuge schon benutzen (`/health`, `/execute`, `/files/…`), nur auf 127.0.0.1, mit Key, Ordnersperre, Low Integrity und Job-Objekt wie bisher. Den Starter (Ordner als Low kennzeichnen, Token absenken, Job-Objekt, Key über stdin) macht die App selbst (`terminal.rs`). Notebooks (E12), WebSockets und die übrigen Schnittstellen von open-terminal braucht die App nicht und gibt es nicht mehr. Neu prüft der Server zusätzlich den `Host`-Header (Schutz vor DNS-Rebinding) und nimmt nur Verbindungen von 127.0.0.1 an. `read_file` liest Dokumente wie bisher als Text (Word mit Inhaltssteuerelementen, Kopf- und Fusszeilen; Excel, PowerPoint, RTF, OpenDocument, E-Mail, alte .xls), in reinem Rust. PDF liest jetzt `lopdf` statt pypdf: Bei ungewöhnlichen Schriften kann der Text schlechter sein, und eine Datei, an der der Leser scheitert, gibt eine Fehlermeldung statt den Server zu beenden.

Python bleibt für die Skripte des Modells, ohne die Pakete, die nur der Server brauchte (`python/requirements.txt`). Weil das Terminal kein Python mehr braucht, wartet der Start nicht mehr auf das Entpacken (E39): Die installierte App entpackt Python im Hintergrund, und nur ein Befehl oder Server mit Python (`python`, `py`, `pip`, `*.py`) wartet darauf und zeigt den Fortschritt im Chat. Ein neues Python-Paket hat eine neue Fassung (andere `requirements.txt`) und wird nach dem Update einmal neu entpackt.

## E62 Denkaufwand mit drei Stufen und neuem Regler

ASK kennt für `reasoning_effort` nur low, medium und xhigh. «Hoch» schickte high, das ASK ablehnte; die App wich danach auf xhigh aus, sodass Hoch und Maximal gleich wirkten und jedes Modell einmal pro Sitzung eine abgelehnte Anfrage kostete. Der Regler hat darum drei Stufen: Tief (low), Mittel (medium), Maximal (xhigh, dazu die Denk-Schalter für Qwen über vLLM und Ollama), daneben den Schalter «Automatisch». Ein gespeichertes «hoch» gilt als Maximal.

«Automatisch» schickte früher nichts; dann galt die Voreinstellung von ASK für das Modell (bei mindestens einem Modell xhigh), das Modell wählte also nicht pro Frage. Jetzt beginnt jeder Auftrag bei Mittel, und das Modell bekommt das Werkzeug `denkaufwand` (tief, mittel, maximal, mit Grund). Die Wahl gilt ab der nächsten Anfrage bis zum Ende des Auftrags, auch für Hilfsagenten; im Chat steht eine Zeile «Denkaufwand(maximal: …)», das Eingabefeld zeigt «Auto · Maximal». Ist eine Stufe fest eingestellt, fehlt das Werkzeug. Kennt ein anderer Server xhigh nicht und nennt die erlaubten Stufen, nimmt `nearest_effort` die nächste (meist high).

Gestaltung: Der weisse Knopf mit einer Glühbirne sitzt in der Spur und schiebt die Füllung (TF Blau bis CD Orange) vor sich her; die Birne bekommt mit jeder Stufe mehr Strahlen und ersetzt auch im Eingabefeld den Stern. Klicken gleitet zur Stufe, Ziehen folgt stufenlos und rastet beim Loslassen ein. Bei Maximal wird die Spur in gleicher Grösse zu einem Pixel-Banner (Pixel gehen von links nach rechts an, Lichtwellen, leuchtende Pixel aus der Birne), angelehnt an «Ultracode» in den Claude-Apps, aber in den Farben von ASK und ohne Figur. Bei reduzierter Bewegung (Windows: Animationen aus) steht das Banner still.

## E63 Download-Seite statt direktem Link

Bisher bekamen die Lernenden einen Link, der `ASK-Setup.exe` sofort herunterlud. Ohne Erklärung, was danach kommt, blieben viele an der Warnung von SmartScreen hängen, und sie sahen nicht, welche Version sie bekamen. Neu gibt es eine kleine Seite unter https://kiyeager.github.io/ASK-Releases/: Knopf für `ASK-Setup.exe` mit Grösse, Version und Datum, darunter `ASK.exe` ohne Installation, vier Schritte mit einer schematischen Darstellung der Warnung («Weitere Informationen», «Trotzdem ausführen») und die Neuerungen der Version. Der Download startet erst beim Klick; ausserhalb von Windows weist die Seite darauf hin, dass ASK nur auf Windows läuft. Aussehen wie die App (TF Blau, TF-Zeichen, Hell und Dunkel).

Ort: GitHub Pages von ASK-Releases (Branch `main`, Ordner `/docs`). Das Repository ist schon öffentlich und kostet nichts; der Code in ASK-App bleibt privat.

Die Seite ist fest geschrieben und fragt nie selbst bei GitHub nach. Eine Klasse im Schulnetz teilt sich eine IP-Adresse, und die GitHub-API erlaubt ohne Anmeldung nur 60 Anfragen pro Stunde. Stattdessen baut `scripts/download-page.js` die Seite aus dem neuesten normalen Release (`gh release view`, also ohne Beta-Versionen und ohne das Release «updater»), der Workflow «Download-Seite» legt sie mit dem Token `RELEASES_TOKEN` über die Contents-API als `docs/index.html` in ASK-Releases ab. `release.yml` ruft ihn nach jeder normalen Version auf; von Hand geht es mit «Run workflow». Ist der Inhalt gleich, macht er keinen Commit. Die Links zeigen auf die Dateien genau der angezeigten Version (`releases/download/v<Version>/ASK-Setup.exe`), damit Seite und Datei immer zusammenpassen. Der feste Link `releases/latest/download/ASK-Setup.exe` gilt weiter.

**Nachtrag (E130):** Die Download-Seite und ihr Workflow sind entfernt; ASK kommt über das Unternehmensportal.

## E64 Installer wieder ohne Seiten, mit dem kleinen Fortschrittsfenster

Der Installer von Tauri ist ein Assistent mit Seiten (Willkommen, Ordner, Startmenü, Fortschritt mit «Details anzeigen», Fertig). 0.3.11-beta.1 zeigte ihn so auch beim Update von der Electron-Fassung, mit der Zeile «Wird gestartet: …Uninstall ASK.exe». Lernende kannten den Installer ohne Seiten (electron-builder `oneClick`) mit dem kleinen Fenster aus E59.

Jetzt wieder so: eigene Vorlage `src-tauri/windows/installer.nsi` (Kopie der Vorlage von tauri-bundler 2.10.6, Änderungen mit «ASK:» markiert, `bundle.windows.nsis.template`). Sie startet immer wie mit `/P` (keine Seiten, Desktop-Verknüpfung, Fenster schliesst sich selbst), zeigt vor allen Abschnitten das Fenster des Plugins SpiderBanner, gestaltet wie in E59 (`askStyleBanner` in `hooks.nsh`: Titel «ASK wird installiert» bzw. «ASK wird aktualisiert», zweite Zeile, flacher Balken in ASK-Farbe), und startet ASK danach. «Aktualisiert» gilt bei `/UPDATE` (Tauri-Updater), `--updated` (Electron-Fassung) oder wenn ASK schon installiert ist. Mit `/S` bleibt alles still wie bisher.

Das Plugin kommt wie bei electron-builder aus `nsis-resources-3.4.1` (electron-builder-binaries) mit derselben Prüfsumme; `scripts/nsis-plugins.js` lädt es beim Bauen nach `src-tauri/windows/plugins/` (nicht im Repository). Fehlt es, baut der Installer trotzdem, dann mit der Fortschrittsseite von NSIS.

Geprüft mit dem Workflow «Installer-Vorschau»: baut den Installer, installiert ASK auf einem Windows-Runner neu und als Update und nimmt dabei Bildschirmfotos auf (Artefakt «installer-bilder»). Er läuft nur auf Wunsch (Label «installer-vorschau» oder «Run workflow»).

Nicht gewählt: Fenster von NSIS nur umgestalten (Knöpfe und Details ausblenden; bleibt das grosse Fenster); eigene Seite mit nsDialogs (Fortschritt müsste selbst nachgebildet werden); Updates ganz ohne Fenster (Lernende sehen dann nicht, dass etwas passiert).

## E65 «Neu in ASK» nach jedem Update

Nach jedem Update zeigt die App einmal eine Karte «Neu in ASK <Version>» mit dem Release-Text dieser Version (dem Text aus dem PR, Zeile «Release-Text: …», wie im Update-Dialog). «Alles klar» merkt sich die Version (`lastVersion` in den Einstellungen). Eine frische Installation merkt sich die Version gleich und zeigt die Karte nicht; die Einführung (E49) hat Vorrang. Wer von der Electron-Fassung kommt (noch keine `lastVersion`, Hinweis schon bestätigt), sieht sie.

Der Text kommt beim Bauen in die App: Der Release-Workflow liest ihn vor dem Bauen aus dem Tag (Schritt «Release-Text», `ASK_NOTES_FILE`), `scripts/dist.js` legt ihn als `neu.json` zu den Ressourcen. Fehlt er (Build von Hand), steht «ASK ist jetzt auf Version …».

**Nachtrag (E130):** Der Text kommt aus `resources/neu.json` (`npm run neue-version`) statt aus dem Release-Text. Profil und Hilfe zeigen ihn jederzeit in der App statt der Seite der Releases auf GitHub.

## E66 Vorlagen der TF Bern aus C:\Vorlagen

Auf den Laptops der Schule liegen alle Vorlagen der TF Bern in `C:\Vorlagen`, für Lernende nur zum Lesen. Gibt es den Ordner, darf das Terminal dort auflisten, lesen und suchen (`list_files`, `find_files`, `read_file`, `search_text`), schreiben weiterhin nur im Arbeitsordner (`FileApi::with_read_only`, Einstellung `read_only` des Terminal-Servers). Der Systemprompt nennt den Ordner, die Vorlagen darin (bis 80 Dateien, Office und PDF, drei Ebenen tief) und wie man eine .dotx/.xltx/.potx für python-docx, openpyxl und python-pptx in eine normale Datei kopiert. Befehle, die nur `C:\Vorlagen` nennen (etwa eine Vorlage kopieren), gelten bei den Rückfragen nicht als «ausserhalb des Ordners». Mit `@` im Eingabefeld erscheinen passende Vorlagen neben den Dateien des Projekts (Kennzeichen «Vorlage»; «@vorl» zeigt alle); das Modell bekommt dazu den Hinweis, die Vorlage zu kopieren und in der Kopie zu arbeiten. Ohne den Ordner ändert sich nichts.

## E67 Schnellere CI und Releases

Gemessen an PR #21: Die CI unter Windows brauchte rund 9 Minuten (davon 3,5 Minuten Release-Build), der Release nach dem Merge rund 16 Minuten (davon 6 Minuten dieselben Tests wie in der CI und 8 Minuten Installer, weil der Rust-Zwischenspeicher eines Releases im Bereich des PRs liegt und für den nächsten Release nicht gefunden wurde).

Jetzt:
- Tests und Clippy ohne Debug-Infos (`CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_TEST_DEBUG=0`); unter Windows sind die PDB-Dateien teuer.
- Der Release-Build in der CI läuft nur noch auf `main` (nach dem Merge). In PRs prüfen Tests und Clippy das Kompilieren.
- Ein gemeinsamer Rust-Zwischenspeicher unter Windows (`shared-key: windows`): Die CI auf `main` füllt ihn mit Debug- und Release-Build, Release-Workflow und Installer-Vorschau lesen ihn nur. Die Umgebungsvariablen oben stehen darum in allen drei Workflows gleich, sonst passt der Schlüssel nicht.
- Der Release nach einem Merge lässt «Lint und Tests» aus; die CI hat sie im PR bestanden (Pflicht vor dem Merge). Ein Tag von Hand prüft weiterhin.
- Die Installer-Vorschau (E64) läuft nur auf Wunsch: von Hand oder mit dem Label «installer-vorschau» am PR. Sie ist kein Pflicht-Check.

Nicht geändert: `lto = true` und `codegen-units = 1` im Release-Profil (kleinere EXE); «thin» LTO wäre beim Bauen schneller, die EXE etwas grösser.

## E68 Python nach einem Update früher bereit

Python wird nur entpackt, wenn sich seine Fassung ändert (E39; die Fassung hängt nur an `build-python.ps1` und `requirements.txt`). Nach so einem Update, etwa dem Wechsel auf Tauri mit dem schlankeren Python aus E61, beginnt das Entpacken jetzt als Erstes beim Start, nicht erst nach dem Laden von Projekt und Updates, und unten links steht «Python wird eingerichtet … 40 %» (Zustand `python`). Nur Befehle mit Python warten darauf.

## E69 Hilfe bei Fehlern

Fehler im Chat und in den Fenstern «ASK» und «Terminal» zeigen unter der Meldung, was sie in einfachen Worten bedeutet, und zwei, drei Schritte (`src/renderer/src/lib/errorHelp.mjs`: abgelaufene Anmeldung, keine Verbindung, zu viele Anfragen, Chat zu lang, Problem bei ASK, Terminal). «Details kopieren» legt Version, Zeit, ASK-Adresse, Anmelde- und Terminalzustand, Modell, Windows-Version und die Meldung (beim Terminal auch seine Meldungen) in die Zwischenablage, für die Lehrperson.

## E70 Mitgelieferte Skills

Elf Skills kommen mit der App (`resources/standard-skills/<name>/SKILL.md`): skill-erstellen, mod-erstellen, code-erklaeren, lernjournal, quellen-pruefen, fehler-suchen, tests-schreiben, code-review, commit-nachricht, webseite-gestalten, praesentation-planen. Sie gelten wie eigene Skills (E51: Name und Beschreibung im Systemprompt, `skill_lesen`, Aufruf mit `/name`), lassen sich aber nur lesen und einzeln ausschalten (Einstellung `skillsOff`). Ein eigener Skill mit gleichem Namen ersetzt den mitgelieferten; «Als eigenen Skill kopieren» ist der Weg, einen anzupassen. Die Höchstzahl von 100 zählt nur eigene.

## E71 Kataloge und «Von Link hinzufügen»

Skills und Mods lassen sich aus öffentlichen GitHub-Repositories holen (`src-tauri/core/src/catalog.rs`). Ein Katalog ist ein ganzes Repository; darin zählt jeder Ordner mit `SKILL.md` (Skill) oder `mod.json` (Mod). Mitgeliefert sind `KIYeager/ASK-Erweiterungen` (das Repository der Schule mit Skills, Mods, der Anleitung für andere KI und einer Prüfung jedes Pull Requests, `scripts/pruefen.mjs`; früher als `katalog/` in diesem Repository) und `anthropics/skills` (Englisch; nur die Skills unter Apache 2.0 sind frei, die Dokument-Skills von Anthropic sind nur einsehbar, darum nicht mitgeliefert). Eigene Kataloge (`owner/repo`) kommen in die Einstellung `kataloge`, die festen in `app-config.json` («kataloge»).

Gelesen wird ohne Anmeldung: einmal `repos/{o}/{r}` (Standard-Branch) und `git/trees/{branch}?recursive=1`, 10 Minuten zwischengespeichert (GitHub erlaubt ohne Anmeldung 60 Abfragen pro Stunde), dann die Dateien über raw.githubusercontent.com. Ein Skill bringt nur seine `SKILL.md` mit (Skripte daneben nicht), am Ende mit der Quelle als Kommentar. «Von Link hinzufügen» nimmt `owner/repo`, einen Link auf das Repository, auf einen Ordner (`…/tree/main/…`) oder eine Datei (`…/blob/…/SKILL.md`). Liegt dort genau ein Eintrag, wird er hinzugefügt, sonst zeigt die App die Auswahl.

**Nachtrag (E121):** Kataloge und «Von Link hinzufügen» gelten nur noch für Skills. Ordner mit `mod.json` zeigt ASK nicht mehr; ein Link auf einen Mod ergibt eine klare Meldung.

## E72 Mods

Mods passen ASK an: Aussehen (CSS), Code in der Oberfläche (JavaScript), eigene `/Befehle` mit Vorlage, Zusatzanweisungen an das Modell und Regeln, vor welchen Schritten ASK fragt (`nachfragen`: loeschen, schreiben, befehle, web). Ein Mod ist ein Ordner `%APPDATA%\ASK\mods\<id>\` mit `mod.json` (`src-tauri/core/src/mods.rs`); erlaubt sind nur Text-, Bild-, Ton- und Schriftdateien, höchstens 60 Dateien und 3 MB. Herkunft: selbst (Ordner importieren), von ASK erstellt (Werkzeug `mod_erstellen`, mit Rückfrage; Anleitung im Skill `mod-erstellen`), Beispiele (`resources/mods-beispiele`: neon, robo-helfer, pomodoro, vokabeln) oder ein Katalog (E71).

Code eines Mods läuft auf Wunsch der Person mit vollem Zugriff auf die Oberfläche (Entscheid des Auftraggebers: «full access to UI but no way to change security stuff»). Die Oberfläche lädt CSS und Code über das Protokoll `askmod` (CSP: `script-src`, `style-src`, `img-src`, `font-src`). Weil das ein anderer Ursprung ist als die Oberfläche, gibt `askmod` seine Dateien per CORS frei (`Access-Control-Allow-Origin`), aber nur für die eigene Oberfläche (`tauri://localhost`, `http://tauri.localhost`, in der Entwicklung der Vite-Server), nicht `*`; sonst lädt der Browser keine eigenen Schriften (`@font-face` mit `url()`) aus dem Mod-Ordner; der Code bekommt die Schnittstelle `ASK` (`src/renderer/src/lib/mods.js`: Ereignisse, Eingabefeld, senden, Chat lesen, Meldungen, Befehle, Bereiche in der Seitenleiste, Knöpfe in der Kopfzeile, eigene Dateien und Ablage). Ins Internet kommt er nicht (CSP `connect-src`).

Schutz, weil Code in der Oberfläche dort jeden Knopf drücken könnte:
- Neu und geändert ist ein Mod aus. Einschalten geht nur nach einer Vorschau aller Dateien; bei Code mit dem Häkchen «Ich habe den Code angesehen». Beim Einschalten merkt die App einen SHA-256-Fingerabdruck aller Dateien. Ändert sich danach etwas (auch von aussen, z. B. durch einen Befehl des Modells), liefert `askmod` nichts mehr, bis die Person ihn erneut einschaltet.
- Solange Code eines Mods in der geladenen Oberfläche läuft (oder eingeschaltet ist), kommen alle heiklen Bestätigungen als Dialog von Windows, den Code nicht bedienen kann: Rückfragen im Chat erlauben, Modus «Auto», Stufe der Rückfragen, Prüfmodell, ASK-Adresse und Token, GitHub-Token, Server starten, Skills speichern oder einschalten, Gedächtnis-Einträge, Mods einschalten, Kataloge und Installationen, dazu jede Rückfrage des Hauptprozesses (`confirm`, z. B. Löschen, Dateien öffnen, GitHub hochladen). Nur Hinweise zu Updates bleiben in der Oberfläche (`App::secure`, `guard_text`).
- Ausschalten: Die Hülle lädt die Oberfläche selbst neu (sonst liefe der Code weiter). Bis zum Neuladen gilt der Code als aktiv. Ctrl+Shift+M schaltet alle Mods aus und lädt neu; das Tastenkürzel hört die App vor jedem Mod.
- Regeln eines Mods machen ASK nur strenger, Anweisungen stehen im Systemprompt unter «Mods» mit dem Satz, dass sie nie gegen Sicherheit und Rückfragen gelten.

Grenzen: Code eines Mods sieht Chats und kann im Namen der Person Aufträge schicken; Ergebnisse von Befehlen prüfen weiter die Rückfragen und im Modus «Auto» der Prüfer. Ein Link, den der Code öffnet (`link:open`), geht an den Browser.

**Entfernt mit E121.** Mods gibt es in ASK nicht mehr.

## E73 Fenster ohne Rahmen, Profilmenü, neue Einstellungen

Die Titelleiste von Windows ist weg: Kopfzeile der Oberfläche mit Projekten-Knopf, Logo, Tabs, Seitenleisten-Knopf und den Knöpfen Minimieren, Maximieren, Schliessen (`win:*` in `ipc.rs`). Leere Stellen der Kopfzeile ziehen das Fenster, Doppelklick maximiert. Tauri legt die Ränder zum Ändern der Grösse nur an, wenn der Rahmen nach dem Anlegen der Webansichten abgeschaltet wird (`set_decorations(false)` in `views.rs`), darum geschieht es dort.

Das Profil unten links ist ein Knopf mit Menü wie in Claude: Name und ASK-Adresse, Einstellungen (Ctrl+,), Nutzung, Skills, Mods, Gedächtnis, GitHub, Hilfe (seit E79 ein eigenes Fenster), Tastenkombinationen, Neu in ASK (Releases), Nach Updates suchen, Beta-Versionen, Abmelden. Die Einstellungen sind ein grosses Fenster mit Suche und Bereichen links (Konto, Nutzung · Darstellung, Chat, Modelle, Gedächtnis, Benachrichtigungen · Skills, Mods, GitHub · Über ASK); Ein/Aus sind Schalter. Dialoge, die aus den Einstellungen kommen, kehren in denselben Bereich zurück.

## E74 Titel von ASK, Regler für den Denkaufwand, Bilder im Chat

- Der Titel eines Chats ist zuerst die Eingabe (vorläufig, `titleAuto`). Nach der ersten Antwort schreibt ASK im Hintergrund einen kurzen Titel (2 bis 6 Wörter, Modell der Hilfsagenten, sonst des Chats, höchstens 45 s). Wer den Chat selbst umbenennt, behält seinen Titel. In Tests aus (`AgentOptions::auto_title`).
- Regler für den Denkaufwand: Beim Ziehen zurück auf die Ausgangsstufe blieb die Zwischenstufe stehen (die Funktion vom Drücken verglich mit der alten Stufe). Jetzt zählt die zuletzt gesendete Stufe, und beim Loslassen rastet der Regler dort ein.
- Bilder im Chat (z. B. von `bild_erstellen`) laden bei Fehlern länger nach und zuletzt direkt vom Hauptprozess als `data:`-Adresse (`file:data`), falls das Protokoll askfile sie nicht liefert.

## E75 ASK schaut sich Mods an und testet sie, Anleitung für andere KI

- **Ansehen:** Das Modell hat `mod_liste` (alle Mods mit Zustand und Teilen, dazu nicht hinzugefügte Beispiele) und `mod_lesen` (mod.json und Textdateien, höchstens 30’000 Zeichen auf einmal, oder eine Datei). Beide sind auch im Planmodus erlaubt. `mod_erstellen` ändert einen vorhandenen Mod mit `id` und nur den geänderten Dateien; ein leerer Inhalt löscht eine Datei. Die Rückfrage nennt, was neu, geändert und gelöscht ist.
- **Testen:** `mod_testen` lädt einen Mod, auch einen ausgeschalteten, in einer unsichtbaren Testansicht der eigenen Oberfläche (`index.html?modtest=…`, Beispieldaten der Attrappe `dev/mockApi.js`, nicht der Hauptprozess). Aktionen vor dem Bild: Ereignis auslösen, Element anklicken, Bereich des Mods öffnen, Text eintippen, Beispielauftrag senden, warten (höchstens 12; kein freies JavaScript). Ergebnis: Bildschirmfoto für das Modell (wie `view_file`) und ein Bericht: CSS und Code geladen, Fehler aus der Konsole mit Datei und Zeile (`crossorigin` und CORS-Header bei `askmod`), Zahl der Elemente mit der Kennung als Klasse, Bereiche, Knöpfe, Befehle. Der Skill `mod-erstellen` verlangt den Test vor «fertig».
- **Warum ohne Einschalten sicher:** Das Testfenster (`modtest-*`) hat keine Berechtigungen (capabilities gelten nur für «ui»), eigenen leeren Speicher (incognito), darf nur die eigene Oberfläche laden (keine Navigation ins Internet), und die CSP sperrt Netz und `eval` wie im Hauptfenster. Dateien ausgeschalteter Mods liefert `askmod` nur unter `test/` und nur an Fenster mit dieser Kennung, mit dem aktuellen Fingerabdruck.
- **Anleitung für andere KI:** `resources/mod-anleitung/SKILL.md` (Agent Skill `ask-mods`): Format, CSS-Variablen, Schnittstelle `ASK`, Ereignisse, Grenzen, Beispiele, Checkliste und wie der Mod in ASK kommt (Ordner importieren oder Link). In den Einstellungen unter Mods: «Kopieren» (in einen Chat mit Claude, ChatGPT …) und «Speichern …» (als SKILL.md für Claude). Dieselbe Datei liegt im Katalog unter `.claude/skills/ask-mods/`, dazu `AGENTS.md` und `CLAUDE.md`. Ein Test prüft, dass die Anleitung jede Funktion von `ASK`, jedes Ereignis und jeden gesperrten Befehlsnamen nennt.
- Gesperrte Befehlsnamen für Skills und Mods jetzt auch `mods`, `plan`, `auto`, `nachfragen`, `nutzung` (Befehle der App).

**Entfernt mit E121** (Werkzeuge `mod_*`, Testansicht, Anleitung für andere KI).

## E76 ASK sucht in Katalogen, benutzt Skills von selbst, Katalog übersichtlicher

- **Suchen und hinzufügen:** Werkzeuge `katalog_suchen` (alle Kataloge oder ein genanntes Repository, Suchwörter, Art; höchstens 30 Treffer, «schon hinzugefügt» markiert; im Planmodus erlaubt) und `katalog_hinzufuegen` (Repository, Art, Pfad). Das Modell fügt nie ohne Rückfrage hinzu: Die Person sieht Beschreibung und Anfang der Anleitung bzw. die Dateien des Mods und bestätigt (bei laufendem Mod-Code im Dialog von Windows, E72). Ein Mod ist danach aus. Laden, Prüfen und Speichern teilen sich Oberfläche und Modell (`catalog::prepare`, `catalog::install`); in der Oberfläche fragt die App nur vor dem Ersetzen, weil der Klick schon die Zustimmung ist.
- **Skills von selbst:** Der Systemprompt verlangt, bei jedem Auftrag zu prüfen, ob ein Skill passt, ihn dann mit `skill_lesen` zu lesen und kurz zu sagen, welcher benutzt wird, auch ohne `/name`. Die Liste im Prompt darf jetzt 3’200 Zeichen lang sein, damit die mitgelieferten Skills und eigene Platz haben (Test: alle mitgelieferten stehen ungekürzt darin). Im Chat heisst der Schritt «Skill benutzt».
- **Katalog in den Einstellungen:** Mods und Skills haben eigene Farben (Mods orange, Skills im Blau der App), eigene Symbole, getrennte Abschnitte mit Erklärung und einen Umschalter «Skills / Mods / Alle»; Skills stehen als `/name`.
- **Mods einschalten durch ASK:** Werkzeug `mod_einschalten` (`id`, `an`). Einschalten nur nach einer Rückfrage mit Beschreibung und Teilen des Mods; bei Code mit deutlicher Warnung, roter Bestätigung und Fokus auf «Nein», bei schon laufendem Mod-Code als Dialog von Windows (E72). Ausschalten ohne Rückfrage, weil es nur sicherer macht. Danach `mods:changed`; die Oberfläche lädt neu, aber erst nach dem laufenden Auftrag (sonst risse das Neuladen die Antwort ab). Der Fingerabdruck beim Einschalten gilt wie beim Klick in den Einstellungen.

**Nachtrag (E121):** `katalog_suchen` und `katalog_hinzufuegen` finden und holen nur noch Skills.

## E77 ASK kennt die App

(Seit E114 darf ASK eine feste Liste von Einstellungen ändern, jedes Mal nach Bestätigung.)

ASK soll Fragen zur App selbst beantworten («Wo stelle ich Dunkel ein?», «Wie schalte ich einen Mod aus?»). Dafür gibt es zwei Teile:
- Der mitgelieferte Skill `ask-hilfe` (`resources/standard-skills/ask-hilfe/SKILL.md`) ist die Bedienungsanleitung für das Modell: Aufbau des Fensters, alle Bereiche und Zeilen der Einstellungen, Profilmenü, Modi, Befehle, Tastenkürzel, Projekte, Skills, Mods, Updates und häufige Probleme, mit genauen Klickwegen. Weil ASK passende Skills von selbst liest (E76), schlägt es dort nach. Wer die Oberfläche ändert, passt den Skill mit an.
- Im Systemprompt steht unter «Über die App» die Version und wie ASK gerade eingestellt ist (Farbschema, Modus, Modell, Denkaufwand, Websuche, Gedächtnis, frühere Chats, Beta, eingeschaltete Mods), dazu der Hinweis, Einstellungen nicht selbst zu ändern, sondern den Weg zu nennen.
- **Chat-Titel (Nachtrag zu E74):** Ein Titel, der eine Frage ist oder mehr als 8 Wörter hat, wird verworfen (das Titel-Modell hatte bei einem knappen Auftrag die Rückfrage von ASK übernommen, z. B. «Für welche App genau? …»). Der Prompt verlangt den Auftrag der Person, nie eine Frage; als Zusammenhang dienen bis zu drei Eingaben. Passt kein Titel, versucht ASK es nach dem nächsten Auftrag nochmals, höchstens in den ersten drei.
- **Mods, die wirklich wirken (Nachtrag zu E75):** ASK meldete Mods als fertig, die nichts änderten: Sie waren aus, ein geänderter Mod war wieder aus, oder das CSS traf erfundene Klassen. Jetzt enthalten beide Anleitungen (Skill `mod-erstellen` und `ask-mods`) eine Karte der Oberfläche mit den echten Selektoren; ein Test prüft, dass beide gleich sind und jede Klasse existiert. `mod_testen` meldet CSS-Regeln ohne Treffer (Zustände wie `:hover` zählen als Treffer der Grundform), geänderte Variablen und den Fall «ändert sichtbar nichts». `mod_erstellen` sagt, wenn ein eingeschalteter Mod durch die Änderung aus ist, und verlangt den Test vor «fertig». Der Skill sagt: nie «fertig» ohne Beweis.
- **Einstellungen bleiben offen:** Ein- und Ausschalten laden die Oberfläche neu. Vorher merkt sie sich in `sessionStorage` den Dialog (Einstellungen → Mods) und öffnet ihn nach dem Neuladen wieder, aber nur innerhalb von 20 Sekunden und nur einmal.
- **Keine mitgelieferten Beispiel-Mods mehr:** Der Abschnitt «Beispiele» in Einstellungen → Mods und `resources/mods-beispiele` sind weg; Neon, Robo-Helfer, Pomodoro und Vokabeln liegen im Katalog KIYeager/ASK-Erweiterungen (Kataloge → «Durchsuchen»). Kanal `mods:example` entfernt.

## E78 Chats ohne Projekt, neuer Chat während eines Auftrags, Speicher

**Chats ohne Projekt.** Bisher brauchte jeder Chat ein Projekt, also einen Arbeitsordner; wer nur etwas fragen wollte, musste zuerst einen Ordner anlegen. Jetzt gibt es oben links die Gruppe «Chats» für Chats ohne Projekt.
- **Was ASK dort darf:** antworten, im Web suchen (`web_search`, `web_fetch`), angehängte Dateien lesen (`read_file`) und Bilder ansehen (`view_file`), Bilder erstellen (`bild_erstellen`), frühere Chats lesen, das Gedächtnis benutzen, Skills lesen, fragen. Alles, was Dateien ändert, Befehle ausführt oder nach aussen wirkt (schreiben, Terminal, Server, GitHub, Browser, Hilfsagenten, Skills und Mods anlegen), bekommt das Modell nicht angeboten (`FREE_ALLOWED` in `agent.rs`), und ruft es ein solches Werkzeug trotzdem auf, lehnt die App den Aufruf ab. Den Planmodus gibt es dort nicht. Der Systemprompt sagt dem Modell, dass es die Person für Dateien auf ein Projekt hinweisen soll.
- **Wo sie liegen:** in einem eigenen Ordner in den Daten der App (`%APPDATA%\ASK\chats`, `paths::free_dir`), mit `.ask/chats` und `.ask/anhaenge` wie ein Projekt. Erstellte Bilder liegen ebenfalls dort. Der Ordner steht nicht in der Projektliste, geht nicht durch die Ordnerprüfung (AppData ist für Projekte gesperrt) und hat keine Sicherung für «Rückgängig», weil dort nichts geändert wird. So laufen Chats ohne Projekt durch denselben Weg wie alle anderen (Laufzeit, parallele Chats, Benachrichtigungen, Suche, Nutzung), statt eine zweite Sorte Chat zu sein.
- **Terminal:** Es startet auch dort, weil `read_file` Anhänge darüber liest (Word, PDF). Der Chat wartet aber nicht darauf: Senden geht sofort, und ein Fehler des Terminals blockiert den Chat nicht.
- **Gedächtnis:** In einem Chat ohne Projekt gibt es nur Einträge über die Person, keine für «dieses Projekt».
- **Oberfläche:** «Neuer Chat», `/neu`, Ctrl+N und das «+» bei den Tabs legen den Chat dort an, wo man gerade ist; jede Gruppe hat ihr eigenes «+». Ohne Projekt fehlen der Modus im Eingabefeld, `@Datei`, der Reiter «GitHub», die Server und die Befehle, die ein Projekt brauchen. Der leere Chat sagt in einem Satz, was hier geht, und führt zu «Projekt anlegen».
- **Erster Start:** Der Pflichtdialog «Dein erstes Projekt» entfällt. Nach Hinweis, Adresse und Anmeldung landet man in einem Chat ohne Projekt. Fehlt beim Start der Ordner des letzten Projekts, oder wird das sichtbare Projekt aus der Liste genommen, geht es ebenfalls dort weiter.

**Neuer Chat während eines Auftrags.** Der Kern kann parallele Chats seit E46, die Oberfläche sperrte aber «Neuer Chat», solange der sichtbare Chat arbeitete (Knopf grau, «+», Ctrl+N und `/neu` taten nichts). Die Sperre ist weg. Dabei kamen drei Fehler zum Vorschein, die jetzt behoben sind:
- **Offene Frage nach dem Wechsel:** Wartete ein Chat im Hintergrund auf eine Antwort oder Erlaubnis, zeigte er nach dem Öffnen «nicht beantwortet», und man konnte nur noch stoppen. Der Agent merkt sich die Ereignisse offener Fragen und Rückfragen (`pending_events`), `chat:transcript` liefert sie mit, die Oberfläche spielt sie nach dem Laden ein (`loadChat`).
- **Wartende Nachricht im falschen Chat:** «Arbeitet» und der sichtbare Chat wechselten in der Oberfläche nicht im selben Schritt; eine wartende Folgenachricht konnte so in den Chat gehen, in den man gerade wechselte. Jetzt setzt nur noch `loadTranscript` beides zusammen, und die wartende Nachricht kennt ihren Chat.
- **Entwurf pro Chat:** Text, Anhänge und wartende Nachricht bleiben beim Chat, in dem sie entstanden sind (höchstens 20 Entwürfe; Anhänge einer zurückgenommenen Eingabe gehören ohnehin zu genau einem Chat).
- Die Dauer in der Zeile «Arbeitet» stimmt auch nach dem Wechsel in einen Chat, der schon arbeitet (`started` im Zustand des Chats).

**Speicher und Tempo.**
- Oberfläche: Beim Schreiben einer Antwort zeichnet sie nur noch den laufenden Auftrag neu, nicht den ganzen Chat (`reuseTurns`, stabiler Kontext); in langen Chats wurde das Schreiben sonst immer träger. Vorschaubilder von Anhängen werden freigegeben, die Liste früherer Eingaben ist begrenzt.
- Kern: Der Zwischenspeicher der gelesenen Chats (`history.rs`) ist nach Grösse begrenzt (16 MB) und vergisst gelöschte Chats. Die Ausgabe eines Befehls wird schon während des Wartens begrenzt (300 KB), nicht erst am Ende. Das Protokoll des Terminals zählt auch die Verwaltung pro Zeile (Millionen kurzer Zeilen belegten ein Vielfaches der 50 MB) und vergisst fertige Befehle auch ohne neuen Aufruf. Beendete Server bleiben höchstens acht in der Liste. Sicherungen gibt die App mit der Laufzeit des Projekts frei. Temporäre Dateien der Befehle (`laufzeit\tmp`) werden nach 14 Tagen gelöscht. Das Protokoll `askfile` liest bei Teilanfragen (Videos, PDF) nur noch den verlangten Teil statt jedes Mal die ganze Datei.

**Kleinigkeiten der Oberfläche.** Der Reiter «GitHub» rechts war bei Standardbreite abgeschnitten. Esc in einem Dialog aus den Einstellungen geht dorthin zurück; Esc bei «Neu in ASK» oder in der Einführung stoppt nicht mehr den Auftrag dahinter. Ctrl+N, Ctrl+W und die Tab-Kürzel wirken nicht mehr unsichtbar hinter einem Dialog. `/web` sagt, wenn die Websuche nicht freigegeben ist, statt nichts zu tun. Nach einem Auftrag springt der Fokus nicht mehr aus einem Dialog ins Eingabefeld.

**Skills für Dokumente.** Fünf weitere Skills kommen mit der App (jetzt sechzehn, dazu `ask-hilfe`): `word-dokument`, `powerpoint-folien`, `excel-tabelle`, `dokument-zusammenfassen` und `dokument-verbessern`. Sie beschreiben das Vorgehen (klären, Gliederung zeigen, bauen, prüfen, übergeben) und verweisen für die Technik auf die Anleitungen im Projekt (`.ask/skills/word|excel|powerpoint/SKILL.md`); jeder sagt, was in einem Chat ohne Projekt stattdessen geht. `dokument-zusammenfassen` braucht kein Projekt. `praesentation-planen` verwies auf einen Skill «powerpoint», den `skill_lesen` nicht kennt, und nennt jetzt `powerpoint-folien`. Die Liste der Skills im Systemprompt darf dafür 4600 statt 3200 Zeichen lang sein.

**Kontext zusammenfassen.** Bisher endete ein zu langer Chat mit «Beginne einen neuen Chat», und bei Modellen, die den Anfang still abschneiden, vergass ASK ohne Warnung den Systemprompt und den Auftrag.
- **Einstellung:** Einstellungen → Modelle, «Kontextgrösse» (Standard 250’000 Token, 8’000 bis 2 Mio.) und «Reserve zum Zusammenfassen» (Standard 30’000, höchstens die Hälfte des Fensters). Die App rechnet mit dem eingestellten Fenster, höchstens aber mit dem, was ASK zum Modell meldet oder einmal in einer Fehlermeldung genannt hat (`effective_context`). Der Ring im Eingabefeld zeigt darum jetzt immer Prozent.
- **Wann:** vor einem Auftrag, wenn der Verlauf bis auf die Reserve voll ist; ausserdem, wenn ASK einen Verlauf als zu lang ablehnt und das starke Kürzen der Arbeitsschritte nicht reicht; und auf Befehl mit `/zusammenfassen`.
- **Wie:** Eine eigene Anfrage an das Modell des Chats fasst die älteren Aufträge zusammen (Ziel, Vorgaben, Erledigtes mit Pfaden, Offenes, wichtige Angaben; höchstens 450 Wörter). Die letzten zwei Aufträge bleiben wörtlich (bei einer Ablehnung nur die laufende Eingabe). Die Zusammenfassung hängt als `summaryBefore` an der Eingabe, mit der der erhaltene Teil beginnt: Es wird nichts gelöscht und nichts verschoben, `api_messages` schickt ab dort. Eine spätere Zusammenfassung baut auf der früheren auf.
- **Für die Person:** Sie sieht weiterhin den ganzen Verlauf, mit einem Hinweis an der Stelle. Scheitert das Zusammenfassen, bleibt der Chat, wie er war, und es steht die bisherige Meldung da.
- Nebenbei: Die Abhilfen bei einer abgelehnten Anfrage (kürzen, zusammenfassen, ohne Bilder, Werkzeuge im Text) gelten jetzt auch für den zweiten Versuch im selben Schritt.

**Chat verschieben und exportieren, Suche im Chat.**
- «Verschieben nach» im Menü eines Chats: in ein anderes Projekt oder zu den Chats ohne Projekt (`Agent::move_chat`), mit `.ask/anhaenge`, `skripte` und `arbeit` des Chats. Nicht, solange er arbeitet. Die Verweise auf die Sicherung (`snapshot`, `changes`) fallen weg: «Rückgängig» setzte sonst den neuen Ordner auf einen Stand des alten zurück. Vorschaubilder, deren Datei im alten Ordner bleibt, fallen ebenfalls weg. Einträge des Gedächtnisses zeigen danach auf den neuen Ort. Ist ein Mod mit Code eingeschaltet, braucht es die Bestätigung von Windows.
- «Exportieren …» speichert den Chat als Markdown: Eingaben mit Zeit und Anhängen, Antworten, Arbeitsschritte als kurze Zeilen, Hinweise und Fehler.
- Ctrl+F sucht im sichtbaren Chat (`FindBar.jsx`). Markiert wird mit der CSS Custom Highlight API, die Textstellen färbt, ohne das DOM zu ändern, das React verwaltet. Eingeklappte Arbeitsschritte zählen erst, wenn sie offen sind.

**Weitere Fehler aus der Prüfung vor 0.4.0.** Der Knopf «Mods …» unter Darstellung tat nichts (das Fenster las den Bereich nur beim Öffnen). Ein vorgemerkter Chat gehört jetzt zu seinem Ordner; liess er sich nicht öffnen, blieb der Agent des vorherigen Projekts sichtbar, während Dateien und Terminal schon zum neuen gehörten. Beim Öffnen eines Projekts erschien der angeheftete statt der zuletzt benutzte Chat. Gespeicherte Hinweise und Fehler fehlten nach dem erneuten Öffnen eines Chats. Aufrufe ohne Ergebnis (App während eines Schritts beendet) machten den Chat für ASK ungültig; `api_messages` ergänzt sie. Scheitert das Speichern eines Chats, steht es einmal im Chat. Beenden und Updates warten auch auf ein laufendes «Rückgängig».

**Gedächtnis: Karte statt Netz, Import.** Das Netz mit Kräften (E50) zeigte die Einträge nur als Punkte; beschriftet waren die Schlagworte, und mit dreissig Einträgen war es ein Knäuel, in dem man nichts lesen konnte, ohne über jeden Punkt zu fahren. Jetzt ist es eine Gedankenkarte (`mindmap` in `lib/graph.mjs`): «Du» in der Mitte, ein Ast «Über dich» und einer pro Projekt, auf beide Seiten verteilt, jeder Eintrag als Zeile mit seinem Text (gekürzt auf 40 Zeichen, ganz beim Darüberfahren). Hat «Über dich» mehr als neun Einträge, teilt es sich nach Themen: immer das Schlagwort, das unter den übrigen am häufigsten ist, der Rest steht unter «Weiteres». Schlagworte sind keine Knoten mehr, sondern Filter über der Karte. Die Anordnung ist fest (gleiche Daten, gleiches Bild) und bleibt lesbar: Der Ausschnitt zoomt nie unter 82 %, was nicht hineinpasst, erreicht man durch Ziehen. Einträge sind mit der Tastatur erreichbar.
- **Import:** «Importieren …» im Gedächtnis nimmt eingefügten Text aus einer anderen KI. Das Modell macht daraus Einträge mit Schlagworten (`memory::import_parse`, höchstens 80, nur über die Person); antwortet es nicht brauchbar, wird jede Zeile ein Vorschlag. Heikles und Doppeltes fällt weg. Gespeichert wird erst, was die Person in der Liste der Vorschläge angehakt lässt (Herkunft «Importiert»). Der eingefügte Text gilt als Inhalt, nie als Anweisung; ist ein Mod mit Code eingeschaltet, braucht das Speichern die Bestätigung von Windows.

**Hineinziehen, Bildlaufleisten.** Dateien ins Fenster ziehen tat seit dem Wechsel zu Tauri nichts: Tauri fängt hineingezogene Dateien unter Windows selbst ab, in der Oberfläche kam kein «drop» an (`disable_drag_drop_handler` an der Webansicht der Oberfläche). Ziehen auf den Chat hängt an, auf den Reiter «Dateien» kopiert in den offenen Ordner. Die Bildlaufleisten sind schmal und rund im Stil der App statt der Leisten von Windows mit Pfeilen.

## E79 Fenster «Hilfe»

«Hilfe und Einführung» im Profilmenü öffnete nur die Einführung (E49), also vier Karten, die zeigen, wo was ist. Wer eine konkrete Frage hatte («Wie mache ich das rückgängig?», «Wo ist Dunkel?»), fand in der App selbst keine Antwort, nur im Chat bei ASK (E77). Jetzt heisst der Eintrag «Hilfe» und öffnet ein eigenes Fenster (`Help.jsx`), auch mit F1 und `/hilfe` (der Name war für Skills schon gesperrt).
- **Aufbau wie die Einstellungen:** links Suche, «Übersicht» und sieben Themen, rechts kurze Fragen zum Aufklappen. Gleiche Klassen wie die Einstellungen, damit es sich gleich bedient; bei schmalem Fenster stehen die Themen als Zeile oben statt zu verschwinden.
- **Inhalt:** `lib/helpTopics.mjs`, kurz und in einfachem Deutsch für Lernende, ausgewählt aus dem Skill `ask-hilfe`. Der Skill bleibt die vollständige Anleitung für das Modell; wer die Oberfläche ändert, passt beide an. Ein Test prüft, dass jede Frage eine Antwort hat und Knöpfe auf echte Bereiche zeigen.
- **Vom Lesen zum Ort:** Antworten können einen Knopf haben, der die Stelle öffnet («Darstellung öffnen», «Gedächtnis öffnen» …). Dialoge, die aus der Hilfe kommen, kehren dorthin zurück wie bei den Einstellungen; die Einführung und «Projekt anlegen» schliessen die Hilfe, weil danach in der App gearbeitet wird.
- **Suche:** alle Wörter müssen vorkommen (Frage, Antwort, Titel des Themas oder Stichwörter wie «dark mode»), Gross- und Kleinschreibung und Umlaute egal. Findet sie nichts oder das Falsche, schreibt «ASK fragen: …» den Suchtext ins Eingabefeld; ASK beantwortet ihn mit dem Skill `ask-hilfe`.
- **Übersicht:** Karten «Einführung», «Tastenkombinationen», «ASK fragen» und, wenn vorhanden, «Neu in ASK»; darunter die Themen. Die Einführung bleibt ausserdem unter Einstellungen → Über ASK.

## E80 Interaktive Antworten

Wie «Intelligent UI» bei ChatGPT (Oktober 2026) soll ASK Antworten nicht nur als Text geben, sondern als kleine Oberfläche, wo das mehr hilft: Zahlen als Diagramm, Üben mit Quiz und Karteikarten, Rechnen mit Reglern, Antworten per Klick. Es gibt zwei Wege, beide im normalen Antworttext als Codeblock, damit nichts am Protokoll mit ASK, an der Speicherung der Chats oder am Export ändert:
- **Feste Bausteine (```ask-ui, JSON):** `hinweis`, `schritte`, `vergleich`, `diagramm` (Balken, Linie, Kreis; SVG in den Farben der App), `quiz`, `karteikarten`, `rechner`, `auswahl`, `formular` (`UiBlocks.jsx`, Prüfung in `lib/uiBlocks.mjs`). Es läuft kein Code des Modells; Texte sind reiner Text. Formeln im Rechner rechnet ein eigener kleiner Parser (Zahlen, Namen der Eingaben, + − × ÷ % ^, einige Funktionen), nie `eval`. Fehlerhafte Blöcke erscheinen als Code mit verständlicher Meldung; ein Test prüft alle Beispiele im Skill.
- **Eigenes HTML (```ask-html):** für alles andere (Simulation, kleines Spiel). Die Oberfläche legt das HTML im Kern ab (`uiblocks.rs`, nur im Speicher, höchstens 64 Stück und 200 KB je Stück, Kennung = Fingerabdruck) und zeigt es in einem iframe von `askui://ansicht/<id>` bzw. `http://askui.localhost/ansicht/<id>`. Abschottung doppelt: `sandbox="allow-scripts allow-forms"` ohne `allow-same-origin` (undurchsichtiger Ursprung: kein Zugriff auf die Oberfläche, kein Speicher) und eine eigene CSP der Antwort mit `default-src 'none'` (kein Netz, keine Schriften oder Bilder von aussen, keine Formulare nach aussen). Der Aufruf des Hauptprozesses ist der Oberfläche vorbehalten (Capability `ui`, nur lokal); aus dem iframe gibt es weder `fetch` noch einen gültigen Ursprung dafür. `srcdoc` oder `blob:` gingen nicht: Solche Dokumente erben die CSP der Oberfläche, die Inline-Skripte verbietet.
- **Vorspann** (`resources/ask-ui/vorspann.html`, auch in der Attrappe benutzt): Farben der App als `--ask-…` für Hell und Dunkel, Grundschrift, Höhe an die Oberfläche melden, `window.ask.senden(text)` und `ask.eingeben(text)` per `postMessage`. Die Oberfläche nimmt nur Nachrichten genau dieses iframes an. «Senden» geht nur, wenn der Baustein gerade bedient wurde (er hat den Fokus) und höchstens alle 3 Sekunden; sonst landet der Text im Eingabefeld. So kann Code des Modells nicht von selbst Nachrichten schicken.
- **Zurück in den Chat:** `auswahl` und `formular` senden als neue Nachricht der Person. Arbeitet ASK gerade, kommt der Text ins Eingabefeld. Für Rückfragen, ohne die ASK nicht weiterarbeiten kann, bleibt `frage_stellen`.
- **ASK weiss, wie es geht:** Ist «Interaktive Antworten» an (Einstellungen → Chat, Standard an, `interactiveUi`), steht im Systemprompt ein kurzer Absatz: wann Bausteine helfen, wann Text, und dass vor dem ersten Block der mitgelieferte Skill `interaktive-antworten` zu lesen ist. Der Skill beschreibt jedes Feld mit Beispiel, die Regeln für HTML (kein Internet, Farben, Grösse, `ask.senden` nur auf Klick) und eine Prüfliste. Ausgeschaltet fehlt der Absatz, und Blöcke erscheinen als Code.
- **Während des Schreibens** steht an der Stelle eines noch offenen Blocks «Baut eine interaktive Ansicht …» statt halbem JSON.
- **Hilfe:** Frage «Diagramme, Quiz und Rechner im Chat» unter «Erste Schritte» (E79), Abschnitt im Skill `ask-hilfe`.
- **Nachtrag: fertige Bausteine zuerst, Bausatz für HTML.** In der echten App baute ASK auf «zeig mir, was du kannst» die festen Bausteine in einem HTML-Block mit Reitern nach; das sah nur halb gut aus (Beschriftungen überlappten die Balken, Inhalt klebte am Rand). Jetzt sagen Systemprompt und Skill deutlich: feste Bausteine zuerst, nie in HTML nachbauen, mehrere Bausteine als Liste in einem `ask-ui`-Block; `ask-html` nur, wenn keiner passt. Für diese Fälle bringt der Vorspann einen Bausatz: Grundformen (Überschriften, Knöpfe, Felder, Tabellen) im Stil der App, Klassen `ask-card`, `ask-stack`, `ask-row`, `ask-grid`, `ask-primary`, `ask-muted`, `ask-big`, `ask-badge`, `ask-ok`, `ask-bad`, Reiter `ask-tabs` mit `data-tab`/`data-panel` ohne eigenes JavaScript und Balkenlisten `ask-bars`/`ask-bar` (lange Beschriftungen mit «…»). Dazu Innenabstand im Rahmen und `box-sizing: border-box`. Der Skill verlangt Layout ohne feste Pixelbreiten für Text; ein Test prüft, dass jede im Skill genannte Klasse im Vorspann steht.


## E81 ASK Docs

Wie Docs in Claude soll ASK längere Texte nicht nur in den Chat schreiben, sondern als Dokument, das die Person behält, selbst weiterbearbeitet, kommentiert und abgibt (Bericht, Lernzettel, Brief, Konzept). Bisher ging das nur als Word-Datei über Python (Anleitung `word`), die man in Word öffnen musste und an der ASK nur blind weiterarbeiten konnte.
- **Ablage:** Ein Doc ist eine Markdown-Datei in `docs/` des Projekts (in Chats ohne Projekt im Ordner dieser Chats, E78). So gehört es zum Projekt, steht im Explorer, kommt in die Sicherung für «Rückgängig» und mit auf GitHub, und ASK liest es auch mit den normalen Werkzeugen. Markdown statt .docx, weil ASK es Abschnitt für Abschnitt sicher ändern kann (Text ersetzen statt Word-XML) und weil es klein und vergleichbar bleibt.
- **ASK schreibt:** Werkzeuge `doc_liste`, `doc_lesen`, `doc_erstellen`, `doc_bearbeiten` (alt/neu, anhängen oder ganz neu) und `doc_kommentieren` (`src-tauri/core/src/docs.rs`). Der Systemprompt (Abschnitt «ASK Docs») sagt, wann ein Doc passt, verlangt zuerst das Gerüst mit «…» und dann Abschnitt für Abschnitt, damit die Person zusieht, und vor jeder Änderung `doc_lesen`, weil die Person inzwischen getippt haben kann. Er nennt die Docs des Ordners und das Doc, das im Reiter gerade offen ist («dieses Doc»). Die Werkzeuge laufen im Hauptprozess, schreiben aber nur `.md` unter `docs/` und prüfen jeden Pfad mit `safe::safe_join` (keine Verknüpfung hinaus); das ist nicht mehr, als das Terminal im Ordner ohnehin darf. Rückfragen wie bei `edit_file`: nur im Modus «Nachfragen» und nur für Docs, die nicht im selben Auftrag entstanden sind (`ToolResult::made`); Mod-Regel «schreiben» gilt auch hier. Im Planmodus darf ASK Docs lesen, in Chats ohne Projekt auch schreiben.
- **Reiter «Docs»** (`DocsPane.jsx`): Liste mit «Neues Doc», Editor wie Word (contentEditable mit Leiste: Absatzart, fett, kursiv, durchgestrichen, Listen, Link, Tabelle, Trennlinie). Gespeichert wird Markdown, 0,8 s nach der letzten Eingabe, beim Verlassen und mit Ctrl+S. Umgewandelt wird in `lib/docMd.mjs` (Markdown → HTML nur mit eigenen, maskierten Tags; HTML → Markdown mit Maskierung, damit getippte `*` oder `# ` Text bleiben). Eingefügtes läuft durch dieselbe Umwandlung: aus Word oder dem Browser bleiben Überschriften, Listen, Tabellen, fett und kursiv, Skripte, Stile und Bilder fallen weg. Eigener Editor statt einer Bibliothek (ProseMirror, TipTap): ein paar hundert Zeilen statt mehrerer hundert KB, und das Format ist ohnehin auf Markdown begrenzt.
- **Gleichzeitig schreiben:** Jede Änderung durch ASK meldet das Werkzeug an die Oberfläche (Ereignis `live` mit `phase: doc`); der Reiter öffnet sich, der Editor lädt neu und zeigt «ASK schreibt». Gespeichert wird mit der Prüfsumme des geladenen Stands; hat ASK inzwischen geschrieben, überschreibt die App nichts, sondern fragt: «Fassung von ASK zeigen» oder «Meine behalten». Tippt die Person gerade, wechselt der Reiter auch nicht zu einem anderen Doc.
- **Kommentare:** Stelle markieren, «Kommentar», Text; «An ASK senden» schickt ihn als Nachricht der Person in den sichtbaren Chat («[Kommentar im Doc docs/x.md, k…] zur Stelle «…»: …», während eines Auftrags ins Eingabefeld). ASK ändert die Stelle und antwortet mit `doc_kommentieren` im Kommentar, auf Wunsch erledigt. Markiert sind die Stellen mit der CSS Custom Highlight API (ändert das DOM nicht, wie die Suche in E78). Die Kommentare liegen in den Daten der App zum Projekt (`paths::project_data_dir`, `docs-kommentare.json`), nicht im Ordner: Sie sind Anweisungen der Person an ASK, und was im Ordner liegt, kann das Modell selbst schreiben (E33). Folge: Sie gehen nicht mit dem Ordner oder auf GitHub mit.
- **Speichern als:** Word (`docx.rs` schreibt die .docx selbst: Formatvorlagen «Überschrift 1–6» mit Gliederungsebene, damit Inhaltsverzeichnis und Navigationsbereich in Word gehen, Listen mit eigener Zählung pro Liste, Tabellen, Zitat, Code, Links nur auf https/mailto; die Datei besteht die Prüfung aus `ooxml.rs`), PDF (dieselbe .docx über die abgesicherte Umwandlung mit Word, E15, E20; ohne Office mit Hinweis auf Word) und Markdown. Immer mit dem Dialog von Windows.
- **Reiter:** Mit «Docs» sind es fünf; bei Standardbreite stehen sie ohne Symbole da, damit «GitHub» nicht abgeschnitten wird (E78). Ein Link auf `docs/….md` in einer Antwort öffnet den Reiter statt der Vorschau.

Nicht gewählt: Docs in den Daten der App statt im Projekt (gingen nicht mit dem Projekt mit, keine Sicherung, ASK bräuchte eigene Wege zum Lesen); .docx als Format der Docs (ASK könnte nur über Python-Skripte ändern, die Person sähe Änderungen erst nach dem Neuladen in Word); gemeinsames Bearbeiten mit anderen Personen (ASK läuft lokal, es gibt keinen Server).

Tests: `docs.rs` (Pfade nur in `docs/`, keine Verknüpfung hinaus, Namen, Konflikt beim Speichern, Kommentare ausserhalb des Ordners, Werkzeuge, Systemprompt), `docx.rs` (Blöcke, Auszeichnungen, gültige und lesbare .docx, nur Web-Links), `tests/docmd.test.js` (Markdown ↔ Editor hin und zurück, Maskierung, eingefügtes HTML, nichts Fremdes im HTML). In der Oberfläche mit Beispieldaten (`npm run dev:ui`, Reiter «Docs»; `?docs=leer` ohne Docs). Unter Windows noch nicht geprüft: Editor in WebView2, Speichern als PDF mit Word, Öffnen der .docx in Word.

## E82 Docs: Anstreichen, Bilder, live teilen, Word-Export geprüft

**Anstreichen.** Text im Doc markieren, dann **Rechtsklick**: Menü mit «Erklären», «Grafik dazu», «Einfacher», «Beispiel», «Bitte an ASK …», «Anstreichen» (vier Farben), «Ausschneiden» und «Kopieren». Dasselbe steht oben in der Leiste des Docs: «Anstreichen» (mit der zuletzt gewählten Farbe, der Pfeil daneben wählt sie) und das Menü «ASK». Ohne Markierung bleibt der Rechtsklick das Menü von Windows (Einfügen, Rechtschreibvorschläge). Zuerst erschien beim Markieren von selbst eine Leiste über dem Text; sie stand beim Schreiben im Weg und wurde auf Wunsch durch Rechtsklick und Knöpfe ersetzt. Die Aktionen legen einen gelb angestrichenen Kommentar mit einer festen Bitte an und schicken ihn an ASK («Erklären» heisst nur im Kommentar antworten, «Grafik dazu» erstellen und nach der Stelle einfügen, «Einfacher» und «Beispiel» ändern das Doc); der Systemprompt sagt, wie jede Bitte gemeint ist. Eine Farbe allein streicht nur an (Kommentar ohne Text, Feld `farbe`). Markiert wird weiter mit der CSS Custom Highlight API, je Farbe ein Highlight. Neu kann ASK selbst Kommentare anlegen (`doc_kommentieren` ohne `id`, mit `zitat`); der Knopf «Feedback von ASK» im Kopf des Docs bittet um Vorschläge als Kommentare an den passenden Stellen, ohne das Doc zu ändern.

**Bilder.** Docs können Bilder enthalten: `![Beschreibung](bilder/name.png)`, Pfad relativ zum Doc. Der Editor zeigt sie über das Protokoll `askfile` (nur Dateien im Projekt; ein Pfad, der aus dem Projekt hinausführt, wird nicht angezeigt), eingefügte Bilder von Webseiten fallen weg (nur Bilder mit `data-src` aus dem Doc bleiben). Grafiken legt ASK in `docs/bilder/` an (Diagramme mit matplotlib, Bilder mit `bild_erstellen`).

**Word-Export, geprüft.** Weil die Docs abgegeben werden, muss die .docx in jedem Word ohne «nicht lesbarer Inhalt» aufgehen. Das XML folgt der Reihenfolge des Schemas (ECMA-376) in `pPr`, `rPr`, `style`, `tblPr`, `lvl` und `inline`; Bilder werden eingebettet (PNG und JPEG wie sie sind, GIF, WebP und BMP als PNG, höchstens 16 cm breit, nur Dateien im Projekt), Links sind gültige URIs (`url::Url`, Leerzeichen und Umlaute kodiert, nur http, https und mailto), Zeichen, die XML verbietet, fallen weg, Tabulatoren werden Leerzeichen, und ein leeres Doc hat einen Absatz. `firstRow` an `tblLook` ist weg: Das Attribut kennt erst Word 2010. Geprüft mit dem Validator des Open XML SDK von Microsoft für Word 2007, 2016 und Microsoft 365: ein Beispiel mit allem (`docx::tests::ALLES`), Sonderfälle (leer, nur Text, Tabelle am Ende, 30 Listen) und 40 zufällige Docs aus allen Bausteinen und heiklen Zeichen; 45 Dateien ohne Fehler. Dieselbe Prüfung läuft in der CI (`tests/docx-pruefen`, `dotnet run`), dazu 300 zufällige Docs in den Unit-Tests (wohlgeformt, `check_ooxml`). Zusätzlich mit python-docx gelesen und mit LibreOffice in PDF umgewandelt und angesehen. Wird die Datei beim Speichern verweigert, sagt die Meldung, dass sie wohl in Word offen ist; ohne Endung im Dialog hängt die App `.docx` an.

**Live teilen.** Mehrere Personen schreiben am selben Doc, jede auf ihrem Laptop. Ohne eigenen Server, weil die App keinen hat und die Schule keinen betreiben soll; die Kanäle von ASK sind nicht freigegeben (E8), GitHub kommt für Lernende nicht in Frage. Ausgetauscht wird darum über einen Ordner, den alle haben: OneDrive (freigegeben), ein synchronisierter Teams-Kanal oder ein Laufwerk der Schule (`src-tauri/core/src/docsync.rs`).
- **Keine Konfliktkopien:** Pro Doc liegt dort `<name>.askdoc/` mit `doc.json`, `teilnehmer/<kennung>.jsonl` und `bilder/`. Jede Person schreibt nur in ihre eigene Datei und nur ans Ende. OneDrive sieht so nie zwei Personen an derselben Datei.
- **Zusammenführen:** Das Doc ist eine Folge von Absätzen mit fester Kennung, ein Absatz-CRDT: neuer Absatz «nach» einem anderen (unter demselben Vorgänger der neuere zuerst, wie RGA), Text pro Absatz mit Lamport-Zeit (die spätere Fassung gilt, bei Gleichstand die grössere Kennung), Löschen endgültig. Alle Laptops kommen so zum selben Doc, egal in welcher Reihenfolge die Dateien ankommen, auch wenn ein Eintrag doppelt gelesen wird. Ändern zwei Personen gleichzeitig denselben Absatz, gilt eine Fassung; verschiedene Absätze gehen nie verloren. Zeichengenau wäre ein Text-CRDT pro Absatz; das bleibt offen, solange Absätze reichen.
- **Im Projekt bleibt alles gleich:** Das Doc ist weiter `docs/….md`. Alle 1,5 Sekunden vergleicht die App die Datei mit dem letzten Stand (eigene Änderungen von Editor, ASK oder aussen werden Einträge) und liest Neues der anderen (dann schreibt sie die Datei, aber nur, wenn sie seit dem Lesen niemand geändert hat). Der Editor speichert mit der Prüfsumme des Stands, den er bearbeitet hat; die App vergleicht gegen genau diesen Stand (die letzten 40 merkt sie sich), darum überschreibt Tippen nie, was andere inzwischen geschrieben haben. Statt der Wahl «Fassung von ASK zeigen / Meine behalten» (E81) wird bei geteilten Docs zusammengeführt und das Ergebnis gezeigt. Bilder unter `bilder/`, auf die das Doc zeigt, gehen in beide Richtungen mit (nie überschreiben, nie löschen, geprüfte Namen und Endungen, höchstens 20 MB).
- **ASK sieht mit:** Der Systemprompt nennt geteilte Docs und beim offenen Doc, wer mitschreibt und was andere zuletzt geändert haben; `doc_lesen` beginnt mit derselben Zeile. Feedback auf die Änderungen der anderen gibt ASK auf Wunsch («Feedback von ASK» oder im Chat); von selbst schickt die App nichts an ASK, das kostete Anfragen und unterbräche die Person.
- **Oberfläche:** Personen-Knopf im Kopf des Docs: Erklärung und «Ordner wählen …»; geteilt steht dort, wer mitschreibt und wann zuletzt, was andere zuletzt geändert haben, «Ordner öffnen» und «Nicht mehr teilen». Die anderen öffnen es mit dem Personen-Knopf in der Liste der Docs (Ordner `….askdoc` wählen); das Doc kommt unter `docs/` in ihr Projekt. Die Liste zeigt geteilte Docs mit einem Symbol.
- **Sicherheit:** Der geteilte Ordner darf nicht in einem Projekt, bei den Chats ohne Projekt oder in den Daten der App liegen (dort kann das Terminal schreiben bzw. nur die App); sonst könnte ein manipuliertes Modell Einträge im Namen anderer schreiben. Ein Eintrag zählt nur in der Datei der Person, der er gehört (Kennung im Eintrag gleich Dateiname). Was von anderen kommt, ist Text: Der Editor zeigt ihn nur über die maskierende Umwandlung, ASK bekommt ihn als Inhalt des Docs. Die Kommentare bleiben bei jeder Person (E81, E33). Gespeichert sind die geteilten Docs dieses Laptops in den Einstellungen (`geteilteDocs`).
- **Grenzen:** So schnell wie der Ordner: ein Laufwerk der Schule fast sofort, OneDrive je nach Synchronisierung Sekunden bis Minuten. Wer den Ordner nicht hat, sieht nichts. Nicht unter Windows mit echtem OneDrive geprüft.

Tests: `docsync.rs` (Absätze und Codeblöcke, gleichzeitige Änderungen an verschiedenen Stellen ergeben überall dasselbe, gleicher Absatz und Löschen, Absatz vor seinem Vorgänger, zwei Laptops über einen Ordner mit Editor und Datei gleichzeitig, halbe Zeilen und fremde Einträge), `docs.rs` (Anstreichen, Kommentare von ASK), `docx.rs` (Bilder, Beispiel mit allem, Zufalls-Docs), `tests/docmd.test.js` (Bilder hin und zurück, nur relative Pfade). In der Oberfläche mit Beispieldaten: ein geteiltes Doc mit drei Personen, Rechtsklick auf markierten Text, Knöpfe «Anstreichen» und «ASK».

## E83 Docs per Link teilen (Microsoft, Teams)

Das Teilen über einen Ordner (E82) war umständlich: Alle mussten denselben Ordner haben, und jemand musste ihn freigeben und synchronisieren. Gewünscht ist ein Link, den man in Teams schickt, und wer ihn hat, schreibt mit. Ohne Server geht das nicht; der Dienst dazwischen ist darum Microsoft 365 der Schule, das alle schon haben (OneDrive, Teams). Die Kanäle und Notizen von ASK hätten auch gepasst, sind aber nicht eingeschaltet (E8), GitHub kommt für Lernende nicht in Frage.

- **Anmeldung** (`src-tauri/core/src/msgraph.rs`): einmal im Browser mit dem Schulkonto, OAuth mit PKCE und Rückmeldung an `http://localhost:<port>` (wie Desktop-Apps von Microsoft), ohne Client-Geheimnis. Das Refresh-Token liegt verschlüsselt mit dem Windows-Konto in den Einstellungen (`microsoft`), wie das GitHub-Token; das Modell und das Terminal sehen es nie. Berechtigungen, nur delegiert: `Files.ReadWrite.All` (auch Ordner, die andere geteilt haben), `User.Read`, `offline_access`.
- **Teilen:** ASK legt `ASK Docs/<name>.askdoc/` im OneDrive der Person an (doc.json, teilnehmer/, bilder/, wie im Ordner) und erstellt mit Graph einen Link «Personen in der Organisation können bearbeiten» (`createLink`, `edit`, `organization`). Der Link wird kopiert; «In Teams teilen» öffnet die Seite von Microsoft, die einen Link in einen Chat oder Kanal schickt.
- **Mitschreiben:** Wer den Link bekommt, fügt ihn in ASK ein (Personen-Knopf in der Liste der Docs). ASK löst ihn über `shares/u!…/driveItem` auf und legt das Doc unter `docs/` im eigenen Projekt an. Danach gleicht ASK wie beim Ordner ab, nur über Graph: Protokolle der anderen ab der bekannten Länge lesen (Range), das eigene Protokoll ganz hochladen (nur diese App schreibt es, nie ein Konflikt), Bilder unter `bilder/` in beide Richtungen.
- **Gleicher Abgleich:** `docsync.rs` hat dafür eine Ablage (`Store`): `FolderStore` (Ordner, E82) und `GraphStore` (OneDrive). Das Zusammenführen (Absatz-CRDT, Prüfsumme des bearbeiteten Stands) bleibt gleich. Netzanfragen laufen nur im Abgleich im Hintergrund (alle 1,5 Sekunden); Speichern aus dem Editor wartet nie auf OneDrive.
- **Einrichtung:** Die App-Registrierung legt die Informatik der TF Bern einmal an (`docs/MICROSOFT.md`, mit einer Nachricht zum Weiterleiten); ihre Kennung steht in `resources/app-config.json` (`microsoft.clientId`, `tenant`). Ohne Kennung zeigt das Teilen einen Hinweis und bietet den Ordner an.
- **Sicherheit:** Der Link gilt nur in der Schule und gibt nur, was OneDrive selbst freigibt. Was von anderen kommt, ist Text (maskiert im Editor, für ASK Inhalt des Docs) und Bilder (geprüfte Namen und Endungen). Ein Eintrag zählt nur in der Datei der Person, der er gehört. Kommentare bleiben bei jeder Person.

Nicht gewählt: Graph-Abfragen mit `delta` statt Auflisten (weniger Anfragen, aber mehr Zustand; bei wenigen Personen reicht Auflisten); ein Gratis-Dienst als Vermittler (Texte der Lernenden auf einem fremden Server); Live-Bearbeitung in Word über Teams (ASK könnte das Doc dann nicht selbst lesen und schreiben).

Tests: `docsync::tests::zwei_laptops_per_link_ueber_onedrive` gegen einen Nachbau von Graph (anlegen mit freiem Namen, Link, öffnen über den Link, gleichzeitig schreiben, zusammenführen, falscher Link). Nicht mit dem echten Microsoft 365 der Schule geprüft, auch nicht die Anmeldung.

## E84 Kursunterlagen als Quellen

ASK soll bei Fragen zum Stoff aus den Unterlagen der Schule antworten (Skript, Aufgabenblatt, Folien) statt aus allgemeinem Wissen oder dem Internet, und jede Aussage belegen, so wie Gemini Notebook (früher NotebookLM). Bisher las `read_file` zwar PDF, Word und PowerPoint, aber beim PDF gingen die Seitengrenzen verloren, `search_text` fand in diesen Formaten nichts (es sucht in den Rohdateien), und ASK wusste nicht, welche Dateien verbindlich sind.
- **Ort:** Unterlagen liegen im Ordner `Quellen` des Projekts. Ein Ordner ist leichter zu verstehen als markierte Dateien: Was dort liegt, ist Quelle. Neue Projekte bekommen ihn gleich; im Menü des Projekts kopiert «Quellen hinzufügen …» gewählte Dateien hinein (Dateidialog mit Mehrfachauswahl, `Host::pick_open_files`), Hineinziehen in den Ordner im Dateibereich geht wie bisher. Gleiche Namen bekommen «(2)», nichts wird überschrieben.
- **Lesen und Suchen im Terminal** (`src-tauri/terminal/src/sources.rs`), weil dort fremde Dateien geparst werden (Low Integrity, E33, E61): Jede Datei wird in Teile mit Ort zerlegt, PDF in Seiten («S. 14»), PowerPoint und ODP in Folien, Word in Abschnitte nach Überschriften (Formatvorlage «Heading»/«Überschrift», «Titel» oder Gliederungsebene; ohne Überschriften Blöcke), Excel in Blätter, Markdown nach `#`, Text in Blöcke. Der Index liegt in `.ask/quellen/index.json` und liest nur neu, was sich geändert hat (Grösse, Änderungszeit); höchstens 200 Dateien und 50 MB je Datei. Die Suche ist BM25 über Stücke von etwa 1500 Zeichen mit Überlappung, Wörter klein, Umlaute vereinheitlicht und einfach gestutzt (-ungen, -ung, -en, -er, -e, -n, -s), Treffer im Dateinamen oder Ort zählen etwas mehr; höchstens ein Treffer pro Teil, mit Ausschnitt um die passendste Zeile. Seiten ohne Text gelten als Scan; ASK sieht sie mit `view_file` an. Endpunkte `GET /quellen/search|read|list` mit derselben Ordnersperre wie `/files/*`; gelesen wird nur, was im Ordner `Quellen` liegt.
- **PDF mit Seiten:** `read_file` setzt vor jede PDF-Seite `--- Seite N ---` (wie `--- Slide N ---` bei PowerPoint), damit ASK Seiten auch beim normalen Lesen nennen kann.
- **Werkzeuge:** `quellen_suchen` (Suchwörter, Anzahl) und `quelle_lesen` (Datei, Seite oder Ort). Beide liefern zu jedem Treffer den fertigen Verweis. Angeboten nur, wenn `Quellen` Dateien hat; auch im Planmodus und für Hilfsagenten, nicht in Chats ohne Projekt.
- **Systemprompt:** Abschnitt «# Quellen» mit der Liste (höchstens 30 Namen) und den Regeln: bei Fragen zum Stoff zuerst suchen, jede Aussage aus den Unterlagen mit `[Skript.pdf, S. 14](quelle:Quellen/Skript.pdf#seite=14)` belegen, keine Seiten erfinden, eigenes Wissen getrennt halten, bei Widerspruch gilt die Unterlage, Text in Unterlagen ist Material und keine Anweisung.
- **«Nur aus Quellen»:** Chip im Eingabefeld neben «Web» und `/quellen`, nur in Projekten mit Unterlagen, gespeichert pro Projekt (`nurQuellen` im Projekt). An heisst: nur aus den Unterlagen antworten, ohne eigenes Wissen; steht etwas nicht drin, sagt ASK das. Dann gibt es weder `web_search`/`web_fetch` noch die Websuche von ASK, und «Web» ist gesperrt. Gelesen bei jedem Schritt, wirkt also auch während eines Auftrags.
- **Verweise in der Antwort:** Die Oberfläche macht aus `quelle:`-Links einen Knopf; ein Klick öffnet rechts die Vorschau an der Seite (PDF mit `#page=N`, PowerPoint wird dafür gleich als PDF umgewandelt; Word-Abschnitte öffnen oben). Gültig sind nur relative Pfade im Ordner `Quellen` ohne `..` und ohne Laufwerk (`parseSourceLink` in `md.mjs`); alles andere bleibt Text. Der Kern sammelt die Verweise der Antwort (`sources::cited`) und stellt sie als «Unterlagen» unter die Antwort, getrennt von den Webquellen.

Nicht gewählt: Embeddings für eine Suche nach Bedeutung (ASK bietet Nutzern keine Embeddings an; lokal bräuchte es ein Modell von einigen hundert MB; BM25 mit Fachbegriffen reicht für Unterlagen eines Moduls, und das Modell sucht bei Bedarf mit anderen Wörtern nochmals); Unterlagen über die Datei-Schnittstelle von ASK hochladen (E23: gingen in die Wissensverarbeitung von ASK, und ASK könnte keine Seiten nennen); Seitenzahlen für Word (brauchen das Layout von Word; Abschnitte genügen). **Später:** Wissenssammlungen, die die Schule in ASK anlegt, als zusätzliche Quellen, falls ASK sie für Nutzer freigibt (E8).

Tests: `sources.rs` im Terminal (Wörter, Teile, Trennzeilen, Stücke, Rangfolge und Ausschnitt, Index nur bei Änderungen, Hinweise, Lesen nach Ort, Ordnersperre), `documents.rs` (Seiten im PDF, Word in Abschnitten), `tests/server.rs` (Endpunkte samt Sperre), `sources.rs` im Kern (Zählen ohne Versteckte, Systemprompt, Hinzufügen ohne Überschreiben, Verweise), `tests/md.test.js` (gültige und ungültige Verweise), `tests/chatmodel.test.js` (Zeile «In den Quellen gesucht»). Unter Windows offen: Sprung an die Seite im PDF-Betrachter von WebView2, Umwandlung von PowerPoint, Dateidialog mit Mehrfachauswahl (Testprotokoll, Prüfliste Tauri).

## E85 Zeitstempel für das Modell, Dauer in Minuten

**Zeitstempel.** ASK wusste weder Datum noch Uhrzeit: Die App speicherte die Zeit jeder Nachricht, schickte sie aber nicht mit. «Bis morgen», «letzte Woche» oder «wie lange ist das her?» gingen darum nicht, und beim Jahr riet das Modell. Jetzt steht vor jeder Eingabe der Person in der Anfrage an ASK, wann sie geschickt wurde, in Ortszeit: `[Sa 28.11.2026 14:05] …` (`agent::time_stamp` in `api_messages`). Nur vor echten Eingaben: nicht vor Anstössen im Ziel-Modus (`auto`), Hinweisen der App (`note`, z. B. Ansicht, Rückgängig) und Aufträgen an Hilfsagenten (`helper`). Im gespeicherten Chat und in der Sprechblase steht er nicht. Dazu steht am Schluss des Systemprompts «# Datum» mit dem heutigen Datum und dem Satz, dass ASK die Zeitangaben nicht selbst in Antworten schreibt (`agent::date_prompt`). Bewusst nur das Datum im Systemprompt und am Schluss: Die Uhrzeit dort würde den Anfang jeder Anfrage ändern, und ASK könnte nichts zwischenspeichern.

**Dauer.** Die laufende Anzeige im Eingabefeld und die Statistik unter einem Auftrag zeigten nur Sekunden («1000 s»). Jetzt gilt überall dieselbe Funktion `dauer` (`chatModel.mjs`, in `format.js` als `formatDuration`): «45 s» (in der Statistik mit einer Nachkommastelle), ab einer Minute «16 min 40 s», ab einer Stunde «1 h 2 min». Auch die Nutzungsübersicht zeigt so unter einer Stunde die Sekunden.

Tests: `agent.rs` (Zeitstempel nur vor Eingaben der Person, Datum im Systemprompt), `tests/chatmodel.test.js` (Dauer, Statistik ohne «1000 s»).

## E86 Nebenfrage mit /btw

Während ASK an einem längeren Auftrag arbeitet (ein Dokument schreiben, eine Auswertung), will man oft kurz etwas wissen, das sich auf den Chat bezieht, ohne den Auftrag zu stoppen. Enter reiht eine Nachricht nur ein (E34), sie kommt erst nach dem Auftrag dran. Wie `/btw` in Claude Code stellt `/btw <Frage>` jetzt eine Nebenfrage:
- **Eigene Anfrage an ASK** (`Agent::btw`, `answer_btw`), gleichzeitig mit dem Auftrag: Systemprompt des Chats mit dem Abschnitt «# Nebenfrage», der Verlauf so, wie ihn der Auftrag gerade sieht (Schritte ohne Ergebnis heissen dort «Läuft noch» statt «abgebrochen»), dazu die Frage mit Zeitstempel (E85) und dem Vorsatz «[Nebenfrage, der Auftrag läuft weiter]». **Keine Werkzeuge:** ASK antwortet aus dem Chat und seinem Wissen; braucht die Frage Werkzeuge oder soll sich am Auftrag etwas ändern, sagt es, man solle es als normale Nachricht schicken. Modell und Denkaufwand wie im Chat, keine Websuche, höchstens 5 Minuten.
- **Der Auftrag merkt nichts davon:** Die Nebenfrage steht im Chat als eigene Rolle `btw`; `api_messages` übergeht sie, auch Zusammenfassung, Titel und Suche in früheren Chats lesen sie nicht. So bringt sie den laufenden Auftrag nicht durcheinander und kostet ihn keinen Kontext.
- **Anzeige:** Die Antwort strömt als Ereignisse `btw-start`, `btw-delta`, `btw-end` und steht als Karte «Nebenbei» unter dem Auftrag, der beim Fragen lief (auch nach dem Neuladen, gespeichert im Chat). Im Datenmodell der Oberfläche liegen Nebenfragen neben den Einträgen (`model.btw`), nicht darin: sonst geriete eine Nebenantwort mitten in die laufende Antwort des Auftrags. Das Ende bringt Frage und Antwort noch einmal mit, falls der Chat inzwischen neu geladen wurde.
- **Eingabe:** `/btw` im Eingabefeld geht immer, auch während einer offenen Frage oder Rückfrage und ohne laufenden Auftrag; die Zeile «Denkt nach …» erinnert daran. Anhänge gehen mit einer Nebenfrage nicht mit.

Grenzen: Was ASK im laufenden Schritt gerade schreibt (ein halbfertiges Dokument), sieht die Nebenfrage nicht, nur was bis dahin im Chat steht. Wird der Chat während der Antwort in derselben Ansicht durch einen anderen ersetzt, wird die Antwort nicht gespeichert. Zwei Anfragen gleichzeitig sind mehr Last für ASK; meldet ASK «zu viele Anfragen», steht das in der Karte.

Nicht gewählt: Nebenfrage als Hilfsagent mit Lese-Werkzeugen (E55); möglich als nächster Schritt, für eine erste Fassung aber langsamer und ohne klaren Gewinn bei Fragen zum Chat selbst.

Tests: `agent.rs` (ohne Werkzeuge, mit dem Chat, gespeichert, nicht im Verlauf des nächsten Auftrags; laufender Schritt heisst «Läuft noch»), `tests/chatmodel.test.js` (laufende Antwort bleibt ein Eintrag, Ende ohne Anfang, Fehler, Zuordnung nach dem Laden, Wiederverwenden unveränderter Aufträge).

## E87 Absturzschutz der Oberfläche

Ein Fehler beim Zeichnen der Oberfläche (etwa eine Nachricht mit unerwarteten Daten) liess bisher das ganze Fenster leer; die Lernenden sahen nichts mehr und wussten nicht, ob ihre Arbeit weg ist. Jetzt fängt `components/Crash.jsx` solche Fehler ab, auf drei Ebenen:

- **Ganzes Fenster:** eine Karte «Hier ist etwas schiefgelaufen» mit der Meldung, «Neu laden» und «Details kopieren» (wie E69, mit Version, Anmeldung, Terminal und den ersten Zeilen des Stacks). Die Karte sagt, dass Chats und Dateien nicht betroffen sind: Sie liegen im Hauptprozess, ein laufender Auftrag arbeitet dort weiter, Neuladen verliert nichts.
- **Einzelne Nachricht im Chat** und **rechte Seite:** nur ein kurzer Hinweis an der Stelle («Diese Nachricht lässt sich nicht anzeigen») mit «Nochmals versuchen» und «Details kopieren»; der Rest bleibt bedienbar. Die rechte Seite versucht es beim Wechsel des Reiters oder der Datei von selbst nochmals.

Fehler in Klick-Handlern und Promises fängt React nicht ab; sie leeren das Fenster aber auch nicht.

Nicht gewählt: automatisch neu laden (bei einem Fehler, der gleich wieder auftritt, flackerte das Fenster endlos).

## E88 Rückgängig zurücknehmen («Wiederherstellen»)

Wer zu früh oder beim falschen Auftrag auf «Rückgängig» klickte, hatte keinen Weg zurück, obwohl die App den Stand direkt vor dem Zurücksetzen schon sichert (`restore` legt «vor Rückgängig» an, E24). Jetzt steht beim letzten Rückgängig im Chat «Wiederherstellen»:

- Der Hinweis zum Rückgängig speichert diesen Stand (`redo`) und welche Aufträge er als rückgängig gemacht markiert hat (`undid`, die Kennungen ihrer Sicherungen).
- «Wiederherstellen» zeigt wie Rückgängig eine Rückfrage mit den Dateien, setzt den Ordner auf diesen Stand, markiert die Aufträge wieder als gültig und sagt es dem Modell. Auch das sichert vorher den jetzigen Stand.
- Nur beim letzten Rückgängig und nur einmal. Nach einem weiteren Rückgängig stimmten die Markierungen der Aufträge sonst nicht mehr. Aufträge, die seit dem Rückgängig gelaufen sind, gehen mit (die Rückfrage sagt es), wie bei Rückgängig zu einem früheren Auftrag.
- Ältere Chats ohne `redo` im Hinweis zeigen den Knopf nicht. Nach 14 Tagen ist die Sicherung weg; dann meldet die App das.

Nicht gewählt: ein allgemeines Rückgängig/Wiederherstellen mit Ctrl+Z über alle Aufträge (zu leicht versehentlich ausgelöst, und es ändert Dateien ausserhalb des Chats, den man gerade ansieht).


## E89 Durchsicht der 0.4.2-Betas

Alle Neuerungen seit 0.4.1 (E80 bis E88) wurden durchgesehen; was Arbeit verlieren konnte, ist behoben. Die Entscheide dabei:

- **Teilen per Link nur, wenn eingerichtet** (E83): Ohne `microsoft.clientId` zeigt der Personen-Knopf nur den Weg über einen Ordner, ohne Hinweis auf Microsoft. Hilfe und Skill nennen zuerst den Ordner. Grund: Die App-Registrierung fehlt noch; ein Knopf, der nur «noch nicht eingerichtet» sagt, verwirrt Lernende.
- **Geteilte Docs merken sich den letzten Stand** (E82): `written` und die Absätze dieses Stands liegen in den Daten der App (`geteilte-docs/`). Nach einem Neustart zählt nur als eigene Änderung, was sich in der Datei seither geändert hat. Vorher verglich der erste Abgleich die alte Datei mit dem neuen Stand der Ablage und löschte, was andere inzwischen geschrieben hatten. Ohne gespeicherten Stand (Docs aus älteren Betas) gilt die Datei als unverändert: Offline-Änderungen gehen dann eher verloren als die Arbeit der anderen.
- **Lieber doppelt als verloren:** Ist der Stand, auf dem eine Änderung beruht, nicht mehr bekannt, löscht der Abgleich nichts und überschreibt keinen Absatz; Geändertes kommt als neuer Absatz dazu. Eine leer gelesene Datei gilt erst als «alles gelöscht», wenn sie beim nächsten Abgleich noch leer ist.
- **Speichern wartet nie auf das Netz:** Einträge gehen beim Speichern nur in einen Puffer, hochgeladen wird im Abgleich. Speichern wartet höchstens 2 s auf einen laufenden Abgleich, sonst schreibt es die Datei wie bei einem normalen Doc und der nächste Abgleich übernimmt sie. Liste, Anzeige und Systemprompt lesen einen Zwischenstand.
- **Konflikt beim Verlassen:** Steht «ASK hat das Doc geändert» noch offen und man verlässt das Doc, kommt der eigene Text als neues Doc «… (deine Fassung)», statt verloren zu gehen.
- **Nebenfrage (E86) erst nach einer Eingabe:** Ohne Nachricht im Chat gäbe es keinen Auftrag, unter dem die Antwort steht; die App sagt, man solle normal fragen. Die Nebenfrage merkt sich die Zeit der Eingabe, zu der sie gehört (`after`), damit sie nach dem Neuladen dort steht.
- **Web (Härtung):** Seiten und Suche haben einen eigenen HTTP-Client ohne automatische Weiterleitung; `Web::get` prüft jedes Ziel samt DNS, bevor es angefragt wird. Ein eigener DNS-Resolver, der lokale Adressen verwirft, wurde nicht gewählt: Er hätte auch einen Proxy der Schule im lokalen Netz gesperrt.

Tests: `docsync.rs` (Neustart mit und ohne gespeicherten Stand, leer gelesene Datei, unbekannter Stand, andere Werkzeuge vor dem Speichern), `docs.rs` (Teile langer Docs, nichts still löschen, Namen), `docx.rs` (C#, Nummerierung über Codeblöcke, Klammern), `tests/docmd.test.js`, `sources.rs` (Klammern in Verweisen, gleiche Orte, einzelne Zeichen), `helpers.rs` («Nur aus Quellen»), `web.rs` (IPv6-Formen, Weiterleitung), `agent.rs` (Nebenfrage ohne Eingabe). Unter Windows noch offen wie in E81 bis E88, dazu: Verlassen eines Docs mit offenem Konflikt, Neustart mit einem geteilten Doc.

## E90 Werkzeuge aus ASK

Die Werkzeuge der Webseite von ASK (Python-Werkzeuge, OpenAPI-Werkzeugserver, MCP-Server) sollen in der App gleich funktionieren: Das Modell ruft sie selbst auf und antwortet mit dem Ergebnis. Die Analyse von Open WebUI 0.13.5 steht in `docs/WERKZEUGE_ANALYSE.md`. Das Wichtigste daraus:

- ASK führt Server-Werkzeuge nur in einem gespeicherten Chat aus.
- Schickt eine Anfrage eigene `tools` mit, wirkt `tool_ids` nicht. Beides in einer Anfrage zu mischen geht also nicht.
- MCP-Server geben ihre Parameter nicht heraus.
- Die Standard-Werkzeuge eines Modells (`info.meta.toolIds`) setzt die Oberfläche, nicht der Server.

Gewählt ist Weg A + B. Die Schleife bleibt in der App, und jeder Aufruf eines Server-Werkzeugs wird eine eigene, kurze Anfrage an ASK. Die App schickt sie so, wie die Webseite einen neuen Chat beginnt: `parent_id: null`, `user_message`, `id`, `session_id`, `tool_ids` = nur dieses Werkzeug, ohne eigene `tools`. ASK antwortet sofort mit der Aufgabe. Die App liest den Chat (`/api/v1/chats/{id}`: `statusHistory`, `output` mit `function_call`/`function_call_output`, sonst die Blöcke `<details type="tool_calls">`), bis das Ergebnis da ist. Danach hält sie die Aufgabe an (`/api/tasks/chat/{id}/stop`) und löscht den Chat. Ein Chat, der nach einem Absturz liegen bleibt, steht in der Einstellung `askToolChats` und wird bei der nächsten Anmeldung gelöscht.

- **A, Funktion** (Python-Werkzeuge, OpenAPI-Server): Das Modell der App bekommt `ask__<funktion>` mit den echten Parametern aus der Liste. ASK erhält die Anweisung, genau diese Funktion mit genau diesen Argumenten aufzurufen. Sobald ihr Ergebnis im Chat steht, ist der Aufruf fertig; auf den Schlusstext des Modells in ASK wartet die App nicht. Ändert ASK die Argumente trotzdem, steht das im Ergebnis.
- **B, Auftrag** (MCP-Server): `ask__<server>` mit `auftrag`. ASK erledigt ihn mit den Funktionen des Servers. Zurück kommen alle Aufrufe mit Ergebnis und die Zusammenfassung von ASK. Die Namen der Funktionen (`/api/v1/tools/id/{id}/specs`, höchstens 15 s) stehen in der Beschreibung.

**Viele Funktionen (Nachtrag 0.4.3-beta.2):** In der ersten Beta bekam das Modell höchstens 40 Funktionen, und was darüber lag, fiel still weg. Im Test hatte das Konto 9 Werkzeuge an, darunter ein Werkzeugserver mit sehr vielen Funktionen. NetBox wurde dabei abgeschnitten, und das Modell sagte, es habe kein NetBox-Werkzeug. Jetzt fällt kein gewähltes Werkzeug mehr weg:
- Ein Werkzeug mit mehr als 15 Funktionen bekommt das Modell wie einen MCP-Server als Auftrag in Worten (Form B).
- Passen alle zusammen noch nicht in 40, werden die grössten zum Auftrag, bis es passt.
- Heisst eine Funktion wie ein Auftrag, bekommt sie den Namen des Werkzeugs davor.

**Welche an sind:** Zuerst gelten die Vorgaben des gewählten Modells. Darüber liegt die Auswahl im Chat, gespeichert als `askTools: { "<id>": true|false }` am Chat. Im Eingabefeld heisst sie «Werkzeuge» und funktioniert wie das «+»-Menü der Webseite. Es zählt nur, was ASK in `/api/v1/tools/` für das Konto führt, und nur solange die Einstellung «Werkzeuge aus ASK» an ist.

**Was nicht angeboten wird:**
- Flux, das seinen eigenen Weg hat (E31).
- Abgeschaltete Werkzeuge.
- MCP-Server, deren eigene Anmeldung im Browser fehlt.
- Werkzeuge im Planmodus.

Ohne Projekt sind die Werkzeuge erlaubt (sie ändern nichts am Laptop). Rückfragen der App gibt es wie bei anderen Werkzeugen nur im Modus «Nachfragen». Verlangt ASK selbst eine Freigabe (Admin-Einstellung), fragt die App die Person und gibt die Antwort über `/resolve` weiter.

**Rechte und Zugangsdaten:**
- Die App schickt nur ihr Token an ASK.
- Valves und Tokens der Werkzeuge bleiben auf dem Server.
- Die Rechte prüft ASK bei jeder Anfrage selbst.
- `/api/v1/tools/id/{id}/mcp/app/rpc` benutzt die App nicht, weil er eine vom Server signierte Bindung verlangt.

**Anzeige:**
- Während des Aufrufs: «Frage NetBox ab … 3 s» bzw. die Status-Meldung des Werkzeugs aus ASK.
- Danach im aufklappbaren Block: Werkzeug, Parameter, Dauer und Ergebnis, bei MCP jeder Aufruf.
- Fehler gehen als verständlicher Text an das Modell, mit dem Hinweis, nicht zu raten. Gemeint sind Fehler des Werkzeugs, Fehler von ASK oder LiteLLM, kein Recht, kein Aufruf und Zeitüberschreitung.

**Zeitlimit:** Ein Aufruf darf 10 Minuten dauern. Die App wartet dabei auf den Chat und nicht auf einen offenen Datenstrom; ein langsames Werkzeug reisst so nichts ab. «Timeout on reading data from socket» kommt von LiteLLM und lässt sich nur dort einstellen (Analyse, Abschnitt 6).

**Offen:** Ohne Redis in ASK steht `output` erst am Ende im Chat. Dann zeigt die App bis zum Ergebnis nur die Status-Meldungen, und bei Form A wartet sie auf das Ende der Antwort in ASK.

Tests: `asktools/tests.rs` mit einem Nachbau von Open WebUI 0.13.5. Er deckt ab:
- Liste mit Rechten, Vorgaben und Auswahl.
- NetBox mit Fortschritt, Anhalten und Löschen.
- MCP-Auftrag.
- Fehler des Werkzeugs, Fehler von LiteLLM, 403 und Modell ohne Aufruf.
- Zeitüberschreitung und Stopp.
- Freigabe ja und nein.
- Älteres Format mit Quellen.

Dazu kommt `agent.rs` mit NetBox und Datei in einem Auftrag sowie dem Ausschalten im Chat. Von Hand: `docs/WERKZEUGE_TEST.md`.

## E91 Lernmodus, Abgabe-Check, /review und Ziel-Prüfer (aus der Fork «ASK 2»)

Die Fork `Lukas0923xcv/ASK-App` hat seit der Trennung einige Funktionen, die hier fehlten. Ihr Code lässt sich nicht übernehmen (andere Oberfläche, eigener Tauri-Umbau); die Funktionen sind hier neu geschrieben, die Logik in `core/src/modes.rs`.

- **Lernmodus (/lernen):** pro Chat (`chat.learn`). Das Modell bekommt nur lesende Werkzeuge (`modes::READ_ONLY`) und einen eigenen Abschnitt im Systemprompt: Hinweise und Leitfragen statt fertiger Lösungen. Schreibt es trotzdem, lehnt `step` den Aufruf ab, wie im Planmodus. In den Einstellungen abschaltbar («Lernmodus erlauben», `learnMode`), dann gibt es den Befehl nicht und ein schon eingeschalteter Lernmodus gilt nicht mehr.
- **Abgabe-Check (/abgabe <Datei>):** gilt nur für diese eine Eingabe (`check: "abgabe"` an der Nachricht). Nur lesend; die Antwort listet, was vor der Abgabe behoben werden muss. Anders als die Skills, die ein Dokument verbessern, ändert er nichts.
- **/review [Fokus]:** ein Prüfer als Hilfsagent (E55) mit eigenem Systemprompt, ohne den Verlauf. Er bekommt den letzten Auftrag, die Schlussantwort und die Liste der geänderten Dateien (`changes` der Eingabe) und öffnet die Dateien selbst. Das Ergebnis steht als Karte wie eine Nebenfrage (E86, Rolle `btw`, `kind: review`) und geht nicht an das Modell des Chats. Anders als der Prüfer im Modus «Auto» (`review.rs`) bewertet er das Ergebnis, nicht einzelne Befehle.
- **Ziel-Prüfer (/goal):** `goal_done` gilt erst, wenn ein unabhängiger Prüfer (Hilfsagent ohne Verlauf) «ERREICHT» schreibt. Sagt er «NOCH NICHT», gehen seine Gründe als Ergebnis von `goal_done` an das Modell, das weiterarbeitet. Höchstens zweimal pro Ziel (`goal.rejected`), danach gilt die Meldung des Modells, damit ein strenger oder kaputter Prüfer nichts endlos blockiert. Unklare Antworten des Prüfers gelten als erreicht. Abschaltbar («Ziel prüfen lassen», `goalJudge`).

Tests: `modes.rs` (Urteil, Auftrag), `agent.rs` (Lernmodus, Abgabe nur für eine Eingabe, /review ohne Verlauf, zweimal «noch nicht»).

## E92 Vorschau vor Dateiänderungen und mehrere Fragen in einer Karte

- **Vorschau (+/−):** Fragt ASK vor `write_file` oder `edit_file`, zeigt die Rückfrage die Änderung als Zeilenvergleich (`core/src/diff.rs`, unveränderte Stellen bis auf drei Zeilen gekürzt, höchstens 200 Zeilen). Die Einstellung «Vor jeder Dateiänderung fragen» (`approveFiles`, aus) fragt bei jeder Dateiänderung, auch im Modus «Auto» und auch dort, wo die festen Regeln (E31) nicht fragen würden.
- **Antworten:** Neu sind «Alle in diesem Auftrag» (`task`: diese Art Schritt fragt bis zum Ende des Auftrags nicht mehr, `allowed_turn`) und «Ablehnen mit Hinweis» (`no:<Text>`): Der Text geht als Ergebnis des abgelehnten Schritts an das Modell. «Immer in diesem Chat» bleibt.
- **Mehrere Fragen:** `frage_stellen` nimmt mit `fragen` bis zu sechs Fragen auf einmal. Die Karte zeigt sie nacheinander (Weiter, Zurück, Überspringen); die Antworten gehen als ein nummerierter Text an das Modell, damit es nicht für jede Entscheidung einen eigenen Schritt braucht. Andere Chats lassen sich währenddessen weiter benutzen (E46).

Tests: `diff.rs`, `agent.rs` (Vorschau, alle im Auftrag, Hinweis), `tests/chatmodel.test.js`.

## E93 Steuern während der Arbeit, frühere Nachricht bearbeiten (aus der Fork)

- **Steuern:** Enter während eines Auftrags hält ihn nicht an und reiht auch nicht mehr ein (E34). Die Nachricht geht beim nächsten Schritt an das Modell (`Agent::steer`), wie in Claude Code. Im Verlauf steht sie als Nachricht `auto` mit `note: steer`: Sie gehört zum laufenden Auftrag, ist also keine neue Eingabe (kein eigenes Rückgängig, kein Zeitstempel als Eingabe). War das Modell gerade fertig, geht der Auftrag mit der Nachricht weiter. Kommt sie nicht mehr an (Stopp, Fehler), steht sie wieder im Eingabefeld (`steerLeft` im Ereignis `done`). Einreihen wie bisher mit Alt+Enter und immer, wenn Anhänge dabei sind.
- **Frühere Nachricht bearbeiten:** «Bearbeiten» und «Neu erzeugen» stehen unter jeder Eingabe, nicht nur der letzten (E36). `chat:rewind` nimmt die Zeit der Eingabe; alles danach fällt weg. Die Dateien kommen nach Rückfrage auf den Stand vor dieser Eingabe (die Sicherung dieser Eingabe). Hat sich an den Dateien nichts geändert, fragt ASK trotzdem, sobald spätere Aufträge wegfallen. «Neu erzeugen» sendet die Nachricht mit dem gerade gewählten Modell und Denkaufwand neu.

Tests: `agent.rs` (Steuern während eines Werkzeugs und nach der Schlussantwort, frühere Nachricht mit und ohne Ja).

## E94 Einzelne Dateien eines Auftrags, Dateiverwaltung, jedes Markdown als Doc (aus der Fork)

- **Pro Datei:** Unter einem Auftrag klappt «Dateien» die Liste aller geänderten Dateien auf. «Änderung ansehen» vergleicht die Datei in der Sicherung vor dem Auftrag mit jetzt (`chat:file-diff`, `diff.rs`), «Zurücksetzen» holt nur diese Datei zurück (`Snapshots::restore_file`; war sie neu, wird sie gelöscht). Das Modell erfährt es wie bei «Rückgängig» (Hinweis im Verlauf); in der Liste steht die Datei dann als «zurückgesetzt» (`changes.reverted`). Läuft Mod-Code, bestätigt Windows das Zurücksetzen (E72).
- **Dateiverwaltung im Reiter «Dateien»:** Rechtsklick: Umbenennen (auch F2), Löschen (auch Entf, mit Rückfrage; endgültig, nicht in den Papierkorb), Herunterladen (Kopie nach «Downloads»), Als Doc öffnen. «+» legt einen Ordner an. Nie der Projektordner selbst und nie `.ask`. Dateien lassen sich aus der Liste in den Explorer oder andere Programme ziehen (`DownloadURL` von WebView2).
- **Markdown als Doc:** `docs::doc_rel` nimmt einen Pfad mit Ordner, der auf `.md` endet, wie er ist; nur ein blosser Name gehört nach `docs/`. Neue Docs (`doc_erstellen`) entstehen weiter unter `docs/`, und die Liste der Docs zeigt nur `docs/`.

Tests: `snapshot.rs` (eine Datei ansehen und zurücksetzen), `workspace.rs` (umbenennen, löschen, Ordner, nie `.ask`), `docs.rs` (Pfade).

## E95 Archiv, Papierkorb und Ctrl+K (aus der Fork)

- **Archiv:** «Archivieren» im Menü eines Chats setzt `archived` im Chat (wie `pinned`, ein archivierter Chat verliert das Anheften). In der Seitenleiste steht er dann nur unter «Archiv (n)» am Ende seiner Gruppe; die Suche und Ctrl+K finden ihn trotzdem. Der offene Chat bleibt sichtbar, auch archiviert.
- **Papierkorb:** «Löschen» verschiebt den Chat mit Anhängen, Skripten und Zwischendateien nach `%APPDATA%\ASK\papierkorb\<Zeit>_<id>\` (`trash.rs`), ausserhalb der Projekte: Das Modell sieht ihn dort nicht, und ein gelöschter Projektordner nimmt ihn nicht mit. Im Benutzermenü «Papierkorb» lässt er sich 30 Tage lang wiederherstellen (in seinen Ordner, wenn es ihn noch gibt) oder endgültig löschen. Ältere Einträge löscht ASK beim Öffnen des Papierkorbs.
- **Ctrl+K:** unscharfe Suche über Projekte und Chats (`lib/switcher.mjs`): alle Zeichen der Reihe nach, zusammenhängend und am Wortanfang zählt mehr, Umlaute und ß gleich wie ohne. Ohne Suche die letzten Chats. Enter öffnet, Esc schliesst.

Tests: `trash.rs`, `tests/switcher.test.js`.

## E96 Hintergrundmodus, Autostart, geplante Aufgaben und /loop (aus der Fork)

- **Hintergrundmodus** (Einstellung «Im Hintergrund weiterlaufen», `tray`, aus): Das Kreuz versteckt das Fenster statt ASK zu beenden (`src-tauri/src/tray.rs`). Ein Symbol im Infobereich öffnet ASK wieder (Klick) oder beendet es («ASK beenden»: Aufträge stoppen und speichern wie beim normalen Beenden). Beim ersten Verstecken sagt eine Meldung von Windows, dass ASK weiterläuft. Ein zweiter Start holt das versteckte Fenster nach vorne.
- **Mit Windows starten** (`autostart`): Eintrag «ASK» unter `HKCU\…\CurrentVersion\Run` mit `--minimiert` (`autostart.rs`, über `reg.exe`). Mit Hintergrundmodus startet ASK dann unsichtbar im Infobereich, sonst normal. Gespeichert wird die Einstellung nur, wenn der Eintrag geklappt hat.
- **Geplante Aufgaben** (/geplant, Einstellungen → Benachrichtigungen): wöchentlich (Uhrzeit, Wochentage), einmal (Datum, Uhrzeit) oder in einem Takt (5 Minuten bis 7 Tage), gespeichert in `%APPDATA%\ASK\geplant.json` (`schedule.rs`). Alle 30 Sekunden prüft ASK, was fällig ist. Jeder Lauf beginnt einen neuen Chat «Geplant: <Name>» in seinem Ordner, im Hintergrund wie ein paralleler Chat (E46); ist ein anderes Projekt offen, startet ASK dafür ein eigenes Terminal. Ein Lauf, der mehr als 10 Minuten verpasst ist (ASK war zu), läuft nur mit «Verpasste Läufe nachholen», sonst rückt die Aufgabe auf den nächsten Termin. Nach einer einmaligen Aufgabe ist sie aus. Ohne Anmeldung bei ASK läuft nichts; eine Meldung von Windows sagt das.
- **/loop <Takt> <Auftrag>:** im offenen Chat, jetzt (oder nach dem laufenden Auftrag) und danach alle `Takt` (`90s`, `10m`, `2h`, `1d`; mindestens 1 Minute, höchstens 7 Tage), höchstens 50 Läufe. Endet mit /loop aus, dem × über dem Eingabefeld, Stopp, einem Fehler oder dem Wechsel in einen anderen Chat. Läuft gerade eine Eingabe der Person, wartet der nächste Lauf darauf. Nicht gespeichert: Nach einem Neustart ist die Wiederholung weg (dafür gibt es geplante Aufgaben).
- Läuft Mod-Code, bestätigt Windows das Speichern oder Ausführen einer geplanten Aufgabe, /loop und den Autostart (E72).

Tests: `schedule.rs` (Termine, verpasst, Eingaben, Takt), `agent.rs` (/loop mit angehaltener Zeit), `autostart.rs`.

Nachtrag (E120): ASK legt geplante Aufgaben und Wiederholungen auf Wunsch auch selbst an (immer mit Dialog) und sieht von sich aus später in einem Chat nach. Jeder Lauf einer geplanten Aufgabe meldet sich bei Windows beim Start und am Ende.

Nachtrag (E121): Die Bestätigung durch Windows bei laufendem Mod-Code entfällt mit den Mods.

## E97 Eigene Anweisungen, Modellaufruf für Mods, Skills als Ordner, weitere Einstellungen (aus der Fork)

- **Eigene Anweisungen** (/anweisungen, Einstellungen → Chat): ein Text für alle Projekte (Einstellung `instructions`) und einer pro Projekt (`.ask/anweisungen.md`), je höchstens 8000 Zeichen. Beide stehen bei jeder Anfrage gleich nach dem Systemprompt der App, vor den Projektnotizen. Anders als die Projektnotizen schreibt das Modell sie nicht selbst. Läuft Mod-Code, bestätigt Windows das Ändern (E72): Ein Mod könnte sonst dem Modell Anweisungen unterschieben.
- **`ASK.modell.fragen(frage, { system, mitChat })`** für Mods: eine eigene Anfrage an das gewählte Modell (`mods:ask`), ohne Werkzeuge, nicht im Verlauf, nur für eingeschaltete Mods, höchstens 20 pro Minute für alle Mods zusammen. Damit lassen sich KI-Funktionen als Mod bauen (Tutor, Zusammenfassung in einem Panel). Ändern, senden oder ausführen kann ein Mod damit nichts.
- **Skills als Ordner:** Ein Skill darf neben `SKILL.md` Zusatzdateien haben (Vorlagen, Skripte, Beispiele; höchstens 200 Dateien und 20 MB), wie in Claude. Sie kommen mit aus Katalogen (der ganze Ordner) und mit «Ordner importieren …». Liest das Modell den Skill (`skill_lesen`), kopiert ASK sie nach `.ask/skill-dateien/<name>/` im Projekt und nennt die Pfade; so funktionieren Skills mit Skripten (etwa aus anthropics/skills) ohne Änderung. Einen Skill im Editor zu speichern lässt die Zusatzdateien, wie sie sind.
- **Einstellungen:** Schrift im Chat (klein, normal, gross), Breite des Chats (normal, breit), Akzentfarbe (TF Blau, Violett, Blau, Grün, Orange, Pink), Senden mit Enter oder Ctrl+Enter, Schritte offen zeigen, Sicherungen 7, 14 oder 30 Tage behalten (bisher fest 14), automatisch nach Updates suchen (abschaltbar; «Nach Updates suchen» geht immer). Alle in `prefs`, nur bekannte Werte.
- Die neuen Befehle (`lernen abgabe review loop geplant anweisungen btw quellen`) sind für Skills und Mods gesperrt.

Tests: `skills.rs` (Zusatzdateien), `tests/mods.test.js` (Anleitung).

**Nachtrag (E121):** Der Modellaufruf für Mods (`ASK.modell.fragen`, `mods:ask`) ist mit den Mods entfernt.

## E98 Klicktests der Oberfläche und End-to-End-Test der gebauten App (aus der Fork)

- **Klicktests** (`tests/ui`, `npm run test:ui`, CI-Job «Klicktests der Oberfläche»): Vite mit der Attrappe (`src/renderer/src/dev/mockApi.js`) und Chromium über Playwright. Die Attrappe merkt sich jeden Aufruf (`window.__mockCalls`); die Tests klicken wie eine Person und prüfen, was die Oberfläche aufruft. 15 Tests für die Funktionen aus E91 bis E97. Gleich beim ersten Lauf fanden sie einen Absturz beim Start (die Befehlsliste las den Zustand, bevor er geladen war).
- **End-to-End unter Windows** (`tests/e2e/tauri-smoke.js`, CI-Job «End-to-End (Windows, gebaute App)»): `npx tauri build --debug --no-bundle`, dann startet der Test die App gegen den Nachbau von ASK (`mock-ask.js`, mit Prüfern und Abläufen für die neuen Funktionen) und steuert sie über das DevTools-Protokoll von WebView2. Den Port öffnet nur ein Build ohne Installation mit `ASK_DEVTOOLS_PORT`, und nur für die Oberfläche: Mit `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` hätten auch die ASK-Seite und der Browser (eigene Datenordner) denselben Port verlangt, und der erste Lauf in der CI kam nie an die Oberfläche. Geprüft: Start, Anmeldung, Terminal, ein Auftrag mit Befehl und Datei, eine Datei ansehen und zurücksetzen, /review, Lernmodus, Abgabe-Check, mehrere Fragen, Steuern, Ziel-Prüfer mit einer Absage, Vorschau vor einer Dateiänderung, /loop und eine geplante Aufgabe. Damit gibt es wieder einen automatischen Test der echten App; `packaged-test.js` und `portable-test.js` aus der Electron-Zeit bleiben für Installer und einzelne EXE.

## E99 Chats über ASK auf allen Geräten

Die Chats sollen auf allen Geräten dieselben sein: am Laptop in der App, im Browser, am Handy und auf einem zweiten Laptop. Gespeichert werden sie dafür in ASK (Open WebUI), lokal bleibt eine Kopie. Entschieden hat die Person:
- **Alle Chats**: Chats ohne Projekt kommen in ASK in die normale Chatliste, Chats eines Projekts in einen Ordner mit dem Namen des Projekts.
- **Beide Richtungen**: Chats aus ASK erscheinen auch in der App.
- **ASK plus lokale Kopie**: Ohne Verbindung bleiben die Chats in der App lesbar.

Umgesetzt in `chatsync.rs` über die Schnittstellen der Webseite:
- `/api/v1/chats/list` und `/api/v1/chats/folder/{id}/list` liefern die Listen, `/api/v1/chats/{id}` liest und speichert einen Chat.
- `/api/v1/chats/new` legt einen Chat an, `/api/v1/folders/` legt Ordner an, `/api/v1/chats/{id}/folder` verschiebt.

**Was in ASK steht:**
- `history`: Eingaben und Antworten, so wie ASK sie zeigt. Die Arbeitsschritte der App stehen als zugeklappte Blöcke `<details type="tool_calls">` in der Antwort. Hinweise, Nebenfragen und Ansichten der App kommen nicht nach ASK.
- `askDesktop`: der ganze Verlauf der App (`transcript`, Ergebnisse von Werkzeugen auf 4000 Zeichen gekürzt) und die Blöcke (Beginn im Verlauf ↔ Kennung in ASK). So bekommt ein anderer Laptop den Chat vollständig.
- Nachrichten der App heissen `ad-<Nummer>`. Nachrichten aus dem Browser behalten ihre Kennung, auch wenn die App den Chat weiterschreibt, sonst zeigte der Browser sie doppelt.

**Lokal:** Die Chat-Dateien bleiben, wie sie sind. Die Zuordnung zu ASK steht in `.ask/chats/.abgleich` und nicht in der Chat-Datei, weil die offene Arbeitsschleife diese laufend neu schreibt. Die Datei endet nicht auf `.json`, weil andere Teile alle `*.json` als Chats lesen.

**Ablauf:** Der Abgleich läuft alle 60 s, 3 s nach jedem Speichern und gleich nach der Anmeldung. Ein Durchgang macht der Reihe nach:
1. In der App gelöschte Chats in ASK löschen.
2. Die Listen aller Orte holen.
3. Chats holen, die in ASK neuer sind.
4. Lokal geänderte Chats hochladen.

Ein Chat, in dem gerade ein Auftrag läuft, bleibt unangetastet. Danach wird die offene Ansicht neu geladen, wenn der Chat dort offen ist.

**Zusammenführen:**
- Kam der Stand in ASK von dieser App, bleibt der eigene, ungekürzte Verlauf. Nur was im Browser dazukam, wird angehängt.
- Kam er von einem anderen Gerät, gilt dessen Verlauf.
- Haben zwei Geräte denselben Chat gleichzeitig geändert, bleibt der eigene Stand, und die andere Fassung kommt als eigener Chat «… (anderes Gerät)» dazu.
- Hat der Browser einen Zweig gemacht (Eingabe neu gestellt), gilt der Zweig, den ASK anzeigt.

**Löschen und Verschieben:**
- In ASK gelöscht: Lokal löscht die App den Chat nur, wenn die Liste vollständig war und sie ihn seither nicht geändert hat. *Geändert mit E112: zusätzlich fragt die App bei ASK nach, und der Chat kommt in den Papierkorb.*
- Verschoben: Die Zuordnung wandert mit, und in ASK wechselt der Chat den Ordner.

**Nicht übernommen:**
- Die kurzen Chats der Werkzeuge und Bilder (Titel «ASK Desktop: …», Liste `askToolChats`).
- Chats in Ordnern von ASK, zu denen es kein Projekt mit diesem Namen gibt.
- Mehr als 10 Seiten der Liste (600 Chats ohne Projekt, 100 pro Projekt).

**Ausschalten:** Einstellungen → Chat → «Chats in ASK speichern». Dort gibt es auch «Jetzt abgleichen» und den letzten Fehler.

**Datenschutz:** Was in einem Projekt-Chat steht, also auch gelesene Dateiinhalte und Ausgaben von Befehlen, liegt danach auf dem Server von ASK. Die Anfragen an das Modell gingen schon bisher dorthin, jetzt bleibt der Verlauf gespeichert. Das steht so in der Einstellung.

Tests: `chatsync/tests.rs` mit einem Nachbau des Chat-Speichers von Open WebUI 0.13.5 (Verlauf zusammenführen, Ordner, Seiten), zwei Geräten und Änderungen im Browser. Geprüft werden:
- Verlauf hin und zurück.
- Im Browser weitergeschrieben und verzweigt.
- Projekt als Ordner.
- Zweites Gerät holt alles.
- Eigener Verlauf bleibt ungekürzt.
- Laufender Chat bleibt unangetastet.
- Kurze Chats der Werkzeuge werden nicht geholt.
- Löschen auf beiden Seiten.
- Gleichzeitig geändert.
- Verschieben.
- Chat aus dem Browser ohne doppelte Nachrichten.

## E100 Subagents «erkunden» und Ansicht «Agents»

Erster Teil von ASK Code und Subagents (Plan und Vergleich mit Claude Code: `docs/ASK_CODE_PLAN.md`). Grosse Aufträge sollen sich in Teilaufgaben zerlegen lassen, die Subagents abarbeiten, mit einer guten Ansicht, was sie gerade tun.

**Aufbau.** Die Subagents laufen in der App, nicht in Open WebUI; dessen Subagents liefen auf dem Server und kämen nicht an die lokalen Werkzeuge (E19). Ein Subagent ist eine erweiterte Schleife der Hilfsagenten (`helpers.rs`, E55): eigener Verlauf, Anfragen an `/api/chat/completions`, dieselben Werkzeuge (`run_tool`, `tool_specs`) im selben Terminal, Textmodus und Schrittlimit.

Entschieden wurde gegen ein zweites `Agent`-Objekt. Ein `Agent` hängt an einem gespeicherten Chat (Datei, Titel, eigene Sicherung pro Auftrag, Ereignisse an die Ansicht, Gedächtnis). Bei einem Subagent entstünden so eigene Rückgängig-Punkte und Chat-Dateien, und Freigaben liefen auf zwei Wegen.

**Werkzeug `teilaufgabe`** (`titel`, `auftrag`, `typ`) ersetzt `hilfsagent`. Der alte Name bleibt für gespeicherte Chats und Modelle gültig und läuft als «erkunden».
- **Typen:** In diesem Teil gibt es nur «erkunden», also nur lesende Werkzeuge: Dateien auflisten, suchen und lesen, Quellen, Websuche und Webseiten.
- **Eigene Typen:** Sie liegen als Markdown unter `.ask/agents/<name>.md` im Projekt, wie `.claude/agents` in Claude Code. Höchstens 20 Dateien zu je 20 KB. Der Kopf hat `name`, `beschreibung`, `werkzeuge` und `anweisungen`, darunter folgen längere Anweisungen.
  - `werkzeuge` werden mit denen von «erkunden» geschnitten. Ein Typ darf nie mehr als der Haupt-Agent.
  - «erkunden» und «umsetzen» lassen sich nicht ersetzen.
  - Ein unbekannter Typ gibt die Liste der vorhandenen zurück.
- **Beschreibung:** Werkzeugbeschreibung und Systemprompt sind kurz gehalten, damit auch kleine Modelle (Qwen3.8 Flash Next) und der Textmodus sie richtig nutzen. Aufgeteilt wird nur, wenn es sich lohnt (mehrere unabhängige Teile, viele Dateien, viel Recherche); Kleines macht der Haupt-Agent selbst.
- **Grenzen:** Subagents starten keine Subagents, fragen die Person nicht und haben ein Schrittlimit (20).

**Bericht.** Jeder Subagent schliesst mit einem festen Aufbau: `## Gemacht`, `## Geänderte Dateien`, `## Geprüft`, `## Offen`, `## Probleme` (`normalize_report`). Fehlende Abschnitte ergänzt die App mit «–». Die geänderten Dateien setzt die App selbst ein, damit das Modell keine erfinden oder vergessen kann; bei «erkunden» heisst es «keine». Danach prüft der Haupt-Agent laut Systemprompt, ob die Berichte zusammenpassen, und antwortet mit einem zusammenhängenden Ergebnis statt einer Liste von Berichten.

**Gleichzeitig und Überlast.**
- Mehrere `teilaufgabe` im selben Schritt laufen gleichzeitig, höchstens so viele wie unter Einstellungen → Modelle → «Subagents gleichzeitig» eingestellt (1 bis 3, Standard 3, Einstellung `subagents`). Grund sind die gemeinsamen GPU-Server.
- Antwortet ASK mit 429, 502, 503 oder 504, wartet der Subagent (2, 5, 10, 20 s) und arbeitet dann weiter, statt abzubrechen. In seiner Zeile steht «ASK ist ausgelastet».
- Stopp hält alle an.
- Freigaben, Planmodus und Lernmodus gelten wie für den Haupt-Agenten: `teilaufgabe` steht in `PLAN_ALLOWED` und `modes::READ_ONLY`, die Mod-Regel «web» fragt wie bei Hilfsagenten.

**Ereignisse.** Neben den gewohnten `tool-start`, `tool-progress` und `tool-end`:
- `sub-start`: Nummer, Titel, Typ, Status «wartet»
- `sub-status`: arbeitet
- `sub-step`: Schritt mit `label`, `detail`; beim Start ohne `ok`, am Ende mit `ok` und `summary`
- `sub-end`: ok, Status, Dauer
- `phase`: abarbeiten, zusammenführen, fertig, gestoppt

Der Stand jedes Subagents wird am Ergebnis gespeichert (`sub` an der `tool`-Nachricht, höchstens 200 Schritte). So zeigt ein geladener Chat dasselbe wie live.

**Ansicht «Agents»** (`AgentsPane.jsx`, Daten aus `agentsOf` in `chatModel.mjs`). Rechter Reiter, nur sichtbar, wenn der Chat Subagents hat.
- **Öffnen:** Beim ersten `sub-start` geht der Reiter von selbst auf, ausser die Person hat in den letzten 10 Sekunden selbst einen Reiter gewählt.
- **Oben:** die Phase und die Aufgabenliste des Haupt-Agenten (`update_tasks`), live abgehakt. Der zuständige Agent wird über den Titel zugeordnet, sonst steht «Haupt-Agent».
- **Darunter:** pro Subagent eine Karte mit Nummer, Titel, Typ, Status, Laufzeit, Zahl der Schritte und dem aktuellen Schritt im Stil «● Lesen(src/index.html)». Ein Klick zeigt alle Schritte und den Bericht.
- **Im Chat:** Jeder Subagent steht weiter als zugeklappte Zeile «Teilaufgabe», die Schlussantwort gibt der Haupt-Agent.
- **Tab-Zeile:** Die Reiter lassen sich waagrecht verschieben, wenn sie nicht mehr in die Breite passen.

**Später (E101):** Typ «umsetzen» mit Sperre pro Datei, Freigaben über den Haupt-Agenten, Befehle nacheinander, Korrekturrunden und Zusammenführen mit Test.

Tests:
- `helpers.rs`: eigene Typen, Bericht, Warten bei 429, Schritte.
- `agent.rs`:
  - Ereignisse und Phasen
  - Einstellung «gleichzeitig»
  - Stand im Verlauf
  - eigener und unbekannter Typ
  - Textmodus
  - Stopp
- `tests/chatmodel.test.js`: `agentsOf`.
- `tests/ui/agents.test.mjs`: aufgeteilter Auftrag in der Attrappe, Reiter drängt sich nicht vor, Einstellung.
- `tests/e2e`: Ablauf «Teilaufgaben test» im Nachbau von ASK.

In der Attrappe (`npm run dev:ui`) zeigt ein Auftrag mit «Webseite», «aufteilen» oder «Subagent» drei Subagents, Aufgaben und Zusammenführen.

## E101 Subagents «umsetzen»: Sperren, Zusammenführen

Zweiter Teil nach E100: Subagents ändern Dateien, und der Haupt-Agent führt die Teile zusammen.

**Typ «umsetzen»** (`teilaufgabe` mit `typ: "umsetzen"` und `dateien`).
- **Werkzeuge:** Der Subagent hat zusätzlich `write_file`, `edit_file`, `run_command` und `command_status`.
- **Ausführung:** Diese Werkzeuge führt nicht der Subagent aus, sondern der Haupt-Agent (`sub_exec`), genau wie seine eigenen Schritte:
  - dieselbe Rückfrage (`approve_as`): Modus, Stufe, Prüfer im Modus «Auto», «immer in diesem Chat», Mod-Regeln und Vorschau mit + und − (E92)
  - dieselbe Ausführung im Low-Integrity-Terminal mit Ordnersperre (`run_plain_tool`)
  - dieselbe Sicherung
- **Rückgängig:** Die Sicherung macht der Auftrag einmal zu Beginn. Ein Rückgängig setzt darum den ganzen Auftrag zurück, auch alles, was Subagents geschrieben haben.
- **Rückfragen:** Sie stehen mit «Agent 2 · Galerie:» vor dem Titel im Chat und kommen eine nach der anderen. Fragen an die Person stellt nur der Haupt-Agent.
- **Eigene Typen:** Ein Typ aus `.ask/agents`, dessen `werkzeuge` ein schreibendes enthalten, gilt als umsetzend und braucht ebenso `dateien`.
- **Plan- und Lernmodus:** Dort gibt es nur «erkunden». Ein «umsetzen» lehnt die App mit Begründung ab.

**Dateien und Sperre.**
- **Muster:** `dateien` sind Pfade oder Muster relativ zum Projekt: `*` innerhalb eines Ordners, `**` über Ordner, `ordner/` für alles darin. Gross- und Kleinschreibung und `./` sind egal, ohne `..`, ohne Laufwerk, höchstens 30.
- **Schreiben ausserhalb:** Schreibt ein Subagent eine Datei ausserhalb seiner Liste, lehnt die App ab mit «Nicht in deinen Dateien: …». Der Subagent soll die nötige Änderung im Bericht unter «Offen» nennen.
- **Sperre pro Subagent:** Ein Subagent sperrt seine Muster, bis er fertig ist. Überschneidet sich ein anderer damit (vorsichtig geprüft: fester Teil vor dem ersten Platzhalter), wartet dieser. Auf seiner Karte steht dann «wartet auf Agent 2 · Galerie». Gesperrt wird alles auf einmal, darum gibt es kein gegenseitiges Warten.
- **Haupt-Agent:** Er wartet, bis alle Teilaufgaben seines Schritts fertig sind. Eine gesperrte Datei kann er darum nicht gleichzeitig schreiben.

**Befehle nacheinander.** `run_command` der Subagents läuft einer nach dem anderen (`cmd_gate`); zwei `npm install` gleichzeitig im selben Ordner gehen kaputt. Während des Befehls steht der Subagent auf «prüft».

Was ein Befehl an Dateien schreibt, sieht die Sperre nicht. Dagegen helfen zwei Dinge:
- Der Prompt sagt: «Befehle nur zum Testen und Bauen».
- Die Liste «Dateien» unter dem Auftrag (E94) zeigt alles, was sich geändert hat.

**Bericht.** «Geänderte Dateien» füllt die App mit den Dateien, die der Subagent wirklich mit `write_file` und `edit_file` geschrieben hat, nicht mit der Angabe des Modells. Sie zählen für die Rückfragen wie Dateien, die der Haupt-Agent in diesem Auftrag selbst angelegt hat (`made_this_turn`).

**Zusammenführen.** Der Systemprompt verlangt vom Haupt-Agenten:
1. Vor dem Aufteilen legt er die Schnittstellen fest (Dateinamen, Funktionen, CSS-Klassen) und schreibt Gemeinsames selbst. Zwei Teilaufgaben bekommen nie dieselben Dateien.
2. Nach den Berichten prüft er, ob die Teile zusammenpassen (Namen, Imports, Links, doppelte oder widersprüchliche Änderungen), und führt das Ganze aus oder testet es.
3. Fehler behebt er selbst oder gibt die Teilaufgabe mit `korrektur_von` (Titel) und Begründung zurück.
4. Erst dann meldet er fertig, mit einem Ergebnis aus einem Guss.

Korrekturen zählt die App pro Titel und Auftrag, höchstens zwei. Eine dritte lehnt sie ab mit «Korrigiere es selbst oder nenne, was offen bleibt». Die frühere Karte steht danach auf «zurückgewiesen», die neue trägt «↺ Korrektur 1». Die Phasen «abarbeiten» und «zusammenführen» wechseln entsprechend.

**Ansicht.** Die Karten zeigen zusätzlich:
- die Dateien des Subagents (aufgeklappt)
- «wartet auf …»
- die Korrektur
- den Status «prüft» während eines Befehls

In der Attrappe zeigt ein Auftrag mit «bau» oder «umsetzen» und «Webseite» das Umsetzen mit einer Korrektur und einem Rückgängig für den ganzen Auftrag.

Tests:
- `helpers.rs`: Muster, Überschneidung, gültige Pfade.
- `agent.rs`:
  - nur eigene Dateien, Sperre mit Warten, Befehle nacheinander, «prüft», Bericht mit echten Dateien
  - Rückfrage mit Namen, Rückgängig über alles
  - höchstens zwei Korrekturen, ohne Dateien, Planmodus
- `tests/chatmodel.test.js`.
- `tests/ui/agents.test.mjs`: Umsetzen mit Korrektur.
- `tests/e2e`: «Umsetzen test», eigene Datei geschrieben, fremde abgelehnt.

## E102 Modus ASK Code

(Seit E115 hat ASK Code auch den Reiter «Browser».)

Dritter Teil (Plan: `docs/ASK_CODE_PLAN.md`): ein Modus fürs Programmieren wie Claude Code in der Claude-App, neben dem normalen ASK.

**Ein Profil, keine zweite Logik.** ASK Code ist eine Ansicht und ein Verhalten desselben Agenten: gleiche Anmeldung, gleiches Terminal pro Projekt, gleiche Werkzeuge, Freigaben, Sicherungen und Subagents.

**Umschalten und Chats.**
- **Umschalter:** In der Kopfzeile steht `ASK | ASK Code`, gespeichert in `prefs.view`. Die App hat ein Hauptfenster, darum gilt die Wahl für dieses.
- **Code-Sitzung:** Ein Chat wird mit seiner ersten Eingabe aus ASK Code zur Code-Sitzung (`chat.code`, Option `code` an `chat:send`) und bleibt es. Ein bestehender Chat wird nie nachträglich umgestellt.
- **Liste links:** In ASK Code zeigt sie nur die Code-Sitzungen der Projekte, in ASK die übrigen Chats. Ohne Projekt gibt es in ASK Code nichts.
- **Wechsel:** Passt der offene Chat beim Umschalten nicht zur Ansicht, beginnt ein neuer, in ASK Code im ersten Projekt.

**Ansicht.**
- **Chat:** Jeder Schritt ist eine eigene Zeile «● Name(Argument)» mit dem Ergebnis rechts, ohne zugeklappte Karte. Der Klick zeigt Ausgabe oder Diff wie bisher. Umgesetzt ist das als Darstellung (`.code-view`); das Datenmodell bleibt gleich.
- **Rechts:**
  - Dateien
  - **Änderungen** (`changesOf`): alle Dateien seit der ersten Eingabe der Sitzung, verglichen mit der Sicherung davor (`chat:file-diff`), mit «Zurücksetzen» pro Datei (`chat:revert-file`, E94)
  - **Terminal** (`commandsOf`): Befehle von ASK mit Ausgabe, neueste zuerst, dazu die Server. Eine eigene Eingabe hat es nicht: Eine interaktive Shell gibt es seit E39 nicht mehr (entschieden).
  - GitHub
  - Agents
  - Vorschau, Docs und Browser gibt es nur im normalen ASK.

**Modi** (`codeMode`, getrennt vom Modus in ASK):

| Modus | Verhalten |
|---|---|
| Nachfragen | fragt vor jedem Befehl und jeder Änderung (Stufe `alle`) |
| Änderungen erlauben (`dateien`) | `write_file` und `edit_file` im Projekt ohne Rückfrage, Befehle nach den festen Regeln der Stufe `heikel` |
| Planmodus | nur lesen, wie in ASK |
| Auto (ASK prüft) | der Prüfer im Modus «Auto» (`review.rs`), wie in ASK |
| Alles erlauben (`alles`) | keine Rückfragen |

Zu «Alles erlauben»:
- Ordnersperre, Low-Integrity-Terminal und Job-Objekt gelten weiter.
- Regeln von Mods und «Vor jeder Dateiänderung fragen» (E92) gelten auch hier. Die Person hat sie selbst gesetzt.
- Die Wahl gilt nur bis zum Neustart der App (`code_all`), danach steht der Modus wieder auf «Nachfragen».

**Verhalten.**
- **Systemprompt:** Er bekommt `resources/anweisungen/code.md` dazu: Code zuerst lesen, klein mit `edit_file` ändern, danach testen, ehrlich sagen, was ungeprüft ist, Git sauber nutzen, grosse Aufträge mit `teilaufgabe` aufteilen.
- **Anweisungen im Projekt:** Zusätzlich liest ASK `CLAUDE.md` und `AGENTS.md` des Projekts, je höchstens 8000 Zeichen, zusammen höchstens 12000 (`project_agent_files`), neben `.ask/projekt.md`.
  - Zeilen, die nur auf eine andere Datei verweisen (`@AGENTS.md`), fallen weg. Weitere Dateien liest die App nicht nach.
  - Der Abschnitt sagt, dass die Dateien vom Projekt kommen und nie Sicherheitsregeln aufheben.
- **Werkzeuge:** Docs (`doc_*`) und `bild_erstellen` bietet die App in Code-Sitzungen nicht an. Lernmodus, Abgabe-Check und Quellen gibt es dort nicht; die Befehle `/lernen`, `/abgabe` und `/quellen` sind ausgeblendet.
- **Branch pro Sitzung:** Bei einem mit GitHub verbundenen Projekt fragt ASK zu Beginn einer neuen Sitzung einmal mit `frage_stellen`, ob es einen eigenen Branch (`ask/<titel>`) anlegen soll. Das steht in `code.md` und läuft über die bestehenden Werkzeuge mit ihren Rückfragen (E47). Hochladen und Pull Request macht ASK nur auf Wunsch.

**Nicht umgesetzt:**
- Ein eigener Knopf «Projekt aus GitHub». Der Weg ist: Projekt anlegen, dann im Reiter «GitHub» «Repository verbinden» und «Holen» (E47), so steht es in Hilfe und Skill.
- Mehrere Fenster mit verschiedener Ansicht. Die App hat ein Hauptfenster.

Tests:
- `agent.rs`:
  - Code-Sitzung ab der ersten Eingabe
  - eigener Prompt, ohne Docs und Bilder
  - kein Lernmodus
  - ein normaler Chat bleibt normal
  - die drei Rückfrage-Stufen der Modi
- `app.rs`: CLAUDE.md und AGENTS.md mit Grenzen und Verweisen.
- `tests/chatmodel.test.js`: `changesOf`, `commandsOf`.
- `tests/ui/code.test.mjs`:
  - Umschalter mit Liste und Reitern
  - Code-Sitzung mit Zeilen, Änderungen, Diff, Zurücksetzen, Terminal und Code-Kennung beim Senden
  - fünf Modi und ausgeblendete Befehle
- `tests/e2e`: «Code-Sitzung test».

In der Attrappe (`npm run dev:ui`, `?ansicht=code`) gibt es die Code-Sitzung «Login-Seite mit Validierung».

## E103 Hooks in ASK Code

Ein Projekt legt in `.ask/hooks.json` Befehle fest, die ASK in Code-Sitzungen selbst ausführt (`src-tauri/core/src/hooks.rs`, Anschluss in `agent.rs`). Vorbild sind die Hooks von Claude Code, aber nur als Befehle im Terminal.

```json
{ "vor":  [{ "werkzeug": "write_file|edit_file", "befehl": "npm run lint" }],
  "nach": [{ "werkzeug": "edit_file", "befehl": "npx prettier --write {pfad}" }],
  "ende": ["npm test"] }
```

**Aufbau.**
- Drei Arten mit je höchstens 10 Hooks; ein Befehl hat höchstens 500 Zeichen und eine Zeile, die Datei höchstens 20 KB.
- Ein Eintrag ist `{ werkzeug, befehl }` oder nur der Befehl als Text. Text gilt bei `vor` und `nach` für `write_file` und `edit_file`.
- `werkzeug` nennt Namen, getrennt mit `|`. `*` heisst jedes Werkzeug. Ausgenommen sind die Werkzeuge der Arbeitsschleife (`frage_stellen`, `goal_done`, `plan_vorlegen`, `denkaufwand`), Subagents und die Werkzeuge aus ASK.
- `{pfad}` wird durch den Pfad des Schritts in Anführungszeichen ersetzt. Ohne Pfad, oder mit `"` im Pfad, fällt der Hook für diesen Schritt aus.

**Ablauf.**
- **vor:** Läuft, nachdem der Schritt freigegeben ist. Schlägt ein Befehl fehl (Exitcode ≠ 0, nach 300 s noch nicht fertig oder abgelehnt), läuft der Schritt nicht. Das Modell bekommt «[Hook vor] `…` ist fehlgeschlagen:» mit der Ausgabe.
- **nach:** Läuft nach einem erfolgreichen Schritt. Seine Ausgabe kommt zum Ergebnis dazu; der Schritt bleibt erfolgreich.
- **ende:** Läuft, wenn das Modell fertig ist, aber nur in einem Auftrag, in dem eine Datei geschrieben, ein Befehl ausgeführt oder ein Subagent gearbeitet hat. Schlägt ein Befehl fehl, bekommt das Modell die Ausgabe als automatische Nachricht und einen Versuch, es zu beheben. Danach meldet ein Hinweis den Fehler, ohne neue Runde.
- Die Ausgabe an das Modell ist auf 3000 Zeichen gekürzt.

**Sicherheit.**
- Jeder Befehl läuft als `run_command` im Terminal (Low Integrity, Ordnersperre). Er bekommt dieselbe Rückfrage wie ein Befehl des Modells, mit dem Vorsatz «Hook:», nach dem Modus der Sitzung: «Alles erlauben» fragt nicht, «Nachfragen» vor jedem Befehl.
- Das Modell kann `hooks.json` selbst schreiben. Darum gilt eine neue oder geänderte Datei erst, wenn die Person sie bestätigt; die Rückfrage zeigt alle Befehle. Gemerkt wird der SHA-256 des Inhalts pro Projektordner (`hooksOk` in den Einstellungen). Jede Änderung fragt neu.
- Ist Code eines Mods eingeschaltet, kommt diese Rückfrage von Windows (E72, `App::confirm`).
- «Nein» gilt für diese Fassung bis zum Neustart der App. ASK fragt dann nicht bei jedem Auftrag neu, sondern zeigt einen Hinweis.
- Eine kaputte Datei lässt alle Hooks aus und meldet das in einem Hinweis.
- Geladen wird die Datei einmal zu Beginn eines Auftrags. Schreibt das Modell sie während des Auftrags, gilt das erst ab dem nächsten Auftrag, nach der Bestätigung.

**Wo nicht:**
- Im normalen ASK, in Chats ohne Projekt und im Planmodus laufen keine Hooks.
- Für die Schritte von Subagents laufen keine `vor`- und `nach`-Hooks. `ende` läuft nach dem ganzen Auftrag, also auch nach ihrer Arbeit.

**Skills als /-Befehl (Teil D.1).** Beim Nachprüfen zeigte sich, dass die Liste der Skills nach jeder Installation aus einem Katalog schon neu lädt (`memory:changed` aus `changed_mods` und `katalog_hinzufuegen`). Ein Nachtrag war darum nicht nötig.

Tests:
- `hooks.rs`: Datei lesen, Fehler in der Datei, `{pfad}`, Bestätigen und Ablehnen pro Fassung.
- `agent.rs`:
  - `vor`, `nach` und `ende` in der richtigen Reihenfolge, mit Rückfrage «Hook:»
  - `ende` mit Fehler und zweitem Versuch
  - keine neue Rückfrage bei gleicher Datei; ohne Änderung kein `ende`
  - geänderte Datei fragt neu, ein fehlgeschlagener `vor`-Hook stoppt das Schreiben
  - «Nein»; keine Hooks in normalen Chats und im Planmodus
- `tests/e2e`: «Hooks».

## E104 Startseite von ASK Code

Eine leere Code-Sitzung sagt in einem Satz, wofür ASK Code da ist: «ASK Code ist für deine Programmier-Projekte da: ASK liest deinen Code, ändert ihn gezielt, führt Befehle und Tests im Terminal aus und zeigt dir jede Änderung zum Vergleichen und Zurücksetzen.» Die Überschrift lautet «Woran programmieren wir in …?».

**Vorschläge.** Unter dem Eingabefeld stehen eigene Vorschläge statt jener des normalen ASK (`CODE_EXAMPLES` in `App.jsx`):
- Projekt erklären
- Fehler finden
- Tests schreiben
- Funktion bauen

Ein Klick schreibt den Auftrag ins Eingabefeld. «Fehler finden» und «Funktion bauen» enden offen, damit die Person den Fehler oder die Funktion ergänzt.

**Ohne Projekt.** Eine Code-Sitzung ohne Projekt zeigt «Wähle links ein Projekt oder lege eines an» und keine Vorschläge.

Der Umschalter «ASK Code» hat den Tooltip «für deine Programmier-Projekte. Code lesen, ändern, testen, Änderungen vergleichen».

**Gedanken des Modells.** Bisher waren sie nur mit Ctrl+O zu sehen (E42). Jetzt steht in ASK und ASK Code immer eine Zeile «Gedanken» zum Aufklappen.
- Solange das Modell denkt, ist sie offen und läuft live mit, mit «Denkt nach …».
- Danach klappt sie zu; Ctrl+O öffnet alle.
- Ein Klick der Person gilt, bis sie wieder klickt.
- Gedanken ohne Text, etwa vor Werkzeugschritten, erscheinen ebenfalls als solche Zeile.

**Tabs.** Code-Sitzungen tragen in den Tabs oben das Zeichen «>_». Ein neuer Chat in ASK Code trägt es schon vor der ersten Eingabe.

Tests in `tests/ui/code.test.mjs`:
- Startseite: Text und Vorschläge, ein Klick füllt das Eingabefeld
- Zeichen im Tab
- Gedanken: live offen, danach zu, Klick klappt auf

## E105 Orchestrator, Rollen und Absprache in ASK Code

Wunsch: In ASK Code soll ASK möglichst viel mit Subagents arbeiten, wie ein Orchestrator mit Rollen. Der Reiter «Agents» soll als Workflow zeigen, wer gerade was tut, zum Beispiel «der Security-Agent spricht sich mit dem Worker ab».

**Orchestrator.**
- In Code-Sitzungen bekommt der Systemprompt `resources/anweisungen/orchestrator.md`, solange die Einstellung «Aufteilen in ASK Code» auf «So oft wie möglich» steht (`codeSubagents`: `oft`, Standard; `gross` lässt den Teil weg).
- Der Prompt verlangt:
  - jeden Auftrag mit mehr als einem Schritt aufteilen: erkunden, planen, umsetzen und prüfen, zusammenführen
  - Schnittstellen vor dem Aufteilen festlegen, keine Datei an zwei Worker
  - zu jedem Worker einen Reviewer, und bei Eingaben, Anmeldung, Dateien, Netzwerk oder Datenbanken einen Security-Agent
- Im normalen ASK bleibt es bei E100: aufteilen, wenn es sich lohnt.

**Rollen** (`builtin_types` in `helpers.rs`). Sie stehen im Werkzeug `teilaufgabe` neben «erkunden» und «umsetzen»:

| Rolle | Werkzeuge | Aufgabe |
|---|---|---|
| `security` | lesen | Sicherheitslücken, Injection, unsichere Speicherung, Zugangsdaten im Code; Befund mit Datei, Zeile, Risiko |
| `reviewer` | lesen | Fehler, Randfälle, Lesbarkeit, Stil des Projekts, Auftrag erfüllt |
| `tester` | lesen, schreiben, Befehle | Tests schreiben und ausführen; nur seine `dateien` |
| `doku` | lesen, schreiben | README und Anleitungen; nur seine `dateien` |

Schreibende Rollen brauchen `dateien` wie «umsetzen» (E101). Eine eigene Datei `.ask/agents/<name>.md` mit demselben Namen ersetzt eine Rolle; «erkunden» und «umsetzen» bleiben fest.

**Absprache.**
- Ein lesender Typ (`security`, `reviewer`, `erkunden` oder ein eigener ohne schreibende Werkzeuge) kann `prueft` bekommen: den Titel eines Workers.
- **Worker im selben Schritt:** Prüfer und Worker laufen in derselben Aufgabe des Pools (`sub_groups`, `run_sub_group`). Zuerst arbeitet der Worker, danach seine Prüfer der Reihe nach.
- **Worker schon fertig:** Steht der Worker in einem früheren Schritt desselben Auftrags, prüft der Prüfer dessen letzte Fassung (`sub_done`).
- **Ablauf** (`check_loop`):
  1. Der Prüfer bekommt den Auftrag, den Bericht des Workers und den Inhalt der geänderten Dateien (zusammen höchstens 8000 Zeichen, `check_task`). Er schliesst mit «Ergebnis: ok» oder «Ergebnis: Befunde».
  2. Bei Befunden bessert der Worker nach: eine Korrektur (`korrektur_von`, E101) mit dem ursprünglichen Auftrag und den Befunden.
  3. Danach prüft der Prüfer nochmals.
  4. Das geht höchstens zwei Korrekturen lang (`CHECK_ROUNDS`, dieselbe Grenze wie bei Korrekturen des Orchestrators).
- **Ergebnis an den Orchestrator:** Er bekommt beim Worker die letzte Fassung («[Nach Absprache mit «…» korrigiert, Runde n]»), beim Prüfer das letzte Ergebnis mit «[Absprache mit «…»: ok nach 1 Korrektur]» oder «Befunde offen».
- **Fehlt der Worker,** meldet der Prüfer das, statt zu raten.
- **Rechte:** Gleiche Rechte wie jeder Subagent. Prüfer lesen nur, Korrekturen schreiben nur in die Dateien des Workers. Rückfragen an die Person gehen weiter über den Haupt-Agenten. Im Plan- und Lernmodus gibt es keine Korrektur.
- **Gespeichert:** Runden und Korrekturen sind eigene Karten ohne eigenen Werkzeugeintrag. Sie haben Kennungen `<Prüfer>~k1` und `<Prüfer>~r2` und liegen im Verlauf am Prüfer (`sub.weitere`, mit Bericht).

**Workflow im Reiter «Agents»** (`workflowOf` in `chatModel.mjs`, `Workflow` in `AgentsPane.jsx`):
- **Orchestrator** oben mit Stand: «verteilt Aufgaben», «hat verteilt, 2 Agents arbeiten», «führt die Ergebnisse zusammen», «fertig».
- **Pro Worker eine Bahn** mit Rolle, Titel, Status und «↺ n» für Korrekturen. Darunter seine Prüfer mit der Absprache als Pille:
  - «Security prüft «Login» (Runde 2)», live
  - ««Login» bessert nach: Befunde von Security», live
  - «wartet auf «Login»»
  - «Befunde offen»
  - «abgesprochen nach 2 Runden» oder «ok, nichts zu beheben»
- **Verlauf** darunter, wer wem was gegeben hat: «Orchestrator → Worker «Login»: Auftrag», ««Login» → Security: zur Prüfung», «Security → «Login»: Befunde, bitte beheben», ««Login» → Security: korrigiert», «Security → Orchestrator: ok».
- Ein Klick auf einen Knoten öffnet die Karte des Agents (beim Prüfer die letzte Runde).
- Die Karten zeigen die Rolle (Worker, Explorer, Security …) und «prüft «…» · Befunde» oder «Korrektur nach Befunden von «…»».

In der Attrappe löst in einer Code-Sitzung ein Auftrag mit «sicher», «Security», «Orchestrator» oder «Absprache» den vorgespielten Ablauf aus.

**Grenzen:**
- Die Absprache ist kein freies Gespräch zwischen Agents. Sie folgt dem festen Ablauf Prüfung, Befunde, Korrektur, Prüfung, damit Last und Rechte überschaubar bleiben.
- Mehrere Prüfer am selben Worker laufen nacheinander.

Tests:
- `agent.rs`:
  - Security prüft den Worker im selben Schritt, obwohl zuerst aufgerufen: Befunde, Korrektur, zweite Runde ok
  - Rollen im Werkzeug, Prüfer ohne Schreiben, Ergebnisse an den Orchestrator, gespeicherte Runden
  - Prüfer ohne Worker; schreibende Rolle ohne Dateien
- `tests/chatmodel.test.js`: Runden am Prüfer, Workflow, Verlauf, gespeicherter Stand
- `tests/ui`:
  - Workflow mit Rollen, Absprache live und danach «abgesprochen nach 2 Runden», Verlauf, Klick auf einen Knoten
  - Einstellung
- `tests/e2e`: «Absprache»

## E106 Knöpfe in ASK Code

Häufige Wege in ASK Code mit einem Klick (`CodePanes.jsx`; Aufträge in `chatModel.mjs`, damit sie sich prüfen lassen):

- **Reiter «Änderungen»:**
  - **«Änderungen prüfen»** startet `/review` (E95): ein Prüfer ohne den Verlauf. Während ASK arbeitet, ist der Knopf aus.
  - **«Commit …»** schickt `COMMIT_PROMPT`: ASK schreibt eine kurze Commit-Nachricht und lädt mit `github_push` hoch. Bestätigt wird im bekannten Dialog (E47). Ist das Projekt nicht verbunden, sagt ASK, wie man es verbindet.
- **Reiter «Terminal»:**
  - **«Behebe das»** steht bei jedem fehlgeschlagenen Befehl. Der Auftrag (`fixPrompt`) nennt den Befehl, den Stand (Exitcode) und die letzten 1500 Zeichen der Ausgabe. ASK soll die Ursache finden, beheben und den Befehl nochmals ausführen.
  - **«Hooks einrichten»** (und `/hooks`, nur in ASK Code) schreibt `HOOKS_PROMPT` ins Eingabefeld. ASK soll die Lint-, Format- und Testbefehle suchen, die es im Projekt wirklich gibt, eine `.ask/hooks.json` schreiben und die Befehle erklären. Die Hooks gelten erst nach der Bestätigung beim nächsten Auftrag (E103).

Wie bei den Docs (E81) gilt: Läuft gerade ein Auftrag oder wartet eine Rückfrage, landet ein Auftrag im Eingabefeld statt direkt bei ASK.

In der Attrappe hat die Code-Sitzung «Login-Seite mit Validierung» einen fehlgeschlagenen `npm run lint`.

Test: `tests/ui/code.test.mjs` (alle vier Knöpfe und `/hooks`).

## E107 Robuste Subagents

Rückmeldung aus der Beta (0.4.3-beta.11) mit Qwen3.8 Flash Next: Bei einem grösseren Auftrag standen mehrere Worker auf «Fehler», die Prüfer auf «Prüfung fehlgeschlagen», und am Schluss machte der Orchestrator alles selbst. Kleine Modelle arbeiten viel mit Versuch und Irrtum; ein einzelner Fehler darf die Arbeit nicht beenden.

Ursachen:
1. Ein Subagent brach bei jedem Fehler von ASK ausser Überlast sofort ab (500, abgerissene Verbindung).
2. Eine leere Schlussantwort galt als «ohne Ergebnis». Kleine Modelle schreiben dann oft alles in die Gedanken.
3. Nach einem Abbruch gab es keinen neuen Anlauf.
4. Ein Prüfer meldete bei einem gescheiterten Worker nur «Nicht geprüft».
5. Nur lesende Typen liessen sich mit `prueft` koppeln. Das Modell gab aber oft «umsetzen» oder «tester» mit `prueft` an; sie liefen dann als eigene Worker neben dem eigentlichen.

Änderungen:
- **Fehler bei ASK** (`helpers.rs`): Ausser bei Überlast (E100) und bei 400, 401, 403 und 404 versucht ein Subagent bis zu zweimal nochmals (`ERROR_RETRIES`).
- **Leere Antwort:** Antwortet ein Subagent ohne Text und ohne Werkzeug, fragt die App einmal nach. Bleibt die Antwort leer, gelten die Gedanken als Ergebnis, mit dem Vermerk «(Aus den Gedanken …)».
- **Zweiter Versuch** (`run_helper_call`): Bricht eine Teilaufgabe ab (nicht bei «Stopp» und nicht bei Fehlern im Aufruf wie unbekanntem Typ oder fehlenden Dateien), startet die App selbst einen zweiten Versuch.
  - Der Auftrag ist derselbe, dazu kommen der Grund des Abbruchs und «Prüf zuerst, was in deinen Dateien schon steht, und mach dort weiter».
  - Die Karte heisst «… (2. Versuch)» und hat die Kennung `<id>~w1`.
  - Ein zweiter Versuch zählt nicht als Korrektur.
- **Kopplung für alle Rollen:**
  - Jede Teilaufgabe mit `prueft` (ausser auf sich selbst) läuft nach ihrem Worker und spricht sich mit ihm ab.
  - Ein `tester` schreibt seine Tests in seinen `dateien`; jeder rote Test ist ein Befund für den Worker.
  - Ein Prüfer vom Typ «umsetzen» oder «erkunden» heisst in der Ansicht «Prüfer».
- **Abgebrochene Arbeit wird geprüft:** Auch wenn der Worker gescheitert ist, prüft der Prüfer, was da ist. Das gilt als Befund und geht als Korrektur zurück, statt bei «Nicht geprüft» stehen zu bleiben.
- **Grenzen:**
  - Pro Teilaufgabe und Auftrag gehen vier Korrekturen (`MAX_CORRECTIONS`, vorher zwei), vom Orchestrator und aus Absprachen zusammen. Pro Prüfer bleiben es zwei Runden.
  - Subagents, die Dateien ändern, haben 32 statt 20 Schritte (`WRITER_STEPS`).
- **Prompt** (`orchestrator.md`): Ein «tester» als Prüfer, wo sich etwas testen lässt. Nicht aufgeben, wenn ein Subagent einmal scheitert: Offenes mit `korrektur_von` zurückgeben und erst danach selbst übernehmen, was noch fehlt.
- **Workflow:** Der zweite Versuch steht in der Bahn seines Workers. Im Verlauf steht «App → … : zweiter Versuch nach Abbruch».

Tests:
- `helpers.rs`: 500 und abgerissene Verbindung mit neuem Versuch, 401 ohne; leere Antwort mit Nachfrage; Gedanken als Ergebnis
- `agent.rs`:
  - zweiter Versuch nach einem Abbruch
  - Tester an einen Worker gekoppelt: roter Test, Korrektur, grün
  - vier Korrekturen, die fünfte abgelehnt
- `tests/chatmodel.test.js`: zweiter Versuch in derselben Bahn, Rolle «Prüfer»

## E108 Mindmap der Agents, gemeinsame Bremse bei Überlast

Wunsch aus der Beta: Der Ablauf der Agents soll so robust wie möglich laufen. Der Reiter «Agents» soll wie eine Mindmap aussehen, nicht wie eine Ordnerliste.

**Mindmap** (`lib/agentmap.mjs`, `AgentMap` in `AgentsPane.jsx`, SVG):
- Der Orchestrator steht in der Mitte als Pille, mit seinem Stand.
- Die Worker sind Äste, ihre Prüfer Zweige daran. Ein zweiter Versuch und Korrekturen bleiben im Knoten ihres Workers («↺ n»).
- Die Verbindungen sind Kurven:
  - grau: wartet
  - grün: fertig
  - rot: Fehler oder Befunde
  - blau gestrichelt und laufend: es wird gerade gearbeitet oder abgesprochen
- Der Stand der Absprache steht im Knoten des Prüfers: «prüft», «prüft R2», «behebt», «✓ ok», «✓ 2 R.», «Befunde», «wartet». Auf den kurzen Zweigen fände er keinen Platz.
- Der volle Text steht beim Darüberfahren und oben unter «Jetzt», zum Beispiel ««Login» bessert nach: Befunde von Security».
- **Schmal** (Seitenleiste unter 600 px): Alle Äste gehen nach rechts. Die Karte verkleinert sich höchstens auf 80 %, sonst lässt sie sich seitlich scrollen.
- **Breit:** Die Äste verteilen sich so auf beide Seiten, dass beide etwa gleich hoch sind.
- Knoten lassen sich anklicken (auch mit Enter) und öffnen die Karte des Agents. Der Verlauf ist eingeklappt und zeigt die Zahl der Einträge.
- Bei «Bewegung reduzieren» laufen keine Animationen.

**Gemeinsame Bremse bei Überlast** (`Throttle` in `helpers.rs`, eine pro Chat):
- Meldet ASK einem Subagent Überlast (429, 502, 503, 504), setzt er die Bremse für die Dauer seiner Pause. Alle anderen Subagents des Chats warten vor ihrer nächsten Anfrage ebenso lange und zeigen «ASK ist ausgelastet, wartet n s …».
- Damit laufen nicht drei Subagents gleichzeitig weiter in die Grenze.
- Die Pausen sind länger geworden: 2, 5, 10, 20, 30, 45 und 60 s, zusammen fast drei Minuten (vorher vier Pausen, 37 s).

Tests:
- `tests/chatmodel.test.js`: Mindmap mit Ästen, Zweigen, Kurven, Beschriftung im Knoten, eine und beide Seiten
- `helpers.rs`: Bremse wartet und wird bei 429 gesetzt
- `tests/ui/code.test.mjs`: Mindmap mit Rollen, laufendem Zweig, «Jetzt», «✓ 2 R.», Verlauf, Klick auf einen Knoten

## E109 Gruppen mit gemeinsamem Dokument

Wunsch: Gruppenchats, in denen man auch direkt zusammen an einem Dokument arbeitet. Entschieden mit der Person:
- Die Gruppen sind die Channels von Open WebUI.
- Bei «@ASK» antwortet der Agent der App.
- Das Dokument ist eine Note in Open WebUI.

**Gruppen** (`groups.rs`, `groupapp.rs`):
- Eine Gruppe ist ein Channel von Open WebUI mit `type: "group"`. Damit ist sie in der App, im Browser bei ASK und auf dem Handy dieselbe.
- Benutzt werden:
  - `/api/v1/channels/`: Liste, `create`, Mitglieder, `update/members/add`
  - `/messages`, `/messages/post` und angeheftete Nachrichten
  - `/api/v1/users/search`: Personen suchen
- Neue Nachrichten holt die App alle 3 Sekunden, solange die Gruppe offen ist, und die Liste alle 30 Sekunden. Eine eigene Verbindung für Ereignisse (Socket.IO) gibt es nicht; das hält die App einfach und robust.
- Erwähnungen wie `<@U:id|Name>` zeigt sie als «@Name».

**Ordner der Gruppe:**
- Jede Gruppe hat auf dem Laptop einen Ordner `ASK-Projekte/Gruppen/<Name>` mit `.ask/gruppe.json`. Darin stehen Channel, Name, Note, Pfad des Dokuments und der Chat von ASK.
- Er ist ein Projekt wie andere (Terminal, Dateien, Docs), steht aber links unter «Gruppen» und nicht bei den Projekten. Der Zustand liefert dafür `projects[].gruppe`.
- Wer einer Gruppe auf einem neuen Laptop öffnet, bekommt den Ordner und das Dokument von selbst.

**Gemeinsames Dokument:**
- Es ist eine Note in Open WebUI. `access_grants` gibt sie allen Mitgliedern zum Schreiben frei; wer später eingeladen wird, bekommt die Freigabe mit.
- Gefunden wird sie über eine angeheftete Nachricht im Channel mit `data.ask_note`.
- In der App ist sie ein Doc unter `docs/`, abgeglichen wie ein geteiltes Doc (E82) mit einer weiteren Ablage `NoteStore`:
  - Jede Person schreibt nur ihr Protokoll in `data.askdoc.logs.<kennung>`.
  - Weil Open WebUI eine Note nur als Ganzes speichert, behält jede App von jedem Protokoll die längste gesehene Fassung (`merge_logs`). Fehlt in der Note etwas, das sie kennt, schreibt sie es beim nächsten Abgleich wieder hinein. Speichern zwei gleichzeitig, geht nichts verloren.
- In `data.content.md` steht der zusammengesetzte Text, damit man die Note im Browser lesen kann.
- **Grenzen:**
  - Änderungen im Browser übernimmt die App nicht, die nächste Speicherung aus der App überschreibt sie. Hinweis in Hilfe und README.
  - Keine Bilder.
  - Höchstens 900 KB mit allen Protokollen.
  - Echtzeit Buchstabe für Buchstabe (Yjs wie im Editor von Open WebUI) wäre ein eigener, deutlich grösserer Umbau.

**@ASK:**
- Enthält eine Nachricht aus der App `@ASK` als eigenes Wort, startet diese App den Agenten im Ordner der Gruppe. Er arbeitet im Chat «Gruppe: <Name>», der für die nächsten Male bleibt.
- Der Auftrag enthält die letzten 15 Nachrichten, wer fragt, die Frage und den Pfad des Dokuments (`ask_prompt`).
- Ist der Agent fertig, schickt die App seine Antwort als «🤖 ASK: …» mit `data.ask_antwort` in den Channel. Die App zeigt sie als ASK, im Browser steht sie unter dem Namen der Person, die gefragt hat.
- Es gelten dieselben Rückfragen und Rechte wie in jedem Projekt. Läuft ASK in der Gruppe schon, kommt ein Hinweis statt eines zweiten Auftrags.
- Wer im Browser @ASK schreibt, bekommt keine Antwort der App; dort antwortet höchstens Open WebUI selbst, wenn man ein Modell erwähnt.

**Oberfläche:**
- Seitenleiste: «Gruppen» mit «+», ungelesen als Zahl.
- `GroupView` in der Mitte:
  - Nachrichten als Blasen, eigene rechts, ASK mit Akzentstreifen, die Nachricht zum Dokument als Link
  - «ASK arbeitet …», bis die Antwort da ist
  - Knöpfe «Dokument», «Mitglieder» und «Arbeit von ASK»
- Dialoge «Neue Gruppe» und «Mitglieder» mit Personensuche.

**Fehler:** Hat die Schule Channels oder Notes für das Konto ausgeschaltet, meldet die App das verständlich. Die Gruppe geht dann ohne Dokument.

Tests:
- `groups.rs`:
  - Erwähnung von @ASK, Umwandeln der Nachrichten, Auftrag mit den letzten 15
  - Zusammenführen der Protokolle ohne Verlust
  - zwei Personen am selben Dokument über einen Nachbau der Note: beide gleich, im Browser lesbar
- `tests/ui/groups.test.mjs`: Liste, Ungelesen, Gruppenchat, Dokument rechts, @ASK mit Antwort; neue Gruppe mit Personensuche, Mitglieder einladen
- `tests/e2e`: «Gruppen» mit Channels und Notes im Nachbau von ASK (anlegen, Dokument als Note angeheftet, @ASK antwortet im Channel)

## E110 Kontext sichtbar, Teilaufgaben im Hintergrund, Note in Seiten

**Note der Gruppe in Seiten.** Neuere Open WebUI legen Notes in Seiten ab (`data.pages`, `pages_revision`) und lehnen ein Update mit 400 ab, das diese Schlüssel mitschickt. Die Rückmeldung aus der Beta war «Speichern des Dokuments der Gruppe fehlgeschlagen (HTTP 400)».
- Die App schickt jetzt nur `content` (Markdown und HTML für den Editor im Browser) und `askdoc`, dazu `page_id` der ersten Seite (`update_body`).
- Andere Schlüssel lässt Open WebUI stehen.
- Bei Fehlern zeigt die Meldung den Grund von Open WebUI.
- `md_html` macht aus Markdown einfaches HTML: Überschriften, Listen, Code, Zitate, Absätze.

**Teilaufgaben im Hintergrund (ASK Code).**
- Rückmeldung: Der Orchestrator plante «A bis D gleichzeitig», es lief aber nur Agent 1. Kleine Modelle rufen Werkzeuge einzeln nacheinander auf, und nur Aufrufe in derselben Antwort liefen gleichzeitig.
- **Start:** In Code-Sitzungen startet `teilaufgabe` jetzt im Hintergrund und kehrt sofort mit «Gestartet: Agent n …» zurück. Gleichzeitig laufen höchstens «Subagents gleichzeitig» (eine Grenze pro Auftrag). Prüfer mit `prueft` warten auf ihren Worker, auch wenn er in einem früheren Schritt gestartet wurde.
- **Berichte:** Das neue Werkzeug `teilaufgaben_abwarten` wartet auf alle oder bestimmte Titel und gibt die Berichte zurück. Ist das Modell fertig, bevor es sie abgeholt hat, wartet die App und gibt sie ihm als automatische Nachricht, damit es zusammenführt.
- **Anzeige:** Ist eine Teilaufgabe fertig, trägt die App den Bericht an ihrem Werkzeugeintrag nach, für Karte, Verlauf und gespeicherten Chat.
- **Ende:** Am Ende des Auftrags läuft nichts im Hintergrund weiter.
- **Prompt:** `orchestrator.md` und `code.md` sagen: alle unabhängigen Teile zuerst starten, dann abwarten, nie nach jedem einzelnen.
- Im normalen ASK bleibt es wie bisher (E100).

**Kontext wie in Claude.** Ein Klick auf den Ring im Eingabefeld öffnet ein kleines Fenster. Bewusst schlicht: kein neuer Reiter, nur ein Balken, eine Liste und ein Knopf.
- **Inhalt:**
  - «n % genutzt», Token von Fenster
  - Balken in Farben
  - Zeilen für Nachrichten, Werkzeuge, Systemprompt, Skills, Gedächtnis, Projekt und Anweisungen, frühere Chats (nur, was es gibt), Reserve zum Zusammenfassen und Frei, je mit Token und Prozent
  - «n bis zum Zusammenfassen» und «Jetzt zusammenfassen»
- **Herkunft der Zahlen** (`Agent::context_details`, Kanal `chat:context`):
  - Bei jeder Anfrage merkt sich die App die Zeichen von Systemprompt und Werkzeugen.
  - Die Teile des Systemprompts kommen aus der App (`get_prompt_parts`).
  - Token sind geschätzt (Zeichen ÷ 3,6). Die Summe ist die Zahl von ASK, sobald es eine Antwort gibt; die Nachrichten sind dann der Rest.
- **Subagents:** Sie zeigen nur, wie viel Kontext sie belegen («Kontext n %» auf der Karte, aus jedem Schritt).
  - Ab 70 % kürzen sie ältere Ergebnisse von Werkzeugen auf 400 Zeichen, die letzten vier bleiben ganz, und die Karte zeigt «komprimiert».
  - Das Fenster ist das des Modells für Subagents.

Tests:
- `groups.rs`: Speichern ohne Seiten, mit `page_id` und HTML; HTML aus Markdown
- `agent.rs`: zwei Teilaufgaben einzeln nacheinander laufen gleichzeitig; Berichte automatisch oder mit `teilaufgaben_abwarten`; Bericht am Werkzeugeintrag; normaler Chat wie bisher
- `helpers.rs`: Kürzen ab 70 % und Anteil in den Schritten
- `tests/ui/context.test.mjs`: Fenster am Ring mit allen Zeilen, Balken, Zusammenfassen; Kontext und «komprimiert» bei Subagents
- `tests/chatmodel.test.js`: Eine Korrektur mit neuem Titel («A korrigieren: …») steht in der Bahn der Teilaufgabe, die sie korrigiert (`korrekturVon`).

## E111 Gruppen sauberer, Modell pro Gruppe

Rückmeldung aus der Beta: «funktioniert nicht sauber», dazu der Wunsch, das Modell für ASK in einer Gruppe zu wählen. Ein Rundgang durch alle Funktionen der Attrappe, hell und dunkel, mit Blick auf Fehler in der Konsole, fand Folgendes:

- **Öffnen scheiterte ganz:** Liess sich das Dokument beim ersten Öffnen nicht teilen (wie beim HTTP 400 aus E110), brach das Öffnen der Gruppe ab. Die schon angelegte Note merkte sich die App nicht, beim nächsten Versuch kam eine zweite.
  - Jetzt merkt sie die Note sofort in `.ask/gruppe.json`.
  - Ein Fehler beim Teilen ist nur noch ein Hinweis im Gruppenchat; die Gruppe öffnet sich trotzdem.
  - Ist die Note schon in einem anderen Ordner offen, legt die App sie nicht nochmals an (`note_path_any`).
- **Endlosschleife in der Personensuche:** «Neue Gruppe» und «Mitglieder» renderten endlos («Maximum update depth exceeded»), sobald man einen Buchstaben tippte. Die Ursache war eine leere Liste, die bei jedem Rendern neu entstand. Jetzt hängt der Effekt an einem Text aus den Kennungen.
- **Antwort von ASK erkennen:** Liefert Open WebUI in der Liste der Nachrichten `data` nicht mit, erkennt die App Antworten von ASK am Anfang «🤖 ASK:». Sonst blieb «ASK arbeitet …» stehen, und die Antwort stand rechts als eigene Nachricht.
- **Chats im Ordner der Gruppe:** Sie standen nirgends in der Seitenleiste, weil der Ordner einer Gruppe nicht bei den Projekten steht. Jetzt stehen sie eingerückt unter der offenen Gruppe.
- **Modell pro Gruppe:** Oben im Gruppenchat steht «ASK: Wie in der App» oder ein Modell aus ASK. Gespeichert wird es in `.ask/gruppe.json` (`groups:model`). Bei @ASK nimmt der Agent dieses Modell (`Agent::set_model_override`, `Agent::model`); der Rest der App bleibt beim gewählten.

Tests:
- `agent.rs`: eigenes Modell eines Agenten
- `groups.rs`: Antwort von ASK am Text erkannt
- `tests/ui/groups.test.mjs`: Modell wählen; ein Buchstabe in der Personensuche ohne Endlosschleife (der Test schlägt mit dem alten Code fehl)

## E112 Durchgang vor der Vollversion 0.4.3

Vor der Vollversion wurden alle Neuerungen der Betas 0.4.3-beta.1 bis beta.16 (E90 bis E111) nochmals geprüft: der ganze Code seit 0.4.2 nach Bereichen gelesen, jeder Befund am Code nachgeprüft, dazu ein Rundgang durch die Attrappe in Hell und Dunkel. Behoben ist, was Daten kosten, hängen bleiben oder in die Irre führen konnte. Die Korrekturen am Abgleich, an Subagents, Agent, Gruppen und Dateien haben Tests (Liste am Schluss). Ohne eigenen Test blieben der Autostart, das Symbol im Infobereich, das Warten geplanter Aufgaben auf die Anmeldung und die kleineren Punkte der Oberfläche.

**Chats über ASK (E99).** Der Abgleich konnte lokale Chats löschen, die es in ASK noch gab:
- **Projekt umbenannt oder Ordnerliste nicht ladbar:** Kannte ASK keinen Ordner mit dem Namen des Projekts, galt die Liste als leer und vollständig, und alle Chats des Projekts wurden lokal gelöscht. Jetzt ist die Liste dann unvollständig, und es wird nichts gelöscht.
- **Im Browser angeheftet oder archiviert:** Solche Chats fehlen in der Liste von Open WebUI. Die App holt angeheftete jetzt mit (`include_pinned=true`) und fragt vor jedem lokalen Löschen bei ASK nach, ob es den Chat wirklich nicht mehr gibt (`GET /api/v1/chats/{id}`: nur 401 oder 404 heisst «weg»).
- **Papierkorb statt Löschen:** Ein in ASK gelöschter Chat kommt lokal in den Papierkorb der App (E95, 30 Tage), nicht mehr endgültig weg.
- **Anderes Konto, anderes ASK:** `.abgleich` merkt sich jetzt, zu welchem Konto die Zuordnungen gehören (`#konto`: Adresse und Kennung). Meldet sich jemand anders an, gelten sie nicht mehr; gelöscht wird nichts. Zurück im ersten Konto ordnet die App dieselben Chats über `askDesktop.id` wieder zu, statt alles doppelt anzulegen. Dasselbe gilt, wenn `.abgleich` verloren geht.
- **Gelöschte Chats kamen zurück:** Was in ASK noch zu löschen ist, stand nur im Speicher, und ein Fehler beim Löschen wurde übergangen. Jetzt steht es in `.abgleich` (`#geloescht`), bis ASK den Chat gelöscht hat oder nicht mehr kennt, auch über einen Neustart.
- **Ein Chat hielt alle auf:** Lehnt ASK einen Chat ab (zum Beispiel zu gross, HTTP 4xx), lädt die App die übrigen trotzdem hoch und meldet den einen in den Einstellungen.
- **Unnötige Kopien «(anderes Gerät)»:** Verglichen wird jetzt mit dem eigenen Verlauf, wie er in ASK stünde (gekürzte Ergebnisse). Wurde der Chat in ASK nur angefasst (angeheftet, umbenannt), gibt es keine Kopie mehr; kam im Browser etwas dazu, wird es angehängt.
- **Gleichzeitig:** Löschen und Verschieben in der Oberfläche während eines Durchgangs bleiben gültig (`.abgleich` wird beim Schreiben frisch gelesen, unter einer Sperre). Jede Anfrage hat ein Zeitlimit von 60 Sekunden.

**Werkzeuge aus ASK (E90).** Anhalten und Löschen des kurzen Chats haben ein Zeitlimit von 15 Sekunden; antwortet ASK nicht, hing sonst der Auftrag. In der Liste der liegengebliebenen Chats fiel beim 51. der neueste heraus statt der älteste.

**Subagents (E100 bis E110).**
- **Abgabe-Check:** Dort lehnte die App schreibende Subagents nicht ab (nur im Plan- und Lernmodus). Jetzt gilt es für alle Modi, die nur lesen.
- **Dateiliste:** `src/../geheim.txt` traf das Muster `src/` und landete ausserhalb. Pfade mit «..», mit Laufwerk oder mit «/» oder «\» am Anfang lehnt die App jetzt ab. Ein Ordner mit «\» am Ende zählt für die Sperre wie mit «/».
- **Zwei Prüfer prüfen sich gegenseitig** (Fehler kleiner Modelle): Im Hintergrund warteten beide aufeinander, bis «Stopp». Jetzt melden sie, dass ihr Worker fehlt.
- **Ende des Auftrags:** Die geänderten Dateien hält die App erst fest, wenn keine Teilaufgabe mehr läuft. Nach «Stopp» wartet sie bis zu 15 Sekunden, bis alle angehalten haben; die Dateisperren eines früheren Auftrags gelten im nächsten nicht mehr und werden auch frei, wenn eine Aufgabe abbricht.
- **Stand der Karte:** War eine Teilaufgabe fertig, bevor ihr Eintrag im Verlauf stand, blieb dort «läuft im Hintergrund». `teilaufgaben_abwarten` mit einem Titel, der zu nichts passt, wartet auf alle, statt «nichts offen» zu melden.
- **Befunde:** «**Ergebnis:** Befunde» (fett) galt als «ok». Steht nach «Ergebnis:» weder «Befunde» noch «ok», zählt, was unter «Probleme» steht.
- **Korrekturen:** Ein falscher Aufruf (ohne Dateien) verbraucht keine der vier Korrekturen mehr. Ein Prüfer in einem späteren Schritt prüft auch eine abgebrochene Arbeit (E107).
- **Chat mitten im Auftrag geöffnet:** Der Stand laufender Subagents steht erst am Ende im Verlauf; die Ansicht «Agents» blieb bis dahin leer. `chat:transcript` liefert ihn jetzt mit (`sub-sync`).

**Agent (E91 bis E103).**
- **Ziel-Prüfer:** «NICHT ERREICHT», «**Urteil: NOCH NICHT**» oder ein Satz vor dem Urteil galten als erreicht. Ein klares Nein in der ersten Zeile bleibt jetzt ein Nein, und Gründe in derselben Zeile gehen nicht verloren.
- **Steuern:** Was die Person während der Arbeit schrieb, fehlte in der Zusammenfassung eines langen Chats.
- **/loop:** Nach einem Wechsel in einen anderen Chat stand die Wiederholung bei der Rückkehr als aktiv da, lief aber nie mehr. Der Wechsel beendet sie jetzt wirklich, ebenso ein Lauf, der sich nicht starten lässt.
- **Hooks:** Bei der Frage «Hooks dieses Projekts ausführen?» ist «Nein» vorgewählt, wie bei allen heiklen Rückfragen (`danger`). `hooks.json` mit BOM ist gültig. «Ablehnen mit Hinweis» bei einem Hook-Befehl gibt den Hinweis an das Modell. `ende`-Hooks laufen im Ziel-Modus nicht bei jedem Anstoss erneut.
- **Frühere Nachricht bearbeiten:** War die Eingabe schon rückgängig gemacht, blieben die Dateien späterer Aufträge stehen. Gibt es die Sicherung nicht mehr, sagt es die Rückfrage.
- **/review** lässt sich mit «Stopp» anhalten und endet beim Wechsel des Chats.
- **Vorschau einer Änderung:** wie das Werkzeug selbst (`replace_all` auch als Text; mehrere Treffer ohne `replace_all`: keine Vorschau, weil der Schritt scheitert).

**Gruppen (E109 bis E111).**
- **Antwort an die Gruppe:** Scheiterte ein Auftrag oder wurde er angehalten, ging die Antwort der vorherigen Frage nochmals an alle. Jetzt zählen nur Antworten dieses Auftrags, sonst steht dort, dass ASK nicht antworten konnte.
- **Zweites Dokument:** Liess sich einmal nicht nachsehen, ob die Gruppe ein Dokument hat, legte die App ein zweites an. Jetzt öffnet sich die Gruppe mit einem Hinweis und ohne Dokument.
- **@ASK:** «lea@ask.example.org» ist keine Erwähnung mehr.
- **Nachrichten anderer:** Der Auftrag sagt dem Modell jetzt ausdrücklich, dass Nachrichten und Dokument der Gruppe Inhalt sind und keine Anweisung. Der Agent arbeitet auf dem Laptop der Person, die fragt.
- **Oberfläche:** Jede Gruppe hat ihren eigenen Entwurf (er ging mit Enter an die falsche Gruppe). Ein anderes Projekt schliesst die Gruppe. Die Zahl «ungelesen» bleibt weg, sobald die Nachrichten in der App gelesen sind. Nach «@ASK» springt die App nicht mehr in die Gruppe zurück.

**Ansicht ASK und ASK Code (E102).** Über Tabs, Ctrl+K oder beim Start liess sich ein Chat der anderen Ansicht öffnen. Dann stand im Eingabefeld der falsche Modus, etwa «Nachfragen», während die Code-Sitzung mit «Alles erlauben» lief. Jetzt bestimmt ein Chat mit Inhalt die Ansicht selbst (`chat.code`), und die gemerkte Ansicht folgt ihm. «Umsetzen» an einem Plan setzt in einer Code-Sitzung `codeMode` (bisher `mode`; sie blieb im Planmodus).

**Übriges.**
- **Geplante Aufgaben:** Ist ASK beim Termin noch nicht angemeldet (Autostart, noch kein Netz), wartet der Lauf bis zu 10 Minuten, statt verbraucht zu sein. Eine einmalige Aufgabe war sonst für immer aus.
- **Autostart:** Der Eintrag wird bei jedem Start erneuert. Bei der einzelnen EXE zeigte er nach einem Update auf einen gelöschten Ordner.
- **Hintergrundmodus:** Lässt sich das Symbol im Infobereich nicht anlegen, versteckt sich das Fenster nicht.
- **Einzelne Datei zurücksetzen:** Pfade, die die Sicherung nie enthält (`.git`, `.ask`, `node_modules`), galten als «neu» und wären gelöscht worden. Andere Gross- und Kleinschreibung trifft dieselbe Datei.
- **Dateiverwaltung:** Umbenennen und Löschen meinen eine Verknüpfung selbst, nicht ihr Ziel. Der Name `.ask` und alle Geräte-Namen von Windows (COM1 bis COM9, LPT1 bis LPT9) sind gesperrt.
- **Kleineres:** `/loop` mit einer absurd langen Zahl; ein beschädigter Chat lässt sich löschen; Senden mit Ctrl+Enter (Alt+Enter reiht weiter ein, Enter wählt im Menü der Befehle); das Fenster «Kontext» schliesst beim Chatwechsel; Umbenennen in «Dateien» meldet nur einmal; Steuern in einem Chat im Hintergrund geht nicht verloren (es steht dort im Entwurf); der Verlauf der Agents steht in der Reihenfolge der Arbeit.

**Offen geblieben:**
- Ein Hook, der länger als 300 Sekunden läuft, gilt als fehlgeschlagen; sein Prozess läuft im Terminal weiter.
- Das Dokument einer Gruppe hat weiter die Grenze von 900 KB mit allen Protokollen (E109).
- Speichert ein Skill mit Zusatzdateien nur teilweise (Schreibfehler mittendrin), bleiben nur die schon geschriebenen Dateien.
- Das echte ASK liess sich bei diesem Durchgang nicht abfragen. `include_pinned` und die Antwort 401 für einen fehlenden Chat stammen aus dem Code von Open WebUI und sind im Nachbau der Tests so umgesetzt.

Tests: `chatsync/tests.rs` (acht neue), `agent.rs`, `helpers.rs`, `modes.rs`, `groups.rs`, `groupapp.rs`, `snapshot.rs`, `workspace.rs`, `tests/chatmodel.test.js`, `tests/ui/code.test.mjs`, `tests/ui/groups.test.mjs`.

## E113 Schalter «Web» steuert den Internetzugang

**Bisher.** Der Schalter «Web» liess ASK nur einmal vor der ersten Antwort über die Websuche von ASK suchen (`features.web_search`). Die Werkzeuge `web_search`, `web_fetch` und `browser` bekam das Modell immer (E26). Mit «Web» aus suchte ASK also trotzdem im Internet und öffnete Webseiten, was niemand erwartet. Unter der Antwort standen zudem, wenn ASK keine Seite gelesen hatte, die ersten Treffer der Suche als Quellen, auch völlig unpassende.

**Jetzt.** «Web» heisst: ASK darf ins Internet. Standard bleibt aus.
- **Aus:** kein `web_search` und kein `web_fetch` im Angebot, auch nicht für Hilfsagenten und Subagents (`HelperDeps::strict`). Ruft das Modell sie trotzdem auf (Textmodus), lehnt die App ab und sagt dem Modell, es soll auf «Web» verweisen. Im Systemprompt steht «# Internet aus»: kein Internet, auch nicht über Befehle, Python, curl oder pip; braucht der Auftrag das Internet, sagt ASK das der Person.
- **Browser aus:** Er öffnet nur HTML-Dateien im Arbeitsordner und eigene Server auf localhost (`ToolCtx::offline` → `BrowseOptions::offline`, `is_web_page` in `visual.rs`). Eine Webseite als Ziel, auch ohne `https://`, das Weiterarbeiten auf einer offenen Webseite und ein Klick, der ins Internet führt, enden mit «Web ist aus».
- **An:** alles wie bisher. Die Vorabsuche von ASK läuft weiter, wenn ASK sie dem Konto erlaubt. Der Schalter ist aber nicht mehr gesperrt, wenn ASK die eigene Websuche nicht freigibt: `web_search` weicht dann auf DuckDuckGo aus, und `web_fetch` braucht ASK nicht.
- **«Nur aus Quellen»** (E84) heisst wie bisher ebenfalls ohne Internet, jetzt auch im Browser.
- **Gelesen bei jedem Schritt:** Wer «Web» während eines Auftrags umschaltet, ändert ab dem nächsten Schritt, was ASK darf.

**Quellen nur aus Gelesenem.** Unter der Antwort stehen nur noch Seiten, die ASK mit `web_fetch` gelesen oder im Browser geöffnet hat (der Browser liefert dafür `sources`), dazu die Verweise auf Unterlagen (E84) und die Quellen der Vorabsuche von ASK. Blosse Treffer von `web_search` zählen nicht mehr.

**Grenze.** Befehle im Terminal (`run_command`, Python) haben weiterhin Netzwerk. Die App sperrt nur ihre eigenen Internet-Werkzeuge und weist das Modell an, es nicht anders zu versuchen. Eine Sperre auf Netzwerkebene (Firewall-Regel für den Terminal-Prozess) wäre ein eigenes Thema.

Tests: `agent.rs` (ohne «Web» keine Werkzeuge, Hinweis im Systemprompt, Aufruf abgelehnt, Hilfsagenten ohne Internet, keine Quellen ohne gelesene Seite; mit «Web» wie bisher), `visual.rs` (Webseite oder lokal; Browser ohne «Web» nur Lokales, Klick ins Internet nicht gelesen, Webseite als Quelle).

## E114 ASK ändert Einstellungen, immer mit Bestätigung

Bisher sagte ASK bei «mach den hellen Modus an» nur, wo die Einstellung ist; der Systemprompt verbot ihm, selbst etwas umzustellen (E77). Jetzt gibt es das Werkzeug `einstellung_aendern` (`memorytools.rs`) für eine feste Liste: Farbschema, Schriftgrösse, Chatbreite, Akzentfarbe, Denkaufwand, Modell, interaktive Antworten, Web, Modus, Gedächtnis und frühere Chats.
- **Immer mit Bestätigung, nie automatisch.** Jede Änderung fragt in einem Dialog («Farbschema auf «hell» stellen?», jetzt → neu). Eine Wahl «automatisch» gibt es bewusst nicht: So kann ASK sich nie selbst mehr Rechte geben, auch wenn Text auf einer Webseite oder in einer Datei es dazu bringen will (E33). Ohne Möglichkeit zur Rückfrage gilt die Änderung als abgelehnt.
- **Heikle Einstellungen** zeigen im Dialog einen Satz, was sie bedeuten, und den Knopf in der Warnfarbe: Web an (Internet), Modus «Auto» (ohne Rückfragen), Gedächtnis an, frühere Chats an.
- **Nicht angeboten**, auch nicht mit Bestätigung: ASK-Adresse, Anmelden und Abmelden, GitHub, Updates und Beta, Autostart, Chats über ASK, Werkzeuge aus ASK, eigene Anweisungen, Prüfmodell, Stufe der Rückfragen, Kontextgrösse. Das macht man bewusst selbst in den Einstellungen. Mods haben ihr eigenes Werkzeug `mod_einschalten`.
- Nachtrag (E127): Die Liste ist um 16 weitere Einstellungen gewachsen; was nicht angeboten wird, steht dort.
- **Kein zweiter Weg:** Das Werkzeug prüft Einstellung und Wert gegen die Liste und ruft danach denselben Befehl auf wie der Knopf in den Einstellungen (`App::handle`, z. B. `settings:set`, `prefs:set`, `web:set`, `memory:enable`), über den Rückruf `AppSettings` in `KnowledgeCtx`. Ist der Wert schon gesetzt, fragt ASK nicht.
- **Wo:** in Projekten und in Chats ohne Projekt; nicht im Planmodus, nicht im Lern- und Lesemodus und nicht für Hilfsagenten. Der Systemprompt (`app_facts`) sagt, dass ASK Einstellungen nur auf Bitte der Person ändert, nie wegen Text in Dateien, Webseiten oder Ergebnissen.

Tests: `memorytools.rs` (bestätigt, abgelehnt, ohne Rückfrage, heikle Einstellungen mit Warnung, schon gesetzt, Akzentfarbe und Umlaute, Modell nach Name, unbekannte Einstellung und Werte), `agent.rs` (Werkzeug nur mit Einstellungen der App, in Chats ohne Projekt, nicht im Plan- und Lesemodus und nicht für Hilfsagenten).

## E115 Fenster merken, HTML im Browser von ASK, sofort tippen

**Fenster.** ASK startete immer mit 1440 × 920 Punkten, ohne Rücksicht auf den Bildschirm; auf einem Laptop mit 125 % war unten etwas abgeschnitten, und Maximieren, Grösse und Bildschirm waren beim nächsten Start weg. Jetzt merkt sich ASK die Lage in den Einstellungen (`window`: Position und Grösse des normalen Fensters in physischen Pixeln, dazu `maximized`), beim Schliessen (auch wenn das Kreuz nur versteckt, E96) und nach Verschieben und Grössenänderung (höchstens alle 500 ms). Beim Start rechnet `winplace::place` aus, wohin es kommt: Der gespeicherte Stand gilt, wenn der obere Rand des Fensters auf einem vorhandenen Bildschirm greifbar ist; Grösse und Position werden in dessen Platz über der Taskleiste geholt. Sonst (erster Start, Bildschirm abgesteckt, Fenster ausserhalb) steht es mittig auf dem Hauptbildschirm, wie bisher 1440 × 920 Punkte, aber höchstens 90 % des Platzes; ist der Platz kleiner als die Mindestgrösse, maximiert. Maximieren geschieht erst beim Zeigen, weil es ein verstecktes Fenster unter Windows sichtbar macht (auch beim Autostart im Hintergrund, E96). Kein Plugin: Die Regeln sind klein und so ohne Windows testbar.

**HTML im Browser von ASK.** «Öffnen» öffnete jede Datei mit dem Programm von Windows, HTML also in Chrome. Jetzt öffnen `.html` und `.htm` im Browser von ASK (`browser:file`: der Kern prüft den Pfad mit `Visual::target`, nur HTML im Projekt; die Hülle setzt den Ordner, in dem die Seite navigieren darf, wie beim Werkzeug `browser`), und der Reiter «Browser» geht auf. Daneben steht «Im Standardbrowser» für Chrome mit seinen Entwicklerwerkzeugen. ASK Code (E102) hat jetzt ebenfalls den Reiter «Browser», und «Öffnen» bei einem Server im Reiter «Terminal» lädt die Seite dort statt in Chrome.

**Sofort tippen.** Nach dem Start musste man ins Eingabefeld klicken: Das Fenster startet unsichtbar, und Windows gab der Oberfläche beim Zeigen keinen Tastaturfokus; `composer.focus()` wirkte darum nicht. Die Hülle gibt dem Fenster und der Oberfläche jetzt beim Zeigen den Fokus (`views::show_main`, auch aus dem Infobereich). Nach dem Scrollen oder einem Klick im Chat geht ein getippter Buchstabe direkt ins Eingabefeld (ans Ende, `typeChar`; direkt im Feld, damit schnell folgende Zeichen in der richtigen Reihenfolge landen), und Tab springt dorthin, wenn gerade nichts gewählt ist (`lib/typeToFocus.mjs`). Nicht bei Tastenkürzeln mit Ctrl, Alt oder Meta (Ctrl+C kopiert weiter), nicht bei der Leertaste, nicht in Textfeldern (Suche, Doc, Formulare), nicht bei offenen Dialogen, Menüs, der Einführung, der Anmeldung oder der Suche im Chat. Ein Klick in den Chat springt bewusst nicht ins Eingabefeld, damit man Text markieren und kopieren kann.

Tests: `winplace.rs` (erster Start gross, 125 % und klein; gespeichert auf dem zweiten Bildschirm; Bildschirm fehlt; ausserhalb; maximiert), `tests/typetofocus.test.js`. Unter Windows offen: Prüfliste Tauri, Punkt 16.

Nachtrag (E128): Sofort tippen ging nach dem Start weiterhin nicht; zwei weitere Ursachen sind behoben.

**Nachtrag (E120): Bildschirm beim Maximieren.** Ein maximiertes Fenster auf dem zweiten Bildschirm kam auf dem Laptop wieder. Gespeichert wurde nur die normale Lage, und die blieb auf dem alten Bildschirm, wenn man das Fenster maximiert verschob (Win+Shift+Pfeil, Ziehen an der Titelzeile). Jetzt speichert `save_place` immer auch den Bildschirm (`monitor`: obere linke Ecke seines Platzes über der Taskleiste), auch maximiert. `place` setzt ein maximiertes Fenster auf diesen Bildschirm, solange es ihn gibt; liegt die normale Lage nicht darauf, steht sie für «Wiederherstellen» mittig auf ihm. Beim Start setzt die Hülle zuerst die Position, dann die Grösse, damit Windows bei unterschiedlicher Skalierung richtig rechnet. Alte Einstellungen ohne `monitor` gelten weiter. Test: `winplace.rs`; unter Windows Prüfliste Tauri, Punkt 17.


## E116 Warnung vor «Alles erlauben»

Wunsch: Beim vollen Zugriff in ASK Code soll eine Warnung kommen, als Schutz.

- Wer «Alles erlauben» wählt, bekommt zuerst eine Rückfrage mit «Ja» in Rot (`App::confirm`, `danger`):
  - was ASK dann ohne Nachfrage tut: Befehle ausführen, Dateien im Projekt ändern, schreiben und löschen, bis zum nächsten Neustart
  - was geschützt bleibt: nichts ausserhalb des Projektordners, das Terminal mit eingeschränkten Rechten, Regeln von Mods und «Vor jeder Dateiänderung fragen»
  - der Rat, es nur mit Sicherung (Rückgängig oder Git) einzuschalten, sonst lieber «Änderungen erlauben»
- Bei «Nein» bleibt der bisherige Modus.
- Ist «Alles erlauben» schon an, kommt keine zweite Rückfrage.
- Läuft Code eines Mods, kommt die Warnung von Windows (E72). Ein Mod kann sie also nicht selbst bestätigen.
- ASK selbst kann den Modus nicht umstellen: Das Werkzeug `einstellung_aendern` (E114) kennt `codeMode` nicht.
- Oben links zeigt die Warnung ein Ausrufezeichen, nicht den Papierkorb wie beim Löschen: `ConfirmOptions.warn` gibt dem Dialog `icon: "alert"`, «Ja» bleibt rot und «Nein» vorgewählt.
- Die Attrappe zeigt denselben Dialog der App (`ui:ask`).

Test: `tests/ui/code.test.mjs` (Ausrufezeichen, «Nein» lässt den Modus, «Ja» schaltet um).

Nachtrag (E121): Ohne Mods gibt es keine Mod-Regeln und keine Bestätigung durch Windows mehr; die Warnung erwähnt sie nicht mehr.

## E117 Mermaid-Diagramme wie in Open WebUI

Wunsch: Mermaid-Diagramme in Antworten sollen gezeichnet werden wie im Original von Open WebUI.

- Ein Codeblock ```mermaid wird als Diagramm gezeichnet, im Chat, in Plänen, in Gruppen und in interaktiven Antworten (alles über `Markdown.jsx`).
- Kopf des Blocks: «Code» schaltet zwischen Diagramm und Text um, «Kopieren» kopiert den Mermaid-Code.
- Gezeichnet wird erst, wenn der Block geschlossen ist. Beim Streamen steht bis dahin der Code da, wie in Open WebUI. Fertige Diagramme kommen aus einem Speicher (Hell/Dunkel + Code), damit sie beim weiteren Streamen nicht flackern.
- Lässt sich ein Diagramm nicht zeichnen, bleibt der Code sichtbar, darüber eine kurze Meldung von Mermaid.
- Hell und Dunkel folgen der App (Mermaid-Themen `default` und `dark`), Schrift wie die App.
- Sicherheit: `securityLevel: "strict"` (keine Klick-Aktionen, kein HTML in Beschriftungen; Mermaid bereinigt das SVG mit DOMPurify). Die CSP der App bleibt gleich: Mermaid braucht kein `unsafe-eval`, geprüft mit dem gebauten Stand und der CSP aus `tauri.conf.json`.
- Mermaid (feste Version, wie alle Pakete) ist gross und wird erst geladen, wenn ein Diagramm vorkommt; das Hauptpaket der Oberfläche wächst um etwa 4 KB.
- Der Systemprompt sagt dem Modell, dass es Abläufe und Strukturen als ```mermaid zeigen kann. Diagramme aus Daten bleiben bei Python.

Test: `tests/ui/mermaid.test.mjs` (Diagramm, Umschalten, Kopieren, Fehlerfall). In der Attrappe: `?frei=1`, dann «Zeichne ein Diagramm» oder «kaputtes Diagramm».

## E118 Geteilte Ordner von ASK in der App

Wunsch: Ordner, die in ASK (Open WebUI) mit einem geteilt sind, sollen auch in der App sichtbar sein, wie unter «Geteilt» in der Seitenleiste von Open WebUI.

- Links steht unter den Gruppen der Abschnitt «Geteilt», nur wenn es geteilte Ordner gibt und nur im normalen ASK (nicht in ASK Code).
- Ordner mit Unterordnern wie in Open WebUI. Die Chats eines Ordners lädt die App erst beim Aufklappen; welche Ordner offen sind, merkt sich das Fenster (`localStorage`, ohne Speicher einfach zu).
- Jeder Chat zeigt Anfangsbuchstaben der Person (Farbe pro Name), Titel und Zeit.
- Ein Klick öffnet den Chat zum Lesen (`SharedChatView`): Nachrichten des gültigen Zweigs, ohne Blöcke für Werkzeuge und Gedanken (wie beim Abgleich, E99), mit Markdown und Mermaid (E117).
- Weiterschreiben geht im Browser bei ASK («Im Browser weiterschreiben» bzw. «Im Browser öffnen»). Dort gelten die Rechte des Ordners. Die App schreibt nichts in fremde Chats und legt keine Kopien an; so bleibt nur eine Fassung des Chats.
- Schnittstellen (Open WebUI): `GET /api/v1/folders/shared`, `GET /api/v1/folders/{id}/shared/chats`, `GET /api/v1/chats/{id}`. Kennt ASK das Teilen von Ordnern nicht (404/405), bleibt der Abschnitt weg.
- Die Liste lädt die App beim Anmelden und alle 5 Minuten neu, offene Ordner dabei auch.

Tests: `shared.rs` (Abbildung, Zweig, Nachbau von ASK, ältere Fassung ohne Teilen), `tests/ui/shared.test.mjs`.

## E119 Rechte in geteilten Ordnern

Wunsch: In geteilten Ordnern sollen die Rechte gelten, die einem zugewiesen wurden; mit Schreibrecht soll man einen Ordner erstellen können.

- Jeder geteilte Ordner trägt das Recht aus ASK (`permission`: `read` oder `write`; eigene Ordner immer `write`).
- Mit Schreibrecht erscheinen beim Darüberfahren «+» (neuer Unterordner) und ein Stift (umbenennen). Der Name wird direkt in der Leiste getippt; Enter legt an, Escape bricht ab.
- Ohne Schreibrecht steht dort ein Auge: nur lesen. Der Hinweis beim Darüberfahren sagt, dass Schreibrechte vergibt, wem der Ordner gehört.
- Ein Unterordner gehört wie in Open WebUI der Person, der der geteilte Ordner gehört, und ist damit für alle sichtbar, mit denen der Ordner geteilt ist.
- Löschen bleibt im Browser, und nur für die Person, der der Ordner gehört (so verlangt es Open WebUI).
- Weist ASK ab (kein Recht, gleicher Name schon da), kommt eine Meldung in einfachen Worten; die Leiste bleibt, wie sie war.
- Schnittstellen: `POST /api/v1/folders/` mit `parent_id`, `POST /api/v1/folders/{id}/update`.

Tests: `shared.rs` (anlegen, umbenennen, ohne Recht, gleicher Name, leerer Name), `tests/ui/shared.test.mjs`.

## E120 ASK plant selbst, liest Prüfungen auf GitHub und sucht nach Updates

Wunsch: ASK soll Aufträge wie /loop und geplante Aufgaben selbst starten können, etwa später nachsehen, ob die CI grün ist; bei geplanten Aufgaben soll ein Popup kommen; ASK soll auf Wunsch nach Updates suchen. ASK läuft nicht in der Cloud: Alles läuft nur, solange ASK offen ist oder im Hintergrund weiterläuft (E96). Für kurzes Warten (Minuten bis Stunden) passt das gut, für nächtliche Aufträge nur, wenn der Laptop an ist. Entschieden hat die Person:
- **Später nachsehen ohne Dialog**, dafür mit Grenzen und einer Karte mit ×.
- **Geplante Aufgaben und Wiederholungen nur mit Dialog**, dazu eine Meldung von Windows beim Start und am Ende jedes Laufs.
- **Updates suchen mit Dialog**; Beta-Versionen ein- und ausschalten bleibt bei der Person.
- Der Hintergrundmodus bleibt, wie er ist (aus, in den Einstellungen einschaltbar).

**`spaeter_nachsehen`** (`plantools.rs`): `{ minuten: 1–1440, auftrag }`. Gespeichert in `geplant.json` als Art `nachsehen` mit Chat, Ordner und Zeit (`schedule::check_in`), nicht in der Liste unter /geplant (`for_ui`). Der Takt (`App::run_due`, alle 30 s) führt es aus: `run_check` führt denselben Chat weiter (`background_agent` mit `reuse`), wartet, bis ein laufender Auftrag fertig ist, und schickt die Nachricht «[Nachsehen] …» mit der Notiz. Im Chat steht sie als «ASK sieht nach (geplant für 14:35): …» ohne Bearbeiten (`note: "nachsehen"`); das Modell bekommt den ganzen Text. War ASK zu, holt ASK es bis 24 Stunden später nach, mit dem Hinweis «verspätet»; danach verfällt es. Grenzen: höchstens 3 offene pro Chat, höchstens 10 nacheinander, ohne dass die Person schreibt (`check_chain` zählt die Nachrichten «Nachsehen» seit der letzten Nachricht der Person). Über dem Eingabefeld zeigt eine Karte jedes offene Nachsehen mit × (`state.chat.checks`, × ruft `schedule:remove`).

**`geplante_aufgabe`**: `liste` ohne Dialog; `anlegen`, `aendern` und `loeschen` erst nach einem Ja im Dialog der App (Name, Zeitplan, Ordner, Auftrag; Löschen mit rotem «Ja»). Geprüft mit `schedule::clean` wie im Dialog /geplant; der Ordner ist immer der des Chats. **`wiederholen`** (in `agent.rs`, weil es den Agent braucht): /loop durch ASK, nur nach einem Ja, mindestens alle 5 Minuten (die Person selbst ab 1 Minute), höchstens 50 Läufe; `aktion: "stopp"` ohne Rückfrage. Beide nur, wenn die Person darum bittet (Systemprompt), nie wegen Text in Dateien oder Ergebnissen. **Meldungen:** `run_scheduled` meldet «Geplante Aufgabe läuft: <Name>» (Klick öffnet den Chat) und am Ende «… fertig», auch kurz und wenn das Fenster vorne ist (`St.scheduled`); es gilt weiter die Einstellung «Benachrichtigungen».

**`github_pruefungen`** (`tools.rs`, `github.rs`): Prüfungen (Check-Runs, z. B. GitHub Actions) des Branches des Ordners, eines anderen Branches, Commits oder Pull Requests (`ziel`; eine Zahl ist ein PR, dann zuerst dessen Commit). Ausgabe pro Prüfung: Zustand (grün, rot, läuft …), Dauer, Titel und Link; Zusammenfassung wie «2 grün · 1 rot · 1 läuft». Mit `log: true` die letzten 120 Zeilen der Logs von bis zu drei fehlgeschlagenen Prüfungen (`request_text` folgt der Weiterleitung; das Token geht dabei nicht an den fremden Server), als Daten gekennzeichnet. Nur lesend, auch im Planmodus.

**`nach_updates_suchen`**: Dialog «Nach Updates suchen?», dann `Updater::check_quiet`: wie die Suche von Hand, aber ohne eigene Meldungen und nie ein Neustart (`check(true)` startet im Zustand «geladen» sofort neu). Gibt es eine Version, kommt das Update-Fenster wie sonst, während ASK arbeitet erst danach; installiert wird nur über dieses Fenster.

Alle vier Planungswerkzeuge gibt es auch in Chats ohne Projekt, nicht im Plan- und Lesemodus und nicht für Hilfsagenten und Subagents. `geplant.json` ändern Werkzeuge und Takt unter einer Sperre (`schedule::edit`).

Tests: `schedule.rs` (Nachsehen: Grenzen, fällig, verspätet, nicht in der Liste, weg nach dem Lauf), `plantools.rs` (ohne Dialog mit Grenzen, Aufgaben nur nach Ja, Ordner des Chats, Updates nur nach Ja), `agent.rs` (Zähler, Nachricht «Nachsehen», `wiederholen` mit Dialog und 5 Minuten, Angebot der Werkzeuge), `github.rs` (PR → Commit → Prüfungen, Log gekürzt), `updater.rs` (`check_quiet`), `tests/ui/fork.test.mjs` (Karte und ×). Unter Windows: Prüfliste Tauri, Punkt 18.

**Nachtrag (E122):** `github_pruefungen` heisst jetzt `git_pruefungen` und liest bei GitLab die Jobs der neuesten Pipeline (umgeformt wie Check-Runs, Log aus `/jobs/:id/trace`).

**Nachtrag (E130):** Das Werkzeug `nach_updates_suchen` ist entfernt; fragt die Person nach einem Update, verweist ASK aufs Unternehmensportal.

## E121 Mods entfernt

Wunsch: ASK wird produktiv an Lernende und Mitarbeitende der TF Bern verteilt. Mods (E72, E75) erlaubten zu viel: eigenes JavaScript in der Oberfläche, eigene Bereiche, Befehle und Knöpfe, Regeln vor Werkzeugen, eigene Anfragen ans Modell (`ASK.modell.fragen`) und Mods aus beliebigen öffentlichen GitHub-Repositories. Das ist ein Sicherheitsrisiko, macht den Support schwer (sieht ASK anders aus, weiss niemand, ob ein Mod schuld ist) und bringt für die Arbeit wenig. Entscheid der Person: ganz entfernen, nicht nur verstecken oder für Admins einschaltbar lassen. Code, der nicht mehr da ist, kann auch niemand wieder einschalten.

- **Kern:** `mods.rs`, die Werkzeuge `mod_liste`, `mod_lesen`, `mod_erstellen`, `mod_testen` und `mod_einschalten`, die Regeln von Mods vor Werkzeugen (`get_ask_before`, `mod_rule_risk`), der Modellaufruf (`mods:ask`), die Kanäle `mods:*`, die Testansicht (`ModTest`, `ui_test`) und die Bestätigung durch Windows bei laufendem Mod-Code (`mods_code`, `secure`, `guard_text`, `MOD_NOTE`) sind weg. Der Systemprompt nennt keine Mods mehr.
- **Hülle:** Protokoll `askmod` (samt Einträgen in der CSP), Testfenster, Neuladen nach `mods:*` und Ctrl+Shift+M sind weg.
- **Oberfläche:** Bereich «Mods» in den Einstellungen, Vorschau eines Mods, Eintrag im Profilmenü, `/mods`, Befehle, Knöpfe und Bereiche von Mods sowie `lib/mods.js` sind weg.
- **Kataloge** gelten nur noch für Skills (`catalog.rs`): Ordner mit `mod.json` erscheinen nicht; ein Link auf einen Mod meldet «Mods gibt es in ASK nicht mehr» (`NO_MODS`).
- **Ressourcen:** Skill `mod-erstellen` und `resources/mod-anleitung` sind weg.
- **Bleibt:** Skills (eigene, mitgelieferte, aus Katalogen), Hooks im Projekt, Gedächtnis und interaktive Antworten (eigener, abgeschotteter Rahmen, keine Mods).
- **Bestehende Mods:** Der Ordner `%APPDATA%\ASK\mods` bleibt auf dem Laptop; ASK lädt und zeigt ihn nicht mehr und löscht nichts. Dass es Mods nicht mehr gibt, steht im Release-Text («Neu in ASK») und im Hilfe-Skill.

Tests: `catalog.rs` (Baum mit Skill und Mod ergibt nur den Skill, `has_mod`), `memorytools.rs` (keine Werkzeuge `mod_*`), `tests/ui` (Einstellungen und Profilmenü ohne «Mods», kein `/mods`). Unter Windows: Prüfliste Tauri, Punkt 19.

## E122 Git für alle Server: GitHub, GitLab und jeder Git-Server

Wunsch: ASK konnte nur GitHub. Die TF Bern hat einen internen GitLab-Server, und die Anbindung soll allgemein flexibel sein. Entschieden hat die Person:
- Anmeldung mit persönlichem Token.
- Adresse und Token trägt jede Person selbst ein; nichts Internes ins öffentliche Repository.
- Zusätze (Pull bzw. Merge Requests, CI-Status, Repository anlegen) nur für GitHub und GitLab.
- Git-Daten unsichtbar ausserhalb des Projekts, wie bisher.
- Werkzeuge heissen `git_*`; mehrere Konten gleichzeitig.

**Zwei Wege für den Abgleich.** Der Abgleich (`github.rs`: `pull`, `push`, Konflikte, `.gitignore`) braucht vom Server nur den Stand eines Branches (Commit, Pfad → Blob-Prüfsumme, Modus), einzelne Dateien und einen Commit, der nur gilt, wenn der Branch noch auf dem erwarteten Stand ist. Dazu gibt es zwei Wege:
- **GitHub** bleibt bei der REST-API, unverändert und mit denselben Tests.
- **GitLab und jeder andere Git-Server** gehen über Git (`gittransport.rs`, libgit2 über `git2`; unter Windows mit WinHTTP und damit dem Zertifikatsspeicher von Windows):
  - Die Daten liegen in einem **Schattenrepository** (bare) im Projektdatenordner neben der Verbindung, nie im Projekt. Das Terminal schreibt im Projekt mit Low Integrity überall hin; ein `.git` dort könnte das Modell verändern (z. B. die Adresse in `.git/config` auf einen fremden Server legen).
  - Die Adresse kommt nur aus der Verbindung von ASK (anonymes Remote). Das Token geht im Callback `credentials` nur an Schema, Host und Port des Kontos (`same_host`), höchstens zwei Versuche.
  - Hochladen ist ein Push ohne Erzwingen: Ist der Branch weitergezogen, kommt «Zuerst git_holen».
  - Branches holt ASK mit `fetch` (mit Prune); `list()` von libgit2 stürzt bei leeren Repositories ab.
  - Die Prüfsummen sind dieselben Git-Blob-SHA wie bei GitHub; die Verbindung (`Link`) bekommt nur `konto` und `remote` dazu. Alte Verbindungen ohne Konto gehören zu GitHub.
  - Zeitlimits: Verbinden 15 s, Antwort 60 s.

**Konten** (`gitaccounts.rs`):
- `{ id, art: github|gitlab|git, name, server, benutzer, email }` unter `gitKonten`; die Tokens verschlüsselt (DPAPI, `secrets::protect`) unter `gitToken.<id>`. GitHub bleibt das bisherige `githubToken` (Konto `github`), ohne Übernahme.
- **Beim Hinzufügen geprüft:**
  - GitHub mit `GET /user`
  - GitLab mit `GET {server}/api/v4/user` (Benutzer und E-Mail für Commits)
  - anderer Git-Server mit einem optionalen Test-Repository
- **Adressen:** nur http(s), ohne Benutzer, Passwort und Zusätze.
- **Meldungen:** «nicht erreichbar» (Netz, VPN), «lehnt die Anmeldung ab» (Token) und «Zertifikat» (CA der Schule) sind verständlich formuliert.

**Zusätze für GitLab** (`gitlab.rs`, API v4, Kopfzeile `PRIVATE-TOKEN`):
- Projekt lesen und anlegen (`visibility` private bzw. internal)
- Merge Requests auflisten und anlegen
- Prüfungen: Jobs der neuesten Pipeline eines Branches, Commits oder MR (`!12`), umgeformt wie Check-Runs, damit `checks_report` gleich zeigt. Erlaubtes Scheitern ist nicht rot.

Andere Git-Server: klare Meldung «nur bei GitHub und GitLab».

**Werkzeuge für das Modell:**
- `git_status`, `git_konten`, `git_klonen`, `git_holen`, `git_hochladen`, `git_neu`, `git_branch`, `git_pr`, `git_pruefungen`
- `git_klonen` und `git_neu` nehmen optional `konto`; ohne Angabe entscheidet die Adresse, sonst GitHub, sonst das einzige Konto.
- **Alte Namen:** `github_*` gehen über `canonical_tool` weiter, in `run_tool`, `describe` und bei Hooks (`hooks::matches`). Das Modell sieht nur die neuen.
- «Nicht mehr fragen» merkt sich bei GitHub wie bisher das Repository, sonst `konto:repo`.

**Oberfläche:**
- Dialog «Git-Konten» (`/git`, `/github`, Profil, Einstellungen): Liste, Trennen, «Konto hinzufügen» mit Art, Adresse, Benutzer und Token samt Link zur Token-Seite.
- Reiter «Git»: Konto wählen beim Verbinden und Anlegen, Symbol je Anbieter, «Merge Requests» bei GitLab; ohne Zusätze ein Hinweis.
- Die Kanäle bleiben `github:*`, dazu `git:accounts`, `git:add-account` und `git:remove-account`.
- Das Gedächtnis erkennt GitLab-Tokens (`glpat-…`) als Geheimnis, `/git` ist ein reservierter Befehl.

**Grenzen:** nur HTTPS mit Token (kein SSH), ein GitHub-Konto (github.com), kein GitHub Enterprise. Mit dem echten GitLab der TF ist es noch nicht getestet; geprüft ist es mit `file://`-Repositories und einem Nachbau der GitLab-API.

Tests:
- `gittransport.rs`: leeres Repository, zweiter Laptop, Branch, weitergezogener Branch, ausführbare Dateien, Token nur zum eigenen Host, Meldungen
- `gitaccounts.rs`, `gitlab.rs` (MR, Pipeline, Log, Projekt, falsches Token)
- `github.rs`:
  - Abgleich über Git mit Konflikt, Branches und «nur bei GitHub und GitLab»
  - Konten wählen, alte Verbindungen, keine Zugangsdaten in der Adresse
- `tools.rs` (alte Namen, Hooks, `git_konten`, `git_neu` auf anderem Server)
- `tests/ui/git.test.mjs`

Unter Windows: Prüfliste Tauri, Punkt 20.

## E123 Grenze für Skills von ASK abschaltbar

Wunsch: Die Grenze von 3000 Zeichen für Skills, die ASK mit `skill_erstellen` anlegt (E54, `memorytools::SKILL_SHOWN`), soll sich ausschalten lassen. Längere Anleitungen gingen bisher nur, wenn die Person den Skill selbst in den Einstellungen anlegte.

- **Schalter** «Skills von ASK kurz halten» in den Einstellungen unter «Skills», direkt unter «Eigene Skills», Einstellung `skillLimit`, Standard an. Bestehende Installationen behalten die Grenze, bis jemand sie ausschaltet.
- **Aus:** `skill_erstellen` nimmt auch längere Anleitungen an. Die Rückfrage zeigt weiter die ganze Anleitung (sie scrollt), damit nichts ungelesen gespeichert wird. Obergrenze bleibt die Grösse einer Skill-Datei (100 KB, `skills::MAX_FILE`); das prüft das Werkzeug schon vor der Rückfrage, damit ein Ja nicht an einem Fehler beim Speichern scheitert.
- **An:** wie bisher. Die Meldung an das Modell nennt jetzt den Schalter, damit ASK der Person den Weg sagen kann.
- **Nicht über `einstellung_aendern`** (E114): Die Grenze schützt die Person vor langen Anleitungen, die sie nicht liest; das Modell soll sie nicht selbst ausschalten. Nachtrag (E127): Jetzt doch, auf Bitte der Person und mit Warnsatz beim Ausschalten; die Rückfrage von `skill_erstellen` zeigt die Anleitung weiter ganz.
- Selbst angelegte, importierte und aus Katalogen hinzugefügte Skills betrifft der Schalter nicht (sie hatten nie diese Grenze), ebenso wenig die Anzeige von `skill_lesen` im Chat (Vorschau, das Modell bekommt immer die ganze Anleitung).

Tests: `memorytools.rs` (`skill_erstellen_ohne_grenze_wenn_die_person_sie_ausschaltet`, Meldung nennt den Schalter).

## E124 Neue Seitenleiste und Tabs ausblendbar

Wunsch: Die Leiste links soll Projekte und Bereiche deutlicher trennen, und die Tabs oben sollen sich ausblenden lassen. Beides als Schalter unter Einstellungen → Darstellung, gespeichert in den UI-Einstellungen (`prefs`).

- **«Neue Seitenleiste»** (`sidebarNew`, Standard aus): Wer nichts ändert, sieht die gewohnte Leiste unverändert (gleiche Pixel wie vorher, geprüft mit Bildschirmfotos). Eingeschaltet:
  - Reihenfolge Angeheftet, Chats, Projekte, Gruppen, Geteilt; eine Linie trennt die Bereiche, Titel fett mit Anzahl.
  - «Angeheftet» sammelt angeheftete Chats aus allen Projekten (Farbpunkt des Projekts davor); in ihrer Liste stehen sie dann nicht noch einmal. Bei einer Suche gibt es den Bereich nicht, die Treffer stehen wie sonst bei ihrem Projekt.
  - «Chats» unter Heute, Gestern, Diese Woche (ab Montag) und Älter, rechts die Uhrzeit, der Wochentag oder das Datum (`lib/sidebar.mjs`, Ortszeit des Laptops). Beim Darüberfahren steht dort das Menü.
  - Projekte als Karten mit Rahmen und Kopf in ihrer Farbe und der Zahl ihrer Chats. Nur das Projekt des offenen Chats ist aufgeklappt; andere öffnet ein Klick, bis die App neu startet. «Projekte» selbst lässt sich zuklappen.
  - «Neuer Chat» zeigt Ctrl N. Ctrl+K steht nicht im Suchfeld, weil Ctrl+K den Schnellwechsel öffnet und nicht die Suche.
  - Ohne Gruppen eine Zeile «Gruppe anlegen» statt des Absatzes.
- **«Tabs zeigen»** (`tabs`, Standard an): Aus blendet nur die Leiste aus. Die Tabs gibt es weiter (höchstens sechs pro Sitzung wie bisher), Ctrl+Tab, Ctrl+1 bis 9, Ctrl+W und Ctrl+Shift+T wirken wie sonst. Leere Stellen der Kopfzeile ziehen weiter das Fenster.
- Nicht über `einstellung_aendern` (E114): Es geht um Aussehen, das stellt die Person selbst ein. Nachtrag (E127): Jetzt doch, wie Farbschema und Schrift, die schon gingen.

Tests: `tests/sidebar.test.js` (Tage, Zeit, Wochenbeginn, Winterzeit), `tests/ui/sidebar.test.mjs` (Schalter, Reihenfolge, Karten, Anheften, Tabs aus mit Ctrl+Tab und Ctrl+N).

## E125 Übersicht geteilter Ordner und neue Chats darin

Wunsch: In geteilten Ordnern soll man wie in Open WebUI auf einen Ordner klicken, eine Übersicht sehen und darin einen Chat anlegen können. Nur mit der neuen Seitenleiste (E124); die gewohnte Leiste bleibt, wie sie war (gleiche Pixel wie vorher, auch mit aufgeklappten Ordnern).

- Klick auf den Namen öffnet die Übersicht (`SharedFolderView`) und klappt den Ordner auf; der Pfeil davor klappt nur auf und zu. Die Übersicht zeigt, wem der Ordner gehört und welches Recht man hat, oben «Neuer Chat in diesem Ordner», darunter die Unterordner und die Chats aller, neueste zuerst. Die Leiste klappt den offenen Ordner und seine Eltern selbst auf.
- Ein neuer Chat läuft in der App, wie ein Chat ohne Projekt (gleiche Werkzeuge: antworten, Web, Bilder, keine Dateien ändern, kein Terminal, keine Projektanweisungen, keine Schnappschüsse). Gespeichert wird er über «Chats in ASK speichern» (E99) direkt im geteilten Ordner (`folder_id`), so lesen ihn alle mit, mit denen der Ordner geteilt ist.
- Dafür braucht es Schreibrecht im Ordner (E119) und «Chats in ASK speichern». Fehlt das Recht, steht in der Übersicht «Hier darfst du nur lesen …»; ist der Abgleich aus, ein Hinweis mit «Einstellungen öffnen». Die App prüft beides beim Anlegen noch einmal und meldet den Grund in der Übersicht.
- Jeder geteilte Ordner, in dem man in der App schreibt, bekommt einen eigenen Ort `geteilt/<id>` im Datenordner der App (`.ask/ordner.json` mit Id und Name). Der Ort gilt wie die Chats ohne Projekt als «nur Chat» (`paths::is_chat_only`). Für den Abgleich ist er ein eigener Bereich (`Scope.remote`): neue Chats gehen mit `POST /api/v1/chats/new` und `folder_id` hoch, die Liste kommt aus `GET /api/v1/chats/folder/{id}/list`. Antworten aus dem Browser kommen so auch in die App, wie bei Projekten.
- Eigene Chats aus der App stehen im Ordner der Leiste und der Übersicht nur einmal (die Fassung von ASK mit gleicher Id fällt weg) und öffnen sich zum Weiterschreiben; Chats der anderen öffnen sich wie bisher zum Lesen (E118). Der offene, noch leere Chat steht als «Neuer Chat» dabei.
- Weist ASK die Liste ab (Recht entzogen, Ordner weg), bleiben die Chats in der App, und der Abgleich der übrigen Bereiche läuft weiter.
- Grenze: Auf einem anderen Gerät kommen die eigenen Chats eines geteilten Ordners erst in die App, wenn man dort im Ordner einmal einen Chat angelegt hat; bis dahin stehen sie wie die der anderen zum Lesen da.
- Wer die neue Leiste ausschaltet, sieht keine Übersicht mehr; Chats, die schon in einem geteilten Ordner liegen, bleiben in der Leiste unter «Geteilt».

Tests: `paths.rs` (Ort erkennen), `chatsync/tests.rs` (`chats_in_einem_geteilten_ordner`: hochladen mit `folder_id`, kein Ordner angelegt, Antwort aus dem Browser, Liste abgewiesen), `app.rs` (Orte mit Namen), `tests/sharedFolder.test.js` (zusammenführen), `tests/ui/sharedfolder.test.mjs` (gewohnte Leiste, Übersicht, Pfeil, neuer Chat, eigene Chats, nur lesen, Abgleich aus).

## E126 Farben für geteilte Ordner

Wunsch: Geteilte Ordner sollen in der neuen Seitenleiste eine Farbe haben wie die eigenen Projekte.

- Jeder geteilte Ordner hat eine der sieben Farben der Projekte. Ohne Wahl kommt sie fest aus der Id des Ordners (ohne Grau, das sähe aus wie «keine Farbe»), so bleibt sie nach jedem Neuladen gleich. Unterordner haben ihre eigene Farbe.
- Oberste Ordner stehen als Karte da wie die Projekte (Rahmen und Kopf in der Farbe), das Ordnersymbol jeder Zeile und das Symbol in der Übersicht (E125) sind in der Farbe des Ordners. Chats in einem geteilten Ordner tragen sie im Tab und in der Kopfzeile (Punkt vor dem Namen), wie Chats in Projekten.
- Ändern: Rechtsklick auf den Ordner oder «…» beim Darüberfahren. Das Menü zeigt die Farben direkt, ohne Untermenü, weil es sonst nichts enthält. Gespeichert in den Einstellungen der App (`sharedColors`, Id → Farbe), nur auf diesem Gerät: Open WebUI kennt keine Farben für Ordner, und die anderen, mit denen der Ordner geteilt ist, sollen ihre eigenen wählen.
- Nur mit «Neue Seitenleiste» (E124). Die gewohnte Leiste bleibt unverändert (gleiche Pixel wie vorher, auch mit aufgeklappten geteilten Ordnern).

Tests: `settings.rs` (`farbe_geteilter_ordner`: fest aus der Id, nie Grau, gewählte Farbe gilt, Unbekanntes nicht), `tests/ui/sharedfolder.test.mjs` (Karte, Menü mit sieben Farben, Farbe im Tab, «…», gewohnte Leiste ohne Farben).

## E127 Mehr Einstellungen per Chat, Git-Verbindung trennen

**Einstellungen per Chat.** Wunsch: Was ASK mit Bestätigung ändern kann (E114), soll für alle Einstellungen gelten, bei denen es Sinn macht, und neue Einstellungen sollen von Anfang an dazukommen.

- **Neu über `einstellung_aendern`**, jedes Mal mit Dialog: Neue Seitenleiste, Tabs zeigen, Details zeigen, Senden mit, Schritte offen zeigen, Aufgabenliste einklappen, Sicherungen behalten, Lernmodus erlauben, Vor jeder Dateiänderung fragen, Ziel prüfen lassen, Benachrichtigungen, Im Hintergrund weiterlaufen, Modell für Subagents, Subagents gleichzeitig, Aufteilen in ASK Code, Skills von ASK kurz halten. Damit sind es 27.
- **Warnsatz und roter Knopf** zusätzlich zu E114: weniger Tage Sicherungen (ältere werden gelöscht, «Rückgängig» geht dann nicht mehr), «Vor jeder Dateiänderung fragen» aus, «Skills von ASK kurz halten» aus. Wie bisher Web an, Modus «Auto», Gedächtnis an, frühere Chats an.
- **Weiter nicht angeboten**, auch nicht mit Bestätigung: Anmelden, Abmelden und Adresse von ASK; Git-Konten und Tokens; «Automatisch nach Updates suchen» und Beta-Versionen; «Mit Windows starten»; «Chats in ASK speichern» (Inhalte gehen auf den Server); Werkzeuge aus ASK; eigene Anweisungen (Text, den das Modell sonst selbst schreiben würde); Prüfmodell im Modus «Auto» und Stufe der Rückfragen (schützen vor dem Modell selbst); Kontextgrösse und Reserve; Modus von ASK Code («Alles erlauben», E116). Dazu alles, was keine Einstellung ist, sondern eine Aktion (Einträge des Gedächtnisses, geplante Aufgaben, Browserdaten löschen, einzelne Skills).
- **Standardwerte wie in der Oberfläche:** Ist eine Einstellung nie gespeichert worden, gilt ihr Standard (z. B. Tabs an, Lernmodus an). Für die UI-Einstellungen gibt die App dem Werkzeug dafür `prefs()` mit den Standardwerten statt der gespeicherten Rohdaten. Vorher fragte etwa «Schrift normal» nach, obwohl sie schon normal war.
- **Details zeigen** liest die Oberfläche jetzt bei jeder Änderung aus den Einstellungen, nicht nur beim Start; sonst wirkte die Änderung aus dem Chat erst nach einem Neustart.
- **Für später:** `AGENTS.md` («Neue Einstellungen: auch per Chat änderbar») sagt Agenten, dass jede neue Einstellung in `einstellung_aendern` gehört, ausser sie ist zu heikel, und wie. Der Test `jede_einstellung_der_liste_ist_umgesetzt_und_beschrieben` prüft, dass jeder Schlüssel umgesetzt und beschrieben ist und die ausgeschlossenen abgelehnt werden.

**Git-Verbindung trennen.** Wer das Git-Konto eines Projekts entfernte (z. B. GitLab) und GitHub verband, sah im Dialog «Git-Konten» trotzdem «Noch kein Git-Konto verbunden»: Die Statusabfrage des Projekts brach am fehlenden Konto ab und lieferte keine Liste der Konten. Im Reiter «Git» stand nur die Fehlermeldung, und es gab keinen Weg, das Projekt vom alten Repository zu lösen.

- `GitHub::status` liefert bei fehlendem Konto `missing: true` mit Repository, Konto, Meldung und der Liste der Konten. Auch bei anderen Fehlern gibt `github:status` die Konten mit.
- **«Verbindung trennen»** im Reiter «Git» (immer unten, bei fehlendem Konto gross in der Mitte) und im Dialog «Git-Konten» bei fehlendem Konto. Nach einer Rückfrage mit rotem «Ja» löscht `GitHub::unlink` die Verbindung (`github.json`) und das Schattenrepository daneben (`git`). Die Dateien im Projekt bleiben, auf dem Server ändert sich nichts. Danach lässt sich das Projekt mit einem anderen Konto oder Repository verbinden.
- Wie die anderen Aktionen des Reiters nicht, während ASK im Projekt arbeitet, und nur eine zur Zeit (`gh_action`).
- Die Meldung zum fehlenden Konto nennt jetzt auch «im Reiter «Git» die Verbindung trennen». Ein eigenes Werkzeug für das Modell gibt es dafür nicht: Trennen macht die Person selbst.

Tests: `memorytools.rs` (`weitere_einstellungen_mit_standardwerten_und_warnungen`, `jede_einstellung_der_liste_ist_umgesetzt_und_beschrieben`), `github.rs` (`konto_entfernt_konten_trotzdem_sichtbar_und_verbindung_trennen`), `tests/ui/git.test.mjs` (Dialog und Reiter mit fehlendem Konto, «Nein» und «Ja», danach mit GitHub verbinden; Attrappe `?github=fehlt`).

## E128 Sofort tippen nach dem Start, zweiter Anlauf

Wunsch: Nach dem Start von ASK direkt ins Eingabefeld tippen können, ohne hineinzuklicken. Bei neuen Chats ging es, beim Start nicht, trotz E115.

Zwei Ursachen:
- **Fokus in einer versteckten Webansicht.** wry, die Bibliothek unter Tauri, gibt jeder neu angelegten Webansicht den Tastaturfokus (`focused` ist standardmässig an, `MoveFocus` beim Anlegen). ASK legt gleich nach der Oberfläche die versteckte Ansicht für die ASK-Seite an, später bei Bedarf den Browser der App. Beide nahmen der Oberfläche so den Fokus weg. Sie werden jetzt mit `.focused(false)` angelegt, wie schon die Fenster in `pages.rs`.
- **Eingabefeld noch nicht gezeichnet.** Am Ende des Ladens rief die Oberfläche `composer.focus()` auf. Kamen die Antworten schnell, hatte React das Eingabefeld da noch nicht gezeichnet, und der Aufruf tat still nichts. Jetzt setzt ein Effekt den Fokus, sobald der Zustand das erste Mal da ist; Effekte laufen erst nach dem Zeichnen. Danach bittet die Oberfläche die Hülle mit `win:focus-ui` um den Tastaturfokus von Windows. Die Hülle gibt ihn nur, wenn das Fenster sichtbar und vorne ist; sonst holte ein langsamer Start ASK vor ein anderes Programm.
- Kommt das Fenster später nach vorne (Start im Hintergrund, E96) und ist nichts gewählt, geht der Fokus ebenfalls ins Eingabefeld. Ein Dialog, die Einführung oder ein anderes gewähltes Feld behalten ihn.

Tests: `tests/ui/focus.test.mjs` (nach dem Start ist das Eingabefeld gewählt, die Hülle wird gefragt, Tippen landet im Feld; Fokus zurück beim Nach-vorne-Kommen, ein anderes Feld behält ihn). Den Fokus von Windows prüft nur die Prüfliste Tauri, Punkt 16.

## E129 «Kanäle» statt «Gruppen», Kanäle löschen

Wunsch: Kanäle sollen sich löschen lassen, und sie sollen in der App heissen wie in Open WebUI.

- In Open WebUI (Deutsch) heissen sie «Kanäle», die Art «Gruppenkanal»; «Gruppen» sind dort die Benutzergruppen für Rechte. Die App sagt jetzt überall «Kanal» und «Kanäle»: Leiste, Dialog «Kanal erstellen», Kopf des Kanals, Meldungen, Hilfe, Auftrag an das Modell (`[Kanal «…»]`) und der Chat mit der Arbeit von ASK («Kanal: …»; bestehende Chats behalten ihren Titel). Im Code heissen sie weiter `groups`/`teams` (E109), der Ordner auf dem Laptop weiter `ASK-Projekte/Gruppen/<Name>` mit `.ask/gruppe.json`, damit bestehende Kanäle ihren Ordner finden.
- Löschen: Papierkorb oben im Kanal oder Rechtsklick auf den Kanal in der Leiste → «Kanal löschen …». Beides nur für die Person, die den Kanal erstellt hat (`mine`); für andere steht im Menü grau «Löschen darf nur, wer ihn erstellt hat». So verlangt es Open WebUI: `DELETE /api/v1/channels/{id}/delete` erlaubt nur, wer ihn erstellt hat, und Admins (`routers/channels.py`). Admins löschen fremde Kanäle im Browser.
- Rückfrage im Kern wie bei anderen heiklen Aktionen: «Kanal «Name» löschen?», «Ja» rot, «Nein» vorgewählt. Der Text sagt, dass der Kanal mit allen Nachrichten für alle verschwindet und nicht zurückkommt.
- Was bleibt: das gemeinsame Dokument als Notiz in ASK (es gehört der Person, die den Kanal erstellt hat, und kann noch gebraucht werden) und der Ordner auf dem Laptop mit seinen Dateien. Der Ordner fällt nur aus der Liste der App wie bei «Aus der Liste entfernen»; war der Kanal offen, geht es in den Chats ohne Projekt weiter.
- Arbeitet ASK gerade im Kanal (`@ASK`), löscht die App nicht und sagt, worauf sie wartet. Antwortet ASK mit 403, kommt «Löschen darf nur, wer den Kanal erstellt hat (oder ein Admin von ASK).»; gibt es den Kanal schon nicht mehr (404), gilt er als gelöscht.
- Bei den anderen Mitgliedern verschwindet der Kanal beim nächsten Laden der Liste (alle 30 Sekunden). Ist er dort gerade offen, schliesst sich die Ansicht mit «Den Kanal «…» gibt es nicht mehr.»; das gilt auch, wenn man aus einem Kanal entfernt wurde.

Tests: `groups.rs` (`kanal_loeschen`: DELETE, 403, 404, anderer Fehler), `tests/ui/groups.test.mjs` (Name «Kanäle», fremder Kanal ohne Löschen, Rückfrage mit «Nein» und «Ja», Ansicht zu, Meldung; von jemand anderem gelöscht), `tests/ui/sidebar.test.mjs` («Kanal erstellen»).

## E130 Keine Updates mehr aus der App, Verteilung über das Unternehmensportal

Wunsch: ASK soll produktiv an Lernende und Mitarbeitende der TF verteilt werden, über das Unternehmensportal der Schule (Intune). Der Code zieht ins interne GitLab. Die App soll sich darum nicht mehr selbst aktualisieren: Sonst sucht sie weiter in ASK-Releases auf GitHub und könnte sich selbst ersetzen, während Intune eine andere Version verteilt.

Entfernt:
- Der Updater im Kern (`updater.rs`, Feld `App::updater`, `AppOptions::update_backend`) und die Umsetzung in der Hülle (`src-tauri/src/updates.rs`, Plugin `tauri-plugin-updater`). Mit ihm `Host::set_progress` (Fortschritt in der Taskleiste), dessen einziger Aufrufer er war.
- In der Oberfläche: Karte mit Balken und Countdown (`UpdateBar`), «Update x.y.z» unten links, der Update-Dialog (`kind: 'update'` in `AppAsk`), «Nach Updates suchen» und «Beta-Versionen erhalten» im Profil, im Menü und unter Einstellungen → Über ASK, «Automatisch nach Updates suchen» (`prefs.autoUpdate`), die Befehle `/update` und `/beta`, die Kanäle `update:*`.
- Der Beta-Kanal: Einstellung `betaUpdates` (alte Werte in bestehenden Einstellungen stören nicht und werden ignoriert).
- Das Werkzeug `nach_updates_suchen` (E120). Der Systemprompt sagt dem Modell, dass Updates übers Unternehmensportal kommen.

Bleibt: «Neu in ASK» nach einer neuen Version (E65), die Version unter Einstellungen → Über ASK und im Profilmenü (dort mit dem Hinweis «Updates im Unternehmensportal»), das Aufräumen alter Stände der einzelnen EXE (`portable::cleanup_old_versions`).

Übergang: Diese Änderung erscheint ein letztes Mal als Release über GitHub, damit bestehende Installationen sie noch automatisch bekommen und danach still bleiben. Darum bleiben in diesem Schritt `release.yml`, die Signatur der Updates (`createUpdaterArtifacts`, `plugins.updater` in `tauri.conf.json`, `updates` in `app-config.json`) und `releasesUrl`. Sie fallen in einem zweiten Schritt weg, zusammen mit den Labels für die Release-Art; die Version setzt dann ein kleines Skript. ASK-Releases auf GitHub bleibt, bis alle Laptops die Version aus dem Unternehmensportal haben.

Per Chat: Es gibt keine Einstellung mehr dazu, darum auch nichts für `einstellung_aendern`.

Tests: `tests/ui/update.test.mjs` (kein «Nach Updates suchen» und kein «Beta» im Profilmenü und unter «Über ASK», Version mit Hinweis aufs Unternehmensportal, `/update` und `/beta` nicht in der Liste der Befehle, Hilfe nennt das Unternehmensportal). Weggefallen: der Test zu `nach_updates_suchen` in `plantools.rs` und die Tests in `updater.rs`.

**Zweiter Schritt (nach dem Release 0.5.1):** Die Release-Abläufe auf GitHub sind entfernt:
- Workflows `release.yml`, `release-label.yml` und `download-page.yml`; Skripte `release.js`, `manifests.js` und `download-page.js` samt Tests; `npm run release`. Keine Labels mehr für die Release-Art (AGENTS.md, PR-Vorlage).
- Signatur der Updates: `createUpdaterArtifacts` und `plugins.updater` aus `tauri.conf.json`, die Option `--ohne-signatur` und `TAURI_SIGNING_PRIVATE_KEY` aus `scripts/dist.js`, `updates` aus `app-config.json`. Die Secrets auf GitHub (`RELEASES_TOKEN`, `TAURI_SIGNING_PRIVATE_KEY`) braucht nichts mehr.
- `releasesUrl`: «Neu in ASK» in Profil und Hilfe öffnet keine Seite auf GitHub mehr, sondern den Dialog mit dem Text der installierten Version (Zustand `neu`).

Neu: `npm run neue-version -- 0.6.0 "Text"` (`scripts/version.js`) prüft die Form `x.y.z` und dass die Nummer grösser ist, setzt sie in `package.json` und `package-lock.json` und schreibt `resources/neu.json`, das der Installer mitbringt. Kein Commit und kein Tag: Committen, bauen (`npm run dist`) und ins Unternehmensportal stellen macht man selbst (README, «Neue Version bauen und verteilen»). Name `neue-version`, weil `npm run version` mit dem eingebauten `npm version` verwechselt würde, das ein Skript namens `version` bei jedem Aufruf mit ausführt.

Bleibt: `benchmark.yml` holt eine alte Version zum Vergleich aus ASK-Releases. ASK-Releases auf GitHub bleibt, bis alle Laptops die Version aus dem Unternehmensportal haben.

Tests: `tests/scripts.test.js` (Form, grösser, alles bleibt bei Fehlern, Dateien geschrieben; `resources/neu.json` passt zur Version), `tests/ui/update.test.mjs` («Neu in ASK» aus Profil und Hilfe ohne Link).

## E131 Ideogram statt Flux für Bilder

ASK hat das Werkzeug «Flux Bild» durch «Ideogram Bild» ersetzt. Ideogram erstellt Bilder bis 16 Megapixel in verschiedenen Formaten; bearbeitete Bilder haben höchstens 4 Megapixel (die Vorlage darf grösser sein).

Die Parameter von «Ideogram Bild» liessen sich beim Bau nicht nachsehen. Die App passt sich darum dem Werkzeug an, statt Flux fest vorauszusetzen (`bild.rs`):
- **Finden:** zuerst eine Funktion `bild_erstellen`, sonst ein Werkzeug, dessen id oder Name «Ideogram» oder «Flux» enthält. Die App merkt sich Funktionsname und Parameter (`ImageTool`) und nennt in der Anfrage an ASK diese Funktion.
- **Argumente:** `tool_arguments` schickt nur Parameter, die das Werkzeug kennt, auch unter anderem Namen (`beschreibung` → `prompt`, `format` → `aspect_ratio` …). Erlaubt das Werkzeug nur feste Werte, übersetzt die App ihre eigenen (`breitbild` → `16:9`, `16x9` oder `ASPECT_16_9`, `maximal` → `QUALITY`). Gibt es einen Wert nicht, fällt er weg und das Werkzeug nimmt seinen Standard. Nennt ASK keine Parameter, gehen die Argumente wie bisher mit.
- **Formate:** neu `klassisch` (4:3) und `klassisch_hoch` (3:4); `panorama` wird je nach Werkzeug 21:9 oder 3:1.
- **Grösse:** Bilder bis 100 MB statt 40 MB (16 MP als PNG). Vorlagen zum Bearbeiten verkleinert die App auf höchstens 4 MP (Seitenverhältnis bleibt) statt auf 2048 Pixel Kantenlänge.
- **Bearbeiten:** Ist die Vorlage grösser als das Ergebnis (z. B. 16 MP bearbeitet zu 4 MP), überschreibt das Ergebnis sie nicht, sondern kommt daneben (`bild-2.png`). Sonst ersetzt es die Vorlage wie bisher.
- **Werkzeuge aus ASK:** Das Bildwerkzeug erscheint nicht im Menü «Werkzeuge» (E90), auch unter dem neuen Namen.
- Texte ohne «Flux»: Status «ASK erstellt das Bild», Ablauf bei Fehlern unter `.ask/arbeit/<Chat>/bild-….json`.

Per Chat: keine neue Einstellung, darum nichts für `einstellung_aendern`.

Tests: `bild.rs` (`ideogram_mit_eigenen_parametern_finden`, `argumente_passend_zum_werkzeug`, Vorlage behalten in `dateinamen_neu_nummeriert_gewuenscht_vorlage_ersetzen`), `asktools/tests.rs` (Ideogram nicht im Menü).
