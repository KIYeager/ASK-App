# Werkzeuge aus ASK: Testanleitung

Diese Anleitung gilt für Version 0.4.3-beta.1 und wird von Hand mit dem echten ASK (https://ask.ict-tfbern.ch) durchgespielt. Erst wenn alle Punkte passen, wird daraus eine stabile Version. Den Hintergrund erklären `docs/WERKZEUGE_ANALYSE.md` und ENTSCHEIDE E90.

## Vorbereitung

1. Die Beta installieren: Einstellungen → Updates → «Beta-Versionen erhalten» an, dann auf 0.4.3-beta.1 aktualisieren.
2. In der App bei ASK anmelden.
3. Einstellungen → Chat → «Werkzeuge aus ASK» ist an. Unter dem Schalter steht die Liste der Werkzeuge. Fehlt sie, auf «Neu laden» klicken.
4. Im Browser bei ASK mit demselben Konto anmelden, für die Vergleiche.
5. In der App ein Projekt öffnen (für Punkt 4) und das Modell «ASK TFBern» wählen.

Notiere bei jedem Punkt: Modell, Uhrzeit, Ergebnis (passt / passt nicht) und bei Fehlern den Text der Meldung. Mit Ctrl+O siehst du alle Details der Arbeitsschritte.

## 1. NetBox-Abfrage

1. Im Eingabefeld auf «Werkzeuge» klicken.
   - Ist NetBox beim Modell in ASK voreingestellt, steht «Standard» dabei und der Schalter ist an. Sonst NetBox einschalten.
   - Auf dem Knopf steht danach «Werkzeuge · 1» (oder mehr).
2. Fragen: «Welche IP und welches VLAN hat server-01? An welchem Standort steht es?»
   `server-01` steht hier für ein Gerät aus eurem NetBox. Nimm einen echten Gerätenamen, aber schreib ihn nicht in dieses Repository.
3. Erwartet:
   - Im Arbeitsschritt steht «ASK: NetBox» mit der Funktion und `server-01`.
   - Während der Abfrage zeigt die Zeile «Frage NetBox ab … N s» oder die Meldung des Werkzeugs.
   - Danach zeigt ein Klick auf den Schritt Werkzeug, Parameter, Dauer und Ergebnis.
   - Die Antwort nennt IP, VLAN und Standort aus dem Ergebnis, nicht geraten.
4. Gegenprobe Modell-Vorgaben: Modell auf «ASK TFBern (Beta)» stellen und das Menü «Werkzeuge» öffnen. «Standard» muss bei den Werkzeugen stehen, die in ASK unter Modelle → «ASK TFBern (Beta)» → Werkzeuge eingetragen sind, und nur dort.
5. In der ASK-Webseite prüfen: Im Chatverlauf darf kein Chat «New Chat» von der Abfrage übrig sein. Die App löscht ihn nach jedem Aufruf.

## 2. Nicht freigegebenes Werkzeug erscheint nicht

1. Ein Werkzeug wählen, das für dein Konto nicht freigegeben ist. Mit dem ASK-Admin klären, welches, oder ein Testkonto ohne die Gruppe von NetBox nehmen.
2. In der App: Einstellungen → Chat → «Neu laden».
3. Erwartet:
   - Das Werkzeug steht weder in der Liste der Einstellungen noch im Menü «Werkzeuge».
   - Die Frage aus Punkt 1 beantwortet das Modell ohne NetBox: Es sagt, dass es die Daten nicht hat, und rät nicht.
4. Gegenprobe im Browser: Im «+»-Menü von ASK fehlt das Werkzeug für dieses Konto ebenfalls.
5. Wird einem Konto ein Recht entzogen, während die App offen ist, verschwindet das Werkzeug spätestens nach «Neu laden» oder einer neuen Anmeldung. Ein Aufruf dazwischen endet mit «ASK erlaubt deinem Konto dieses Werkzeug nicht» bzw. «hat das Werkzeug nicht aufgerufen».

## 3. Flux Bild

1. Im Projekt: «Mach ein Bild von einem Fuchs im Schnee, Querformat.»
2. Erwartet:
   - Der Schritt heisst «Bild erstellen».
   - Das Bild erscheint gross im Chat und liegt danach unter `bilder/` im Projekt.
   - Flux erscheint **nicht** im Menü «Werkzeuge». Es hat seinen eigenen Weg (E31) und wird nicht doppelt angeboten.

## 4. Gemischt: NetBox, dann Datei

1. Im Projekt, NetBox an: «Hol aus NetBox IP, VLAN und Standort von server-01 und speichere das als Tabelle in `geraete/server-01.md`.»
2. Erwartet:
   - Im selben Auftrag kommt zuerst der Schritt «ASK: NetBox», dann «Schreiben» bzw. «Datei anlegen».
   - `geraete/server-01.md` liegt im Projekt und enthält die Werte aus NetBox.
   - Unter der Antwort steht «Dateien: 1 neu». «Rückgängig» entfernt die Datei wieder.
3. Im Modus «Nachfragen» kommt vor dem NetBox-Aufruf eine Rückfrage «Werkzeug aus ASK ausführen?».

## 5. Werkzeug scheitert oder antwortet nicht

1. Mit dem ASK-Admin ein Scheitern herbeiführen, zum Beispiel:
   - in den Valves von NetBox kurz eine falsche URL eintragen, oder
   - nach einem Gerät fragen, das es nicht gibt («Welche IP hat gibt-es-nicht-99?»).
2. Erwartet:
   - Der Schritt ist rot.
   - Die Kurzmeldung sagt, was ASK oder das Werkzeug gemeldet hat.
   - Die Antwort des Modells sagt in einem Satz, dass die Abfrage nicht ging, und erfindet keine Werte.
   - Der Chat bleibt benutzbar: Eine nächste Frage geht normal.
3. Antwortet ein Werkzeug gar nicht:
   - Spätestens nach 10 Minuten kommt «ASK hat nach 10 Minuten kein Ergebnis … geliefert».
   - ■ (Stopp) bricht den Aufruf sofort ab und hält auch die Aufgabe in ASK an.
4. Lange Antworten: Eine Frage, nach der das Modell lange arbeitet (grosses NetBox-Ergebnis plus Zusammenfassung). Kommt «litellm.APIConnectionError … Timeout on reading data from socket», ist das die Zeitgrenze von LiteLLM (siehe unten), nicht die der App. Bitte mit Uhrzeit notieren.

## 6. Vergleich Browser und App

1. Dieselbe Frage wie in Punkt 1 im Browser in ASK stellen, mit NetBox im «+»-Menü an.
2. Erwartet:
   - IP, VLAN und Standort sind in beiden gleich, weil beide dasselbe Werkzeug auf demselben Server mit denselben Valves aufrufen.
   - Der Text darf anders formuliert sein.
3. Optional ein MCP-Server aus «Integrationen»: im Menü «Werkzeuge» einschalten und eine passende Frage stellen. Im Schritt steht dann der Auftrag in Worten, und ein Klick zeigt jeden Aufruf in ASK mit Ergebnis und die Zusammenfassung von ASK.

## Für den ASK-Admin bzw. LiteLLM

- LiteLLM: `timeout`/`stream_timeout` der ASK-Modelle auf etwa 600 s setzen, ebenso `proxy_read_timeout` eines Proxys davor. Das behebt «Timeout on reading data from socket».
- Open WebUI:
  - `AIOHTTP_CLIENT_TIMEOUT` (Standard 300 s) und `AIOHTTP_CLIENT_TIMEOUT_TOOL_SERVER` für langsame Werkzeugserver prüfen.
  - Bei langsamen MCP-Servern zusätzlich `MCP_INITIALIZE_TIMEOUT`.
- Sagen, ob ASK mit Redis läuft. Ohne Redis sieht die App das Ergebnis erst am Ende der Antwort in ASK.
- Gruppen der Werkzeuge unter «Integrationen» bzw. «Werkzeuge» setzen. Die App zeigt genau das, was dort freigegeben ist.
- Standard-Werkzeuge bei «ASK TFBern» / «ASK TFBern (Beta)» unter Modelle → Werkzeuge eintragen, wenn sie in jedem Chat an sein sollen.
