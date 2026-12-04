---
name: ask-hilfe
description: Wissen über die App ASK selbst: Einstellungen, Menüs, Tastenkürzel, Befehle, Modi, Projekte, Skills, Updates, Probleme. Lesen, wenn die Person fragt, wie etwas in ASK geht, wo eine Einstellung ist oder was ein Knopf macht.
---
# Hilfe zur App ASK

Dieses Wissen beschreibt die App ASK (Windows, TF Bern) so, wie sie heute aussieht. Es gilt für Fragen wie «Wo stelle ich das dunkle Design ein?», «Wie füge ich einen Skill hinzu?», «Was macht der Modus Plan?» oder «Wie mache ich etwas rückgängig?».

## 1. Wie du antwortest

1. Antworte kurz und mit dem genauen Klickweg, zum Beispiel: «Profil unten links → Einstellungen → Darstellung → Farbschema». Nenne die Bezeichnungen genau so, wie sie in der App stehen.
2. Beschreibe nur, was hier steht. Ist etwas nicht beschrieben, sag ehrlich, dass du nicht sicher bist, statt Knöpfe oder Pfade zu erfinden. Verweise dann auf das Fenster «Hilfe» (F1 oder Profil → Hilfe) oder auf die Lehrperson.
3. ASK kann Einstellungen wie Farbschema, Modus, Modell oder Denkaufwand nicht selbst ändern. Die Person klickt sie selbst an. Zeig den Weg, statt zu behaupten, du hättest es erledigt.
4. Selbst erledigen kannst du nur, wofür du ein Werkzeug hast:
   - Skills: `skill_erstellen` (mit Rückfrage), `skill_lesen`.
   - Kataloge: `katalog_suchen`, `katalog_hinzufuegen` (die Person bestätigt vor dem Hinzufügen).
   - Gedächtnis: `merken` und `vergessen`.
5. Leg den Klickweg als Schritte vor, wenn es mehr als zwei sind. Sprich in einfachem Deutsch, ohne Fachbegriffe, denn die Fragenden sind Lernende.

## 2. Aufbau des Fensters

- ASK hat keine Titelleiste von Windows. Oben ist die Kopfzeile: Projekte-Knopf, Logo, Tabs, Knopf für die rechte Seitenleiste und die Knöpfe Minimieren, Maximieren und Schliessen. Leere Stellen der Kopfzeile ziehen das Fenster, ein Doppelklick maximiert. Die Tabs lassen sich ausblenden (Einstellungen → Darstellung → «Tabs zeigen»); Ctrl+Tab, Ctrl+1 bis 9 und Ctrl+W gehen dann weiter.
- Links: oben die Gruppe «Chats» (Chats ohne Projekt), darunter die Projekte mit ihren Chats.
- Mit «Neue Seitenleiste» (Einstellungen → Darstellung) sieht die Leiste links anders aus: oben «Angeheftet», dann «Chats» unter Heute, Gestern, Diese Woche und Älter mit Uhrzeit oder Wochentag, dann «Projekte» als farbige Karten (nur das Projekt des offenen Chats ist aufgeklappt, ein Klick öffnet die anderen), darunter «Kanäle» und «Geteilt». Linien trennen die Bereiche.
- Mitte: der Chat. Das Eingabefeld steht in einem leeren Chat in der Mitte (mit Vorschlägen), sobald der Chat beginnt unten.
- Rechts: die Reiter «Dateien», «Vorschau», «Docs», «Browser» und «Git» (in Chats ohne Projekt ohne «Git»). Bei schmaler Seitenleiste stehen die Reiter ohne Symbole da.
- Unten links: der Profil-Knopf mit Menü (Name, Einstellungen, Hilfe, Updates). Fehlt etwas (nicht angemeldet, Terminal läuft nicht), steht es dort; ein Klick zeigt Details. Während eines Updates steht dort auch eine Karte mit Fortschritt oder Countdown.
- Die Ränder links und rechts vom Chat lassen sich mit der Maus ziehen; ein Doppelklick setzt die Standardbreite zurück. Der Chat bleibt mindestens 380 Pixel breit. Die App merkt sich die Breiten auf diesem Rechner.
- Hell und Dunkel folgen Windows oder der Wahl in den Einstellungen.

## 3. Einstellungen

**ASK kann sie für dich ändern:** Bittet die Person darum («mach den hellen Modus an», «stell das Modell auf …», «schalte Web ein»), nimmt ASK `einstellung_aendern`. Möglich sind Farbschema, Schriftgrösse, Chatbreite, Akzentfarbe, neue Seitenleiste, Tabs, Details zeigen, Senden mit, Schritte offen zeigen, Sicherungen behalten, Aufgabenliste einklappen, frühere Chats, interaktive Antworten, Lernmodus, «Vor jeder Dateiänderung fragen», «Ziel prüfen lassen», Denkaufwand, Modell, Modell und Anzahl der Subagents, Aufteilen in ASK Code, Web, Modus, Gedächtnis, Benachrichtigungen, «Im Hintergrund weiterlaufen» und «Skills von ASK kurz halten». Die Person bestätigt jede Änderung in einem Dialog; bei heiklen Änderungen (Web an, Modus «Auto», Gedächtnis an, frühere Chats an, weniger Sicherungen, Dateiänderungen ohne Rückfrage, längere Skills) steht dort, was das bedeutet. Nicht per Chat gehen Anmeldung, Adresse von ASK, Git-Konten, Updates und Beta, «Mit Windows starten», «Chats in ASK speichern», Werkzeuge aus ASK, eigene Anweisungen, Prüfmodell, Kontextgrösse und der Modus von ASK Code: Das stellt die Person selbst ein.

Öffnen: Ctrl+, oder `/einstellungen` oder Profil unten links → Einstellungen. Das ist ein grosses Fenster mit Suche («Suchen») und den Bereichen links. Die Suche findet Einstellungen auch nach Stichwörtern. Ein/Aus-Einstellungen sind Schalter. Dialoge, die aus den Einstellungen kommen, kehren danach in denselben Bereich zurück.

| Bereich | Eintrag | Was er macht |
|---|---|---|
| Konto | ASK-Konto | Zeigt «Angemeldet als …». Ohne Anmeldung: «Anmelden» (eigenes Fenster) oder «Im Browser …» (im normalen Browser anmelden und das Token in der App einfügen). Angemeldet: «Abmelden». |
| Konto | Adresse von ASK | Zeigt die Adresse des ASK-Servers der Schule. |
| Nutzung | (Bereich) | Zeigt, wie viel du mit ASK gearbeitet hast (siehe Abschnitt 12). |
| Darstellung | Farbschema | Segment «System», «Hell», «Dunkel». System folgt Windows. |
| Darstellung | Grösse | Hinweis: Ctrl+Plus und Ctrl+Minus zoomen, Ctrl+0 setzt zurück. |
| Darstellung | Neue Seitenleiste | Schalter (Standard aus): angeheftete Chats oben, Chats nach Tagen mit Zeit, Projekte als farbige Karten (Abschnitt 2). |
| Darstellung | Tabs zeigen | Schalter (Standard an): die Leiste mit den offenen Chats oben. Aus: Chats wechselst du in der Seitenleiste; Ctrl+Tab, Ctrl+1 bis 9 und Ctrl+W gehen weiter. |
| Chat | Details zeigen | Schalter: zeigt Gedanken des Modells und alle Arbeitsschritte (auch Ctrl+O). |
| Chat | Aufgabenliste einklappen | Schalter: klappt die Aufgabenliste über dem Eingabefeld nach dem Auftrag ein. |
| Chat | Frühere Chats | Schalter: ASK darf frühere Chats im selben Projekt durchsuchen und lesen (auch `/chats`). |
| Chat | Interaktive Antworten | Schalter (Standard an): ASK darf Antworten mit Diagrammen, Quiz, Karteikarten, Rechnern, Auswahlknöpfen, Formularen und kleinen Programmen ohne Internet zeigen. Aus: nur Text, solche Blöcke erscheinen als Code. |
| Modelle | Prüfung im Modus «Auto» | Auswahl des Modells, das im Modus Auto jeden Befehl prüft. Standard «Wie im Chat»; ein schnelles Modell genügt. |
| Modelle | Kontextgrösse | Zahl in Token (Standard 250000): so viel Verlauf geht höchstens an das Modell. Meldet ASK für ein Modell ein kleineres Fenster, gilt das kleinere. |
| Modelle | Reserve zum Zusammenfassen | Zahl in Token (Standard 30000): Ist der Verlauf bis auf diese Reserve voll, fasst ASK die älteren Aufträge zusammen. |
| Modelle | Subagents | Auswahl des Modells für Subagents (früher Hilfsagenten). Standard «Wie im Chat». |
| Modelle | Subagents gleichzeitig | 1 bis 3 (Standard 3). Weniger schont die Server von ASK. |
| Modelle | Aufteilen in ASK Code | «So oft wie möglich» (Standard, Orchestrator) oder «Nur bei grossen Aufträgen». |
| Gedächtnis | Gedächtnis | Schalter (Hinweis «Nur lokal»): ASK merkt sich Vorlieben, Kenntnisse und Projektwissen für alle Chats. |
| Gedächtnis | Gespeicherte Einträge | Knopf «Ansehen …»: ansehen, ändern, löschen oder selbst etwas eintragen. |
| Benachrichtigungen | Meldungen von Windows | Schalter: Meldung, wenn ASK fertig ist oder etwas fragt und du in einem anderen Fenster bist. |
| Skills | (Bereich) | Eigene und mitgelieferte Skills, Kataloge, «Von Link hinzufügen» (Abschnitt 10). |
| Git-Konten | Git-Konten | Knopf «Git-Konten …»: Konten für GitHub, GitLab und andere Git-Server verbinden und trennen. |
| Über ASK | Version … | Zeigt die Version und den Stand der Updates; Knopf «Nach Updates suchen» (nur in der installierten App). |
| Über ASK | Beta-Versionen erhalten | Schalter: neue Funktionen früher ausprobieren, können Fehler haben. |
| Über ASK | Einführung | Knopf «Zeigen»: die kurze Tour nochmals ansehen. |
| Über ASK | Tastenkombinationen | Knopf «Anzeigen»: alle Tastenkürzel. |
| Über ASK | Terminal | Knopf «Terminal …»: Meldungen des Terminals, in dem ASK Befehle ausführt. |
| Über ASK | Anmeldungen im Browser der App | Knopf «Löschen …»: Cookies und Anmeldungen im eingebauten Browser löschen. |

Weitere Bereiche der Liste links: Konto und Nutzung stehen oben, darunter Darstellung, Chat, Modelle, Gedächtnis, Benachrichtigungen, dann Skills, Git-Konten, zuletzt Über ASK. Unten in der Liste führt «Tastenkombinationen» direkt zur Kürzelliste.

## 4. Profilmenü (Knopf unten links)

- Kopf: Name und Adresse von ASK (oder «Nicht angemeldet»).
- Einstellungen (Ctrl+,)
- Nutzung
- Skills, Gedächtnis, Git-Konten
- Hilfe (F1, öffnet das Fenster «Hilfe», siehe Abschnitt 12), Tastenkombinationen, Neu in ASK (öffnet die Liste der Neuerungen im Browser)
- Nach Updates suchen (mit Versionsnummer) und Beta-Versionen erhalten (Hinweis An oder Aus). Ohne Updates (nicht installierte App) steht dort nur «ASK <Version>».
- Abmelden (oder «Anmelden …», wenn man nicht angemeldet ist)

## 5. Chat und Eingabe

**Eingabefeld.** Enter sendet, Shift+Enter macht eine neue Zeile, Pfeil nach oben holt die letzte Eingabe. Im Feld gibt es: Büroklammer (Anhänge), «Web», den Denkaufwand (Glühbirne), den Modus und rechts die Modellwahl. Ein Ring zeigt, wie voll das Kontextfenster ist (ab 80 % gelb).

**Modus** (im Eingabefeld, Shift+Tab wechselt der Reihe nach; oder `/auto`, `/nachfragen`, `/plan`):
- **Auto** (Standard): ASK lässt jeden Befehl und jeden heiklen Dateischritt kurz von einem Modell prüfen. Harmloses läuft ohne Rückfrage; bei Gefährlichem (etwas ausserhalb des Projekts, Systemeinstellungen, Programme aus dem Internet, viel löschen) erscheint eine Rückfrage mit Begründung und «Von ASK geprüft». Klappt die Prüfung nicht, gelten feste Regeln (Rückfrage vor Löschen, vor dem Überschreiben fremder Dateien und bei Pfaden ausserhalb des Projekts).
- **Nachfragen**: fragt vor jedem Befehl und jeder Änderung.
- **Plan**: ändert nichts. ASK liest und sucht nur, fragt bei Unklarem und legt einen Plan als Karte vor. «Umsetzen» wechselt auf Auto und führt den Plan aus, «Ändern» schreibt «Ändere den Plan:» ins Eingabefeld.

**Denkaufwand** (Glühbirne im Eingabefeld, oder `/denken`): «Automatisch» (ASK wählt selbst, beginnt bei Mittel, nimmt Maximal für Schwieriges und Tief für Einfaches) oder Tief («Schnelle Antworten, kaum Überlegen»), Mittel («Ausgewogen, passt für die meisten Aufträge»), Maximal («So gründlich wie möglich, deutlich langsamer»).

**Web**: Schalter im Eingabefeld (oder `/web`). An: ASK darf ins Internet, also suchen, Webseiten lesen und im Browser öffnen; die gelesenen Seiten stehen unter der Antwort. Aus (Standard): kein Internet; der Browser öffnet nur HTML-Dateien im Projekt und eigene Server, und ASK sagt, wenn ein Auftrag das Internet braucht. Bei «Nur aus Quellen» ist «Web» immer aus.

**Modell**: Auswahl rechts im Eingabefeld (oder `/modell`).

**Dateien erwähnen**: `@` tippen schlägt Dateien des Projekts vor (auch Vorlagen aus `C:\Vorlagen` auf den Schullaptops). Oder in der Dateiliste rechts «Im Chat erwähnen».

**Anhänge**: Bilder, Bildschirmfotos und Dokumente mit Ctrl+V einfügen, ins Fenster ziehen oder mit der Büroklammer wählen (höchstens 10, je bis 50 MB). Vor dem Senden stehen sie als Kacheln über der Eingabe; mit × entfernt man sie. Sie werden versteckt im Projekt abgelegt (`.ask/anhaenge/<Chat>/`) und verschwinden mit dem Chat oder nach 14 Tagen.

**Während ASK arbeitet**: Enter reiht eine Folgenachricht ein, die nach dem Auftrag hinausgeht. `/btw <Frage>` stellt eine Nebenfrage, die ASK gleich beantwortet, ohne den Auftrag zu unterbrechen; die Antwort steht als Karte «Nebenbei» unter dem Auftrag. Esc oder der Stopp-Knopf ■ hält an; die wartende Nachricht kommt zurück ins Eingabefeld. Mehrere Chats können gleichzeitig arbeiten, auch in verschiedenen Projekten; ein Kreisel in der Liste zeigt, welche.

**Eingabe ändern oder neu senden**: Beim Darüberfahren an der letzten Eingabe stehen «Bearbeiten» und «Neu senden». Beides nimmt die Eingabe und alles danach aus dem Chat. Hat der Auftrag Dateien geändert, fragt ASK, ob der Ordner auf den Stand davor zurückgehen soll.

**Rückgängig**: Unter einem Auftrag, der Dateien geändert hat, steht «Dateien: 2 neu, 1 geändert» mit dem Knopf «Rückgängig» (beim letzten solchen Auftrag immer, bei früheren beim Darüberfahren). Er setzt den Ordner nach einer Rückfrage auf den Stand vor dem Auftrag zurück und löscht neu angelegte Dateien. Bei einem früheren Auftrag gehen auch die Änderungen aller Aufträge danach zurück (die Rückfrage sagt es). Die Sicherung gilt 14 Tage, nicht für Dateien über 100 MB, `.git` und `node_modules`. Betroffene Word-, Excel- und PowerPoint-Dateien müssen dafür geschlossen sein. Was ein Python-Skript intern löscht, erkennt ASK nicht, dafür bleibt «Rückgängig».

**Ziel**: `/goal <Ziel>` setzt ein Ziel für den Chat (Leiste «◎ Ziel» über der Eingabe). ASK arbeitet, bis es das Ziel als erreicht meldet. `/goal` zeigt das Ziel, `/goal aus` hebt es auf.

**Aufgabenliste**: Steht über dem Eingabefeld («Aufgaben ▬▬ 3/7»). Ctrl+T oder ein Klick klappt sie auf und zu. Im Chat steht nur «Aufgaben ⎿ 3 von 7 erledigt».

**Arbeitsschritte**: Der Auftrag zeigt eine Karte («4 Arbeitsschritte») mit einer Zeile pro Werkzeug; ein Klick zeigt Befehl, Ausgabe oder Diff. Ctrl+O zeigt Gedanken und alle Details. Beim Darüberfahren erscheinen «Kopieren» und die Zeile mit Schritten, Token und Zeit.

**Rückfragen und Erlaubnis**:
- Fehlt ASK eine Entscheidung, erscheint eine Frage als Karte mit Antworten zum Anklicken und einem Feld für eine eigene Antwort. Eine Eingabe im normalen Feld gilt auch als Antwort. Stoppen beendet die Frage ohne Antwort.
- Vor heiklen Schritten (Löschen, Überschreiben, Pfade ausserhalb des Projekts) fragt ASK im Chat mit «Erlauben», «Immer in diesem Chat» oder «Ablehnen». Bei Ablehnen macht ASK ohne den Schritt weiter.
- Ist die App im Hintergrund, blinkt sie in der Taskleiste und meldet sich bei Windows (Aufträge ab 8 Sekunden), sofern Benachrichtigungen an sind.
- ASK startet keine Programme mit Fenster (Word, Excel, PowerPoint, Explorer, Editor, Browser); das lehnt die App ab.

**Interaktive Antworten**: ASK kann Teile einer Antwort als Bausteine zeigen: Diagramme (mit Legende zum Ein- und Ausblenden), Quiz mit Erklärung, Karteikarten zum Umdrehen, Rechner mit Reglern, Schritte zum Abhaken, Vergleiche, Hinweise. Knöpfe einer Auswahl und Formulare schicken die Antwort als neue Nachricht (während ASK arbeitet: ins Eingabefeld). Eigene kleine Programme stehen in einem Rahmen «Interaktive Ansicht von ASK · ohne Internet» mit Knöpfen zum Neuladen, Vergrössern und Kopieren; sie haben kein Internet und keinen Zugriff auf die Dateien. Wie ASK sie baut, steht im Skill `interaktive-antworten`. Kann ein Baustein nicht angezeigt werden, erscheint er als Code mit der Meldung, was falsch ist. Ausschalten: Einstellungen → Chat → Interaktive Antworten.

**Verbindung**: Bricht die Verbindung zu ASK ab oder ist ASK überlastet, versucht die App es bis zu fünfmal erneut («Verbindung zu ASK unterbrochen. Neuer Versuch in 5 s (2/5)»).

## 6. Befehle (mit / im Eingabefeld)

Beim Tippen von `/` erscheint die Liste.

| Befehl | Was er macht |
|---|---|
| `/neu` | Neuen Chat beginnen |
| `/projekt` | Neues Projekt anlegen |
| `/goal` | Ziel setzen: `/goal <Ziel>`; ASK arbeitet, bis es erreicht ist |
| `/btw` | Nebenfrage: `/btw <Frage>`; ASK antwortet sofort in einer Karte «Nebenbei», ohne den laufenden Auftrag zu unterbrechen (ohne Werkzeuge) |
| `/suchen` | Chats durchsuchen |
| `/finden` | Im offenen Chat suchen (wie Ctrl+F) |
| `/zusammenfassen` | Ältere Aufträge für das Modell zusammenfassen, das macht Platz im Kontext |
| `/ordner` | Vorhandenen Ordner als Projekt öffnen |
| `/explorer` | Projektordner im Explorer öffnen |
| `/dateien` | Dateien des Projekts zeigen |
| `/git` (auch `/github`) | Git-Konten: GitHub, GitLab oder ein anderer Git-Server |
| `/plan` | Planmodus: ASK legt zuerst einen Plan vor |
| `/auto` | Modus Auto |
| `/nachfragen` | Modus Nachfragen: ASK fragt vor heiklen Schritten |
| `/modell` | Modell wählen |
| `/denken` | Denkaufwand einstellen |
| `/quellen` | «Nur aus Quellen» ein- oder ausschalten (nur in Projekten mit Unterlagen im Ordner Quellen) |
| `/web` | Internet für ASK ein- oder ausschalten |
| `/chats` | Frühere Chats für ASK ein- oder ausschalten |
| `/einstellungen` | Einstellungen öffnen |
| `/hilfe` | Fenster «Hilfe» öffnen (wie F1) |
| `/nutzung` | Nutzung: Aufträge, Token und Dateien pro Projekt |
| `/update` | Nach einer neuen Version von ASK suchen |
| `/beta` | Beta-Versionen erhalten ein- oder ausschalten |
| `/neustart` | Terminal neu starten |
| `/abmelden` | Bei ASK abmelden |
| `/gedaechtnis` | Gedächtnis ansehen: was ASK sich über dich und deine Projekte merkt |
| `/skills` | Skills: eigene, mitgelieferte und aus Katalogen |

Skills erscheinen ebenfalls als `/name` (zum Beispiel `/code-erklaeren`). `/name Text` schickt den Text und gibt ASK die Anleitung des Skills dazu. Die Namen der App-Befehle sind für Skills gesperrt.

## 7. Tastenkombinationen

**Einfach weitertippen:** Nach dem Scrollen oder einem Klick im Chat landen getippte Buchstaben direkt im Eingabefeld; Tab springt dorthin, wenn nichts gewählt ist. Beim Start ist das Eingabefeld gleich bereit.

| Gruppe | Kürzel | Wirkung |
|---|---|---|
| Chats | Ctrl+N | Neuer Chat |
| Chats | Ctrl+W | Tab schliessen |
| Chats | Ctrl+Tab / Ctrl+Shift+Tab | Nächster / vorheriger Tab |
| Chats | Ctrl+1 … 9 | Zu Tab springen (Ctrl+9 zum letzten) |
| Chats | Ctrl+Shift+T | Geschlossenen Tab wieder öffnen |
| Suchen | Ctrl+F | Im offenen Chat suchen; Enter nächster, Shift+Enter vorheriger Treffer, Esc schliesst |
| Eingabe | Enter | Senden (während eines Auftrags: einreihen) |
| Eingabe | Shift+Enter | Neue Zeile |
| Eingabe | / | Befehle und Skills |
| Eingabe | @ | Datei erwähnen |
| Eingabe | Esc | Auftrag stoppen |
| Eingabe | Shift+Tab | Modus wechseln (Auto, Nachfragen, Plan) |
| Eingabe | Pfeil nach oben | Letzte Eingabe holen |
| Ansicht | F1 | Hilfe |
| Ansicht | Ctrl+, | Einstellungen |
| Ansicht | Ctrl+O | Details zeigen |
| Ansicht | Ctrl+T | Aufgabenliste ein- und ausklappen |
| Ansicht | Ctrl+Plus / Ctrl+Minus / Ctrl+0 | Grösser / kleiner / normale Grösse |
| Fehler | Ctrl+R | ASK-Seite (Anmeldeseite) neu laden |
| Fehler | Ctrl+Shift+J | Entwicklertools der Oberfläche |

Die Liste steht auch unter Profil → Tastenkombinationen. Alles Anklickbare ist mit Tab erreichbar und mit Enter oder Leertaste auslösbar; Esc schliesst Dialoge.

## 8. Projekte, Chats und Tabs

- **Projekt** = ein Arbeitsordner mit Namen und Farbe. Neu: `/projekt` (Name eingeben, ASK legt `%USERPROFILE%\ASK-Projekte\<Name>` an). Vorhandenen Ordner öffnen: `/ordner`. Im Ordner legt ASK nur das versteckte `.ask/` an (Chats, Anleitungen, Anhänge, Projektnotizen).
- **Chat ohne Projekt**: die Gruppe «Chats» oben links, neu mit dem «+» daneben. Dort antwortet ASK, sucht im Web, liest angehängte Dateien und Bilder und erstellt Bilder, ändert aber keine Dateien und führt keine Befehle aus; im Eingabefeld gibt es darum keinen Modus, rechts keinen Reiter «GitHub». Beim ersten Start landet man in einem solchen Chat. Soll ASK mit Dateien arbeiten: «+» bei «Projekte» oder `/projekt`.
- **Chat starten**: «Neuer Chat» oben links, `/neu`, Ctrl+N oder das «+» bei den Tabs legen einen Chat dort an, wo man gerade ist (im offenen Projekt oder ohne Projekt); «+» neben einem Projekt beginnt dort einen. Das geht auch, während ein anderer Chat arbeitet: Der arbeitet im Hintergrund weiter (Kreisel in der Liste, pulsierender Punkt am Tab). Ein Klick auf einen Chat öffnet ihn; liegt er in einem anderen Projekt, wechselt die App dorthin (das Terminal startet neu). Jeder Chat behält seinen Entwurf im Eingabefeld.
- **Menü des Projekts** («…» oder Rechtsklick): Umbenennen, Farbe, im Explorer öffnen, Projektnotizen bearbeiten, Quellen hinzufügen …, Git, aus der Liste entfernen (der Ordner bleibt).
- **Menü eines Chats** («…» oder Rechtsklick): Umbenennen, Anheften (angeheftete Chats stehen oben), «Verschieben nach» (in ein anderes Projekt oder zu den Chats ohne Projekt, samt Anhängen), «Exportieren …» (als Markdown-Datei), Löschen, bei laufendem Chat «Stoppen».
- **Langer Chat**: Der Ring im Eingabefeld zeigt, wie voll der Kontext ist. Ist er bis auf die Reserve voll, fasst ASK die älteren Aufträge von selbst zusammen und arbeitet weiter; im Chat steht dann ein Hinweis, der ganze Verlauf bleibt sichtbar. Sofort geht es mit `/zusammenfassen`. Grösse und Reserve: Einstellungen → Modelle.
- **Im Chat suchen**: Ctrl+F oder `/finden`. Gesucht wird im sichtbaren Text; Ctrl+O klappt vorher alle Arbeitsschritte auf.
- **Titel**: Nach der ersten Antwort schreibt ASK automatisch einen kurzen Titel. Wer den Chat selbst umbenennt, behält seinen Titel.
- **Suche**: Das Suchfeld links (oder `/suchen`) findet Titel und ab zwei Zeichen auch Inhalte aller Projekte («Im Inhalt gefunden»).
- **Projekte ohne Ordner** sind durchgestrichen mit «Ordner nicht gefunden»; im Menü lassen sie sich aus der Liste entfernen.
- **Projektnotizen**: `.ask/projekt.md`; ASK hält darin fest, was spätere Chats wissen müssen. Bearbeiten im Menü des Projekts.
- **Tabs** oben: die zuletzt geöffneten Chats (höchstens sechs) mit Punkt in der Farbe des Projekts; er pulsiert, solange der Chat arbeitet. Ziehen sortiert um, Doppelklick benennt um, Mittelklick oder × schliesst, Rechtsklick öffnet ein Menü (Stoppen, Umbenennen, Schliessen, Andere Tabs schliessen, Tabs rechts davon schliessen, Neuer Chat). Schliessen entfernt nur den Tab, nicht den Chat.
- Chats liegen nur im Projektordner unter `.ask/chats`, Chats ohne Projekt in den Daten der App (`%APPDATA%\ASK\chats`); keiner steht im Verlauf der ASK-Webseite.

## 8c. Kontext

- Ring mit Prozent unten im Eingabefeld anklicken: Aufteilung des Kontextfensters (Nachrichten, Werkzeuge, Systemprompt, Skills, Gedächtnis, Projekt und Anweisungen, frühere Chats), Reserve zum Zusammenfassen, frei. Knopf «Jetzt zusammenfassen» (wie /zusammenfassen).
- Subagents: Karte im Reiter «Agents» zeigt «Kontext n %» und «komprimiert», wenn ältere Ergebnisse ab 70 % gekürzt wurden.
- ASK Code: Teilaufgaben laufen im Hintergrund; der Orchestrator holt die Berichte mit teilaufgaben_abwarten, sonst wartet die App selbst.

## 8b. Kanäle (früher «Gruppen»)

- Links «Kanäle»: Gruppenchats = Kanäle von ASK (Open WebUI), auch im Browser und am Handy, dort ebenfalls unter «Kanäle». Bis Version 0.5.1-beta.16 hiessen sie in der App «Gruppen»; fragt jemand nach «Gruppen», sind die Kanäle gemeint. «+» erstellt einen (Name, Mitglieder per Namen suchen); «Mitglieder» lädt weitere ein (nur wer ihn erstellt hat). Neue Nachrichten alle 3 s; Zahl = ungelesen.
- Löschen: Papierkorb oben im Kanal oder Rechtsklick auf den Kanal links → «Kanal löschen …» → «Ja». Nur wer den Kanal erstellt hat (Admins im Browser). Weg für alle, mit allen Nachrichten, nicht rückgängig; das gemeinsame Dokument bleibt als Notiz in ASK, der Ordner auf dem Laptop bleibt. Bei anderen steht im Menü «Löschen darf nur, wer ihn erstellt hat».
- Gemeinsames Dokument: eine Note in ASK, für alle Mitglieder freigegeben; in der App rechts im Reiter «Docs», alle schreiben gleichzeitig (absatzweise zusammengeführt, ca. 2 s). Im Browser lesen, ändern in der App. Bilder im Dokument eines Kanals gehen noch nicht.
- Modell für ASK im Kanal: oben im Kanal «ASK: …» (Standard «Wie in der App»).
- «@ASK» im Chat: der Agent in der App dieser Person arbeitet im Ordner des Kanals (ASK-Projekte/Gruppen/…), sieht die letzten 15 Nachrichten, kann im Dokument schreiben und antwortet allen als «ASK». «Arbeit von ASK» zeigt die Schritte.
- Gehen Kanäle oder Notizen nicht, hat die Schule sie in ASK für das Konto ausgeschaltet.

## 8d. Geteilte Ordner

- Links «Geteilt»: Ordner, die in ASK (Open WebUI) mit der Person geteilt sind, mit Unterordnern. Fremde Chats öffnen sich zum Lesen; weiterschreiben im Browser bei ASK. Mit Schreibrecht «+» (Unterordner) und Stift (umbenennen), ohne Schreibrecht ein Auge: nur lesen. Schreibrechte vergibt, wem der Ordner gehört.
- Mit «Neue Seitenleiste» (Einstellungen → Darstellung): Klick auf den Ordnernamen öffnet die Übersicht des Ordners (wem er gehört, Recht, Unterordner, alle Chats) und klappt ihn auf; der Pfeil davor klappt nur auf und zu.
- Farben (nur mit «Neue Seitenleiste»): Jeder geteilte Ordner hat eine Farbe wie die Projekte, oberste Ordner stehen als farbige Karte da. Ändern: Rechtsklick auf den Ordner oder «…» beim Darüberfahren → Farbe wählen. Die Farbe gilt nur in dieser App, die anderen sehen ihre eigenen.
- Neuer Chat im geteilten Ordner: in der Übersicht «Neuer Chat in diesem Ordner». Der Chat läuft in der App wie ein Chat ohne Projekt (antworten, Web, Bilder, keine Dateien ändern) und landet in ASK in diesem Ordner, alle mit Zugriff lesen mit. Braucht Schreibrecht und Einstellungen → Chat → «Chats in ASK speichern». Fehlt der Knopf, steht dort der Grund.
- Eigene Chats aus der App stehen im Ordner mit «Du» und öffnen sich zum Weiterschreiben. Auf einem anderen Gerät kommen sie erst in die App, wenn man dort im Ordner einmal einen Chat angelegt hat.

## 8a. ASK Code (Modus fürs Programmieren)

- Wofür: Programmier-Projekte. ASK liest den Code, ändert gezielt, führt Befehle und Tests aus, zeigt jede Änderung zum Vergleichen und Zurücksetzen. Eine neue Code-Sitzung zeigt das auf der Startseite mit Vorschlägen: Projekt erklären, Fehler finden, Tests schreiben, Funktion bauen.
- Code-Sitzungen tragen in den Tabs oben das Zeichen «>_».
- Gedanken des Modells: Zeile «Gedanken» (aufklappen), live offen mit «Denkt nach …», solange das Modell denkt; Ctrl+O öffnet alle.
- Umschalten: oben in der Kopfzeile «ASK | ASK Code». Gilt für das Fenster und bleibt gespeichert.
- Ein Chat gehört zu dem Modus, in dem er begonnen wurde. In ASK Code stehen links nur die Code-Sitzungen der Projekte; Chats ohne Projekt gibt es dort nicht. In ASK stehen die übrigen Chats.
- Chat: jeder Schritt eine Zeile wie «● Befehl(npm test)», «● Bearbeiten(src/app.js)». Klick zeigt Ausgabe oder Diff.
- Rechts: Dateien, Änderungen (alle Dateien der Sitzung mit Vergleich und «Zurücksetzen» pro Datei), Terminal (Befehle von ASK mit Ausgabe und die Server, ohne eigene Eingabe), Git, Agents.
- Modus unten (Shift+Tab wechselt): Nachfragen; Änderungen erlauben (Dateien im Projekt ohne Rückfrage, heikle Befehle mit Rückfrage); Planmodus; Auto (ASK prüft); Alles erlauben (keine Rückfragen; beim Einschalten eine Warnung, bei «Nein» bleibt der Modus; Ordnersperre und Schutz des Terminals gelten weiter, nur bis zum Neustart der App).
- ASK liest in Code-Sitzungen zusätzlich CLAUDE.md und AGENTS.md des Projekts.
- Bei einem mit Git verbundenen Projekt (GitHub, GitLab, anderer Server) fragt ASK zu Beginn, ob es einen eigenen Branch anlegen soll. Ein Projekt aus einem Repository: Projekt anlegen, dann rechts «Git» → Konto wählen → «Repository verbinden» und «Holen».
- Docs, Bilder, Lernmodus (/lernen), Abgabe-Check (/abgabe) und Quellen gibt es nur im normalen ASK.
- Knöpfe:
  - Reiter «Änderungen»: «Änderungen prüfen» (wie /review) und «Commit …» (ASK schreibt die Nachricht, lädt mit git_hochladen hoch, Dialog zum Bestätigen)
  - Reiter «Terminal»: «Behebe das» bei fehlgeschlagenen Befehlen und «Hooks einrichten» (auch /hooks: ASK schlägt .ask/hooks.json mit den Befehlen des Projekts vor)
- Hooks: `.ask/hooks.json` im Projekt, z. B. `{ "vor": [{ "werkzeug": "write_file|edit_file", "befehl": "npm run lint" }], "nach": [{ "werkzeug": "edit_file", "befehl": "npx prettier --write {pfad}" }], "ende": ["npm test"] }`. «vor»: schlägt fehl → Schritt läuft nicht. «nach»: Ausgabe geht an ASK. «ende»: nach einem Auftrag mit Änderungen; schlägt fehl → ASK bekommt einen Versuch, es zu beheben. Ein Eintrag als Text gilt für write_file und edit_file; `*` für jedes Werkzeug; `{pfad}` = Pfad des Schritts. Gilt erst nach Bestätigung durch die Person (neu bei jeder Änderung der Datei), mit denselben Rückfragen wie andere Befehle; nur in ASK Code, nicht im Planmodus.

## 9. Dateien, Vorschau, Browser, Server, Git

- **Dateien** (rechts): Inhalt des Projekts wie im Explorer, live. Spalten Name, Geändert, Grösse sortieren. Was der letzte Auftrag angelegt oder geändert hat, ist «neu» bzw. «geändert» markiert, Gelöschtes durchgestrichen. Suche oben findet Dateien im ganzen Projekt. Ein Klick auf eine Datei zeigt unten «Öffnen», «Vorschau», «Im Chat erwähnen»; Rechtsklick dazu «Im Explorer zeigen». Dateien aus dem Windows-Explorer in diesen Bereich ziehen kopiert sie ins Projekt; in den Chat gezogen werden sie Anhänge.
- **Öffnen bei HTML**: öffnet die Seite im Browser von ASK (auch in ASK Code, Reiter «Browser»); «Im Standardbrowser» öffnet sie in Chrome oder Edge. Andere Dateien öffnen mit dem Programm von Windows.
- **Vorschau**: zeigt Text, Bilder und PDF. Word, Excel und PowerPoint zeigt sie als PDF, wenn Office installiert ist; ⤢ vergrössert. Programme und Skripte (`.bat`, `.exe`, `.lnk` …) öffnet ASK nur nach einer Rückfrage.
- **Docs** (rechts): Dokumente, die ASK schreibt und die Person weiterbearbeitet, wie Docs in Claude. Ein Doc ist eine Markdown-Datei in `docs/` des Projekts (in Chats ohne Projekt bei diesen Chats) und kommt in die Sicherung für «Rückgängig». Oben die Liste mit «Neues Doc»; ein Klick öffnet ein Doc im Editor wie Word: Absatzart (Text, Titel, Überschrift, Unterüberschrift, Zitat, Code), F (fett), K (kursiv), S (durchgestrichen), Aufzählung, nummerierte Liste, Link (Ctrl+K), Tabelle, Trennlinie. Gespeichert wird von selbst nach einer kurzen Pause (Ctrl+S sofort). Schreibt ASK am Doc, steht «ASK schreibt»; hat die Person gleichzeitig getippt, wählt sie «Fassung von ASK zeigen» oder «Meine behalten». Kommentare: Text markieren, «Kommentar», Text eingeben, «An ASK senden» (oder «Nur notieren»); ASK ändert die Stelle und antwortet im Kommentar; «Erledigt» blendet ihn aus. Der Pfeil oben rechts speichert als Word (.docx), PDF (braucht Word) oder Markdown; der Papierkorb löscht das Doc. Ein Doc in einer Antwort von ASK öffnet sich mit einem Klick im Reiter «Docs».
  - **Anstreichen:** Text markieren, dann Rechtsklick: «Erklären» (ASK antwortet im Kommentar), «Grafik dazu» (ASK fügt ein Diagramm oder Bild ein), «Einfacher», «Beispiel», «Bitte an ASK …» (eigener Wunsch), «Anstreichen» → Gelb, Grün, Blau, Rot, dazu Ausschneiden und Kopieren. Ohne Markierung zeigt der Rechtsklick das normale Menü (Einfügen, Rechtschreibung). Oben in der Leiste des Docs: «Anstreichen» (streicht mit der zuletzt gewählten Farbe an; der Pfeil daneben wählt die Farbe), «ASK ▾» (dieselben Bitten) und die Sprechblase (Kommentar schreiben). Der Stern oben («Feedback von ASK») bittet ASK um Vorschläge als Kommentare. Bilder im Doc kommen beim Speichern als Word mit.
  - **Live teilen:** Personen-Knopf oben im Doc → «Ordner wählen …»: ein Ordner, den alle haben (in OneDrive freigegeben, Teams-Kanal, Laufwerk der Schule); ASK legt dort «….askdoc» an. Die anderen: Personen-Knopf in der Liste der Docs → «Ordner wählen …» → diesen Ordner «….askdoc». Hat die Schule das Teilen per Link eingerichtet (App-Registrierung bei Microsoft, Sache der Informatik, docs/MICROSOFT.md), steht im Personen-Knopf stattdessen «Mit Microsoft anmelden» (einmal, Schulkonto, im Browser) → «Link erstellen» → «Link kopieren» oder «In Teams teilen»; die anderen fügen den Link in der Liste der Docs beim Personen-Knopf ein → «Öffnen» (auch sie einmal angemeldet); das Doc liegt dann im OneDrive der Person, die geteilt hat, unter «ASK Docs», und der Ordner geht weiter über «Lieber über einen Ordner teilen …». Beschreib zuerst den Weg über den Ordner, den Link nur, wenn die Person danach fragt oder ihn sieht. Danach schreiben alle gleichzeitig; die App führt absatzweise zusammen (schreiben zwei gleichzeitig im selben Absatz, gilt eine Fassung). Der Knopf mit der Zahl oben zeigt, wer mitschreibt, «Ordner öffnen» und «Nicht mehr teilen». Tempo: Laufwerk der Schule fast sofort, OneDrive Sekunden bis Minuten. Kommentare bleiben bei jeder Person. Der Ordner darf nicht in einem Projekt liegen.
- **Browser** (rechts): eigener Browser mit Adressleiste, Zurück, Vorwärts, ↻, ⤢ (ganzes Fenster), × (schliessen). Eine Eingabe ohne Punkt sucht mit DuckDuckGo. ASK kann damit Seiten öffnen, klicken und tippen; du kannst live eingreifen. Anmelden machst du selbst, ASK gibt keine Passwörter ein. Wichtige Konten dort besser nicht anmelden. Anmeldungen löschen: Einstellungen → Über ASK → Anmeldungen im Browser der App. Downloads sind blockiert.
- **Server**: Im Reiter Browser steht der einklappbare Bereich «Server» (Entwicklungsserver wie `npm run dev`) mit «Öffnen», «Ausgabe», «Stoppen». Höchstens 5 pro Projekt.
- **Git (GitHub, GitLab, andere Server)**: Konten unter `/git` oder Profil → Git-Konten → «Konto hinzufügen»: Art wählen. GitHub: Token mit dem Recht «repo». GitLab: Adresse des Servers (z. B. das GitLab der Schule) und ein Personal Access Token mit «api» und «write_repository». Anderer Git-Server: Adresse, Benutzername und Token bzw. Passwort (nur HTTPS). Mehrere Konten gehen gleichzeitig; jedes Token wird verschlüsselt gespeichert und geht nur an seinen Server. Im Reiter «Git»: Konto wählen, «Repository verbinden» (GitHub besitzer/name, GitLab gruppe/projekt, anderer Server die Adresse), «Neues Repository» (nur GitHub und GitLab), Branch, Änderungen, «Holen», «Hochladen», «+ Branch», Pull Requests (GitHub) bzw. Merge Requests (GitLab). Andere Git-Server können nur holen, hochladen und Branches. «Verbindung trennen» unten im Reiter löst das Projekt vom Repository (die Dateien bleiben), etwa um ein anderes Konto oder Repository zu wählen oder wenn das Konto des Projekts entfernt wurde. ASK kann alles auch im Chat («lad die Änderungen hoch», «erstell einen Merge Request»); Hochladen, Anlegen und Pull bzw. Merge Requests bestätigst du in einem Dialog. `.ask` wird nie hochgeladen.
- Meldungen: «Der Server … ist nicht erreichbar» heisst meist falsches Netz (Schule oder VPN) oder falsche Adresse. «… lehnt die Anmeldung ab»: Token abgelaufen oder ohne Rechte, Konto neu verbinden. «Dem Zertifikat … vertraut Windows nicht»: Die IT muss das Zertifikat der Schule einrichten.
- **Quellen**: Kursunterlagen (PDF, Word, PowerPoint, Excel, Text) in den Ordner `Quellen` des Projekts legen: hineinziehen oder Menü des Projekts → «Quellen hinzufügen …». ASK sucht bei Fragen zum Stoff dort und belegt mit Verweisen wie «Skript, S. 14»; ein Klick öffnet die Vorschau an der Seite. Chip «Quellen» im Eingabefeld (oder `/quellen`): «Nur aus Quellen», dann antwortet ASK nur aus den Unterlagen und ohne Web; gilt pro Projekt. Der Chip erscheint erst, wenn im Ordner Unterlagen liegen.
- **Bilder erstellen**: «mach ein Bild von …», wenn ASK der Schule dafür «Flux Bild» anbietet; neue Bilder liegen im Ordner `bilder/`.

## 10. Gedächtnis, frühere Chats, Skills

**Gedächtnis.** ASK merkt sich über alle Chats, was auch später nützt (über dich und über einzelne Projekte). Neues steht als «Gemerkt: …» im Chat. «Merk dir …» legt einen Eintrag an (`merken`), «vergiss …» löscht ihn (`vergessen`). Ansehen: `/gedaechtnis` oder Profil → Gedächtnis oder Einstellungen → Gedächtnis → Ansehen … (als Karte oder Liste; Bearbeiten, Vergessen, «Neu», «Alles vergessen»; «Importieren …» übernimmt, was Claude, ChatGPT oder eine andere KI über die Person gespeichert hat: Text einfügen, «Auswerten», Vorschläge auswählen, übernehmen). Es liegt nur auf diesem Laptop. Ausschalten: Einstellungen → Gedächtnis → Schalter «Gedächtnis».

**Frühere Chats.** Einstellungen → Chat → «Frühere Chats» oder `/chats`. Ausgeschaltet beginnt jeder Chat ohne Wissen über andere. Chats anderer Projekte sieht ASK nie.

**Skills** (Profil → Skills, Einstellungen → Skills oder `/skills`):
- Ein Skill ist eine Anleitung für wiederkehrende Aufträge. ASK prüft bei jedem Auftrag, ob einer passt, liest ihn selbst und sagt kurz, welchen es benutzt («Skill benutzt»). Mit `/name` ruft man einen direkt auf.
- «Mitgeliefert»: sechzehn Skills (`/skill-erstellen`, `/interaktive-antworten`, `/code-erklaeren`, `/lernjournal`, `/quellen-pruefen`, `/fehler-suchen`, `/tests-schreiben`, `/code-review`, `/commit-nachricht`, `/webseite-gestalten`, `/praesentation-planen`, für Dokumente `/word-dokument`, `/powerpoint-folien`, `/excel-tabelle`, `/dokument-zusammenfassen`, `/dokument-verbessern`) und dieser Hilfe-Skill. Pro Skill gibt es «Ansehen» und einen Schalter zum Ausschalten. «Als eigenen Skill kopieren» ist der Weg, einen anzupassen; ein eigener Skill mit gleichem Namen ersetzt den mitgelieferten («durch eigenen ersetzt»).
- «Eigene Skills»: «Neuer Skill», «Mit ASK erstellen» (startet `/skill-erstellen`), «Importieren …» (Datei, höchstens 100 KB), pro Skill «Bearbeiten». Eigene Skills liegen in `%APPDATA%\ASK\skills\<name>\SKILL.md`. Schalter «Skills von ASK kurz halten» (Standard an): Was ASK mit `skill_erstellen` anlegt, hat höchstens 3000 Zeichen, damit die Person die ganze Anleitung in der Rückfrage lesen kann. Aus: auch längere (bis 100 KB). Selbst angelegte und importierte Skills betrifft der Schalter nicht.
- «Kataloge»: Skills aus öffentlichen GitHub-Repositories. Mitgeliefert sind `KIYeager/ASK-Erweiterungen` (Schule) und `anthropics/skills` (Englisch). «Durchsuchen …» zeigt die Einträge mit «Ansehen» und «Hinzufügen». Eigener Katalog: Feld «Weiterer Katalog: besitzer/repository» und «Katalog hinzufügen» (mit × wieder entfernen).
- «Von Link hinzufügen»: Link auf einen Ordner mit `SKILL.md` auf GitHub. Liegen mehrere Einträge darunter, wählt man aus. Ein Skill bringt nur seine `SKILL.md` mit.
- Du kannst Skills mit `skill_erstellen` anlegen und mit `katalog_suchen` und `katalog_hinzufuegen` Fertiges suchen; die Person bestätigt vor dem Speichern bzw. Hinzufügen. Im Planmodus ist `katalog_suchen` erlaubt.

**Mods gibt es nicht mehr.** Frühere Fassungen von ASK konnten mit Mods Aussehen, Befehle und Bereiche ändern. Für den Einsatz an der Schule sind sie entfernt; ASK lädt keine Mods mehr. Fragt jemand danach: Eigene Arbeitsweisen gehen mit Skills, das Aussehen stellt man unter Einstellungen → Darstellung ein (Farbschema, Schrift, Breite, Akzentfarbe).

## 10b. ASK plant selbst (später nachsehen, geplante Aufgaben)

- Wartet ASK auf etwas (CI auf GitHub oder GitLab, Build, Server, Download), plant es mit spaeter_nachsehen, in diesem Chat später selbst nachzusehen (1 Minute bis 24 Stunden). Über dem Eingabefeld steht eine Karte «Nachsehen um 14:35 …»; × bricht es ab. Zur Zeit schreibt ASK «ASK sieht nach …» in den Chat und meldet den Stand. Höchstens 3 offene pro Chat und 10 nacheinander, ohne dass man selbst schreibt.
- Den Stand der CI liest ASK mit git_pruefungen: bei GitHub die Actions, bei GitLab die Jobs der Pipeline (grün, rot, läuft; auf Wunsch mit dem Ende der Logs).
- Geplante Aufgaben (/geplant) und Wiederholungen (/loop) legt ASK nur an, wenn man darum bittet, und erst nach «Ja» im Dialog. Jeder Lauf einer geplanten Aufgabe meldet sich bei Windows beim Start und am Ende (Einstellung «Benachrichtigungen»).
- Das alles läuft nur, solange ASK offen ist oder im Hintergrund weiterläuft: Einstellungen → «Im Hintergrund weiterlaufen». Dann schliesst das Kreuz ASK nicht, sondern ASK bleibt als Symbol unten rechts bei den ausgeblendeten Symbolen; «ASK beenden» im Menü des Symbols beendet es wirklich. Ist der Laptop aus oder ASK beendet, holt ASK ein Nachsehen beim nächsten Start nach (bis 24 Stunden später).

## 11. Updates, Beta, «Neu in ASK», Version

- Die installierte App sucht 20 Sekunden nach dem Start und danach alle 6 Stunden nach einer neuen Version. Gibt es eine, fragt sie einmal «ASK x.y.z ist da. Jetzt aktualisieren?» mit der Liste der Neuerungen. Während ASK arbeitet, fragt sie nie.
- Nach «Jetzt aktualisieren» lädt das Update im Hintergrund; man kann weiterarbeiten. Unten links zeigt eine Karte den Fortschritt, danach einen Countdown von 10 Sekunden; dann schliesst sich ASK, installiert und startet von selbst neu. «Jetzt neu starten» wartet nicht; «Später» installiert erst beim Schliessen von ASK. Chats, Ordner und Einstellungen bleiben.
- Von Hand suchen: Profil → Nach Updates suchen, Einstellungen → Über ASK → Nach Updates suchen oder `/update`. Oder im Chat «Such nach Updates»: ASK fragt in einem Dialog und sucht dann (Werkzeug nach_updates_suchen); installiert wird nur über das Update-Fenster. Beta-Versionen schaltet nur die Person selbst ein oder aus.
- **Beta-Versionen erhalten**: Profil → Beta-Versionen erhalten, Einstellungen → Über ASK oder `/beta`. Beta-Versionen bringen Neues früher und können Fehler haben.
- **Neu in ASK**: Nach jedem Update erscheint einmal eine Karte mit den Neuerungen. Jederzeit: Profil → Neu in ASK.
- **Version**: Einstellungen → Über ASK (Zeile «Version …») oder im Profilmenü.
- Download für die Installation: https://kiyeager.github.io/ASK-Releases/ . Installer und EXE sind nicht signiert; Windows SmartScreen kann beim ersten Start warnen («Weitere Informationen», «Trotzdem ausführen»).
- Die einzelne EXE ohne Installation meldet eine neue Version nur mit «Download öffnen».

## 12. Weiteres

- **Nutzung** (`/nutzung`, Profil → Nutzung, Einstellungen → Nutzung): Aufträge, erzeugte Token, angelegte und geänderte Dateien und Zeit, die letzten 30 Tage als Balken und eine Tabelle pro Projekt. Gezählt wird nur auf diesem Laptop aus den Chats der Projekte; nichts davon geht an ASK. «≈» heisst: ein Teil der Token ist geschätzt.
- **Hilfe** (F1, `/hilfe` oder Profil → Hilfe): ein Fenster wie die Einstellungen. Links «In der Hilfe suchen», «Übersicht» und die Themen (Erste Schritte; Modus und Rückfragen; Dateien und Rückgängig; Chats, Projekte und Tabs; Gedächtnis und Skills; Einstellungen und Updates; Probleme lösen), rechts kurze Fragen zum Aufklappen. Viele Antworten haben einen Knopf, der die passende Stelle öffnet (zum Beispiel «Darstellung öffnen»). Die Übersicht hat Karten für «Einführung», «Tastenkombinationen», «ASK fragen» (schreibt die Frage ins Eingabefeld) und «Neu in ASK». Findet die Suche nichts, schreibt «ASK fragen: …» den Suchtext ins Eingabefeld.
- **Einführung**: Vier Karten beim ersten Start; wieder zeigen unter Profil → Hilfe → Einführung oder Einstellungen → Über ASK → Einführung → Zeigen. «Weiter» (Pfeil nach rechts), «Überspringen» (Esc).
- **Subagents**: ASK gibt Teile grosser Aufträge mit `teilaufgabe` an Subagents ab (Typ «erkunden»: nur lesen; «umsetzen»: ändert nur die zugeteilten Dateien, Befehle nacheinander, Rückfragen mit «Agent n · Titel:» davor; Rückgängig gilt für den ganzen Auftrag; im Plan- und Lernmodus nur «erkunden»). Passt ein Teil nicht, gibt ASK ihn zur Korrektur zurück (höchstens zweimal, «Korrektur 1» auf der Karte). Rechts im Reiter «Agents» sieht man pro Subagent eine Karte mit Status und aktuellem Schritt, oben die Aufgabenliste und die Phase (abarbeiten, zusammenführen, fertig); Klick auf eine Karte zeigt alle Schritte. Eigene Typen als `.ask/agents/<name>.md` im Projekt. Modell und Anzahl gleichzeitig unter Einstellungen → Modelle.
- **Orchestrator (ASK Code)**: ASK verteilt die Arbeit so oft wie möglich an Rollen.
  - Rollen: Worker (umsetzen), Explorer (erkunden), Security (liest, sucht Lücken und Zugangsdaten), Reviewer (liest, prüft Code), Tester (Tests, nur Testdateien), Doku (README).
  - Security und Reviewer mit `prueft` = Titel eines Workers sprechen sich direkt mit ihm ab: Befunde → Korrektur → nochmals prüfen, höchstens 2 Runden.
  - Reiter «Agents» zeigt das als Mindmap: Orchestrator in der Mitte, Worker als Äste, Prüfer als Zweige mit dem Stand der Absprache im Knoten (prüft, behebt, ✓ 2 R., Befunde). Laufende Verbindungen sind animiert, bei breiter Seitenleiste gehen die Äste nach beiden Seiten. Darüber «Jetzt», darunter der Verlauf «wer → wem: was». Klick auf einen Knoten öffnet die Karte.
  - Überlast bei ASK: Alle Subagents eines Chats warten gemeinsam (bis zu 7 Pausen, 2 s bis 60 s).
  - Wie oft ASK aufteilt: Einstellungen → Modelle → «Aufteilen in ASK Code».
  - Robust: Bricht ein Agent ab, startet ASK selbst einen «2. Versuch». Tester mit `prueft` geben rote Tests als Befunde an den Worker zurück. Auch abgebrochene Arbeit wird geprüft. Pro Teilaufgabe gehen 4 Korrekturen.
- **Vorlagen der TF Bern**: Gibt es `C:\Vorlagen` (Schullaptops), kennt ASK die Vorlagen darin und arbeitet in einer Kopie im Projekt; in `C:\Vorlagen` schreibt es nie.
- **Sicherheit im Alltag**: ASK ändert und löscht Dateien im Projektordner direkt. Darum mit Kopien arbeiten und «Rückgängig» kennen. Windows verhindert Schreiben und Löschen ausserhalb des Projektordners. Inhalte gehen an den ASK-Server der Schule.

## 13. Häufige Probleme

| Problem | Was tun |
|---|---|
| ASK zeigt die Anmeldeseite oder «Nicht angemeldet» | Einstellungen → Konto → «Anmelden» (eigenes Fenster). Lädt die Seite nicht: «Im Browser …» (im normalen Browser anmelden, Token in die App einfügen) oder Ctrl+R (Anmeldeseite neu laden). Solange «Verbinde mit ASK …» oder «Anmeldung wird geprüft …» steht, kurz warten. |
| «Verbindung zu ASK unterbrochen» | Die App versucht es selbst bis zu fünfmal. Hilft das nicht, Internet prüfen und später nochmals senden. |
| Terminal läuft nicht (Hinweis unten links) | Klick auf den Hinweis zeigt Details; `/neustart` startet das Terminal neu. Meldungen: Einstellungen → Über ASK → Terminal …. |
| «Python wird eingerichtet (einmalig) …» beim ersten Start | Normal, dauert je nach Laptop und Virenscanner einige Minuten. Danach startet ASK direkt. |
| Ein Fehler erscheint im Chat | Die Meldung sagt, was zu tun ist. «Details kopieren» kopiert die Angaben für die Lehrperson. |
| Windows SmartScreen warnt beim ersten Start | «Weitere Informationen», dann «Trotzdem ausführen» (die App ist nicht signiert). |
| ASK hat etwas Falsches verändert | Beim Auftrag auf «Rückgängig» klicken (Abschnitt 5), oder «Bearbeiten» an der Eingabe. |
| Ein Chat reagiert nicht mehr | Esc oder ■ drücken. ASK hält selbst an, wenn es dreimal denselben Schritt macht oder acht Aufrufe hintereinander scheitern. |
| Word-, Excel- oder PowerPoint-Dateien lassen sich nicht als Vorschau zeigen | Microsoft Office muss installiert sein; sonst «Öffnen» oder «Im Explorer zeigen». |
| Ein Mod wirkt nicht mehr | Mods gibt es in ASK nicht mehr. Aussehen unter Einstellungen → Darstellung, eigene Arbeitsweisen als Skill. |
| ASK sucht nicht im Internet | Der Schalter «Web» im Eingabefeld ist aus. Einschalten (oder `/web`), dann darf ASK suchen und Webseiten öffnen. |
| Ein Projekt ist durchgestrichen | «Ordner nicht gefunden»: Im Menü des Projekts aus der Liste entfernen, oder den Ordner wieder an seinen Platz legen. |
| Etwas ist hier nicht beschrieben | Sag, dass du es nicht sicher weisst, und verweise auf das Fenster «Hilfe» (F1) oder die Lehrperson. |
