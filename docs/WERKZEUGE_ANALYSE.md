# Werkzeuge aus ASK in der App: Analyse

Stand: 29.11.2026, App 0.4.2 (Tag `v0.4.2`, `aec8c00`), Open WebUI 0.13.5 (Commit `926f826`). Gelesen wurden `backend/open_webui/main.py` (`chat_completion`), `utils/middleware.py`, `utils/tools.py`, `routers/tools.py`, `socket/main.py`, `utils/chat_id.py` und `env.py`. Zeilennummern beziehen sich auf diesen Stand.

## 1. Wie die App heute mit ASK spricht

- **Chat:** `askapi.rs` (`AskSession::chat`) schickt jede Runde an `POST /api/chat/completions`, mit Streaming und **immer mit eigenem `tools`-Feld**. Die Werkzeugschleife läuft in der App (`agent.rs`, `step()`): Das Modell ruft ein Werkzeug auf, die App führt es aus (Freigaben über `approvals.rs`) und schickt das Ergebnis in der nächsten Runde mit. Es gibt keine `chat_id`, keine `session_id` und keine `tool_ids`. ASK dient nur als Modell-Zugang.
- **Eigene Werkzeuge der App:** `tools.rs` (Dateien, Terminal, Suche), `docs.rs` (ASK Docs), Gedächtnis, `web.rs` (Websuche über ASK), `visual.rs`, `servers.rs`, Hilfsagent, Fragen an die Person, Ziele. Daneben gibt es einen Textmodus mit `<tool_call>`.
- **Ein Server-Werkzeug gibt es schon:** Flux (`bild.rs`, E31). Das Modell der App ruft `bild_erstellen` auf. Die App legt dann einen vorübergehenden Chat an (`/api/v1/chats/new`) und schickt eine eigene Anfrage mit `tool_ids: ["flux_bild"]`, `chat_id`, `id` und `session_id`. Danach liest sie die Antwort aus dem Chat (`/api/v1/chats/{id}`, `/api/tasks/chat/{id}`) und löscht den Chat. Ob Flux in der Liste `/api/v1/tools/` steht, prüft die App bei der Anmeldung.
- **Zeitlimits der App:** Steht der Datenstrom 5 Minuten still, bricht die App ab (`askapi.rs`, `STALL_MS`). Eine laufende Antwort hat kein Gesamtlimit. Flux hat 5 Minuten (`bild.rs`), das Zusammenfassen des Verlaufs 150 s.
- **Konfiguration:** Die ASK-Adresse kommt aus `resources/app-config.json` (`askUrl`) und den Einstellungen; im Code steht keine Adresse fest. Eine `.env` gibt es nicht. Ein Wert in der Konfiguration ist der übliche Weg.

## 2. Was Open WebUI 0.13.5 macht

### 2.1 Werkzeugliste des Kontos

`GET /api/v1/tools/` (`routers/tools.py`, Zeile 80) liefert alles, was die Person verwenden darf. Der Server filtert selbst nach Gruppen und Freigaben (Zeile 216 ff., `has_connection_access`).

| Art | `id` | Funktionen in der Liste |
|---|---|---|
| Python-Werkzeug (z. B. «Flux Bild», «TF Bern Dokumente») | z. B. `flux_bild` | `specs` mit Name, Beschreibung und Parametern |
| OpenAPI-Werkzeugserver (Admin → Integrationen) | `server:<id>` | `specs` mit Parametern (gefiltert nach `function_name_filter_list`) |
| MCP-Server (Admin → Integrationen) | `server:mcp:<id>` | **keine** `specs`; `GET /api/v1/tools/id/server:mcp:<id>/specs` gibt nur Name und Beschreibung, **ohne Parameter** (Zeile 263) |

Admins sehen bei `BYPASS_ADMIN_ACCESS_CONTROL` alles. Valves und Tokens (z. B. NetBox-URL und -Token) kommen in keiner dieser Antworten vor. Sie bleiben auf dem Server.

### 2.2 Werkzeuge in der Anfrage

- `tool_ids` im Body von `/api/chat/completions`: Liste der `id` aus 2.1, gemischt erlaubt (`flux_bild`, `server:netbox`, `server:mcp:xyz`). In `process_chat_payload` (`middleware.py`, Zeile 2731 ff.) lädt der Server sie mit Rechteprüfung (`get_tools` prüft `AccessGrants` noch einmal, `connect_mcp_server` ebenso). Ein Werkzeug ohne Recht fällt still weg.
- Ein eigenes Feld `tool_servers` gibt es in 0.13.5 nicht mehr. Werkzeugserver laufen nur noch über `tool_ids` mit `server:`.
- **Wichtig (Zeile 2726):** Steht im Body ein eigenes `tools`-Feld, überspringt der Server die ganze Auflösung, und `tool_ids` wirkt **gar nicht**. Genau so fragt die App heute an.
- `params.function_calling` ist ohne Angabe `native` (`main.py`, Zeile 1355). Die Werkzeugbeschreibungen gehen dann als `tools` ans Modell.

### 2.3 Wer die Werkzeuge ausführt

- Der Server führt Werkzeugaufrufe **nur** aus, wenn die Anfrage zu einem gespeicherten Chat gehört, also `chat_id` (kein `temporary:`/`local:`) und `id` (Nachricht) enthält. Nur dann gibt es einen `event_emitter` (`get_event_emitter_and_caller`, Zeile 3175), und nur mit ihm läuft die Schleife in `streaming_chat_response_handler` (Zeile 4366).
- **Ohne Chat** reicht der Server den Datenstrom nur durch (Zeile 6684). Das Modell sieht die Server-Werkzeuge und ruft sie auf, die Aufrufe landen aber unausgeführt beim Aufrufer. Die App kann sie nicht selbst ausführen. Einen allgemeinen Endpunkt «führe Werkzeug X aus» gibt es nicht. `/api/v1/tools/id/{id}/mcp/app/rpc` verlangt eine vom Server signierte Bindung und gilt nur für MCP-Apps; ihn zu benutzen hiesse, eine Sperre zu umgehen.
- Vorübergehende Chats (`temporary:`) brauchen eine echte Socket.IO-Sitzung (`register_temporary_chat_session`). Für die App kommt darum nur ein gespeicherter Chat in Frage, der danach gelöscht wird (wie bei Flux).
- Mit `session_id` (beliebiger Wert): Die Anfrage kehrt sofort mit `{"status": true, "task_ids": [...], "chat_id": ...}` zurück (`main.py`, Zeile 1915). Die Arbeit läuft im Hintergrund.
  - Ohne `session_id`: Die Anfrage wartet, bis alles fertig ist, und gibt dann `null` zurück (Zeile 2006).
  - Mit `session_id` fügt der Server auch seine eingebauten Werkzeuge hinzu (Wissen, Notizen, Skills usw.; `use_builtin_tools`, Zeile 2142). So macht es die Webseite.
- Fragt das Werkzeug nach einer Freigabe (Admin-Einstellung `chat.tool_permissions`), hält der Server an und wartet auf `POST /api/v1/chats/{id}/messages/{mid}/resolve` (`main.py`, Zeile 2021).
- Grenze: höchstens `CHAT_RESPONSE_MAX_TOOL_CALL_ITERATIONS` (Standard 1024) Runden.

### 2.4 Fortschritt und Ergebnis

- Was ein Werkzeug als `status` meldet (z. B. «Frage NetBox ab …»), speichert der Server sofort in der Nachricht (`statusHistory`; `socket/main.py`, Zeile 1673) und schickt es per Socket.IO an den Raum `user:<id>`.
- Die Aufrufe stehen in der Nachricht unter `output`:
  - `{"type":"function_call","name","arguments","call_id","status"}`
  - `{"type":"function_call_output","call_id","output":[{"type":"input_text","text":…}],"files","embeds","status"}`
  - Im Text erscheinen sie als `<details type="tool_calls" …>`.
- Während der Arbeit stehen Text und `output` nur im Redis-Zwischenspeicher. `GET /api/v1/chats/{id}` blendet sie ein (`overlay_response_streams`, `routers/chats.py`, Zeile 104), **aber nur, wenn ASK mit Redis läuft**. Sonst kommt `output` erst am Ende in die Datenbank, und die Status-Meldungen sind während der Arbeit das Einzige, was man sieht. Live ginge es nur über Socket.IO.
- Bilder (Flux) kommen als `files` am Ergebnis oder an der Nachricht.

### 2.5 Standard-Werkzeuge eines Modells

`meta.toolIds` eines Modells (`/api/models`, `info.meta.toolIds`) ist **nur eine Vorgabe für die Oberfläche**. Der Server aktiviert sie nicht selbst. Die Webseite setzt sie beim Öffnen eines Chats in die Auswahl und schickt sie als `tool_ids`; die Automationen machen es genauso (`utils/automations.py`, Zeile 191). Die App muss es also gleich machen.

Welche Werkzeuge «ASK TFBern» und «ASK TFBern (Beta)» als Vorgabe haben, kann ich von hier aus nicht prüfen. Dafür braucht es eine Anmeldung bei ASK, und dieser Rechner erreicht ASK nicht. Die App liest es zur Laufzeit aus `/api/models`; Testanleitung Punkt 1 prüft es.

### 2.6 Zeitlimits auf dem Server

Die Meldung `litellm.APIConnectionError … Timeout on reading data from socket` kommt **nicht** von der App. LiteLLM wartet zu lange auf das eigentliche Modell (vLLM/Ollama o. ä.) und gibt auf. Das passiert bei langen Antworten oder langen Pausen, etwa wenn das Modell nach einem grossen Werkzeugergebnis lange «denkt», bevor das erste Zeichen kommt. Einstellen lässt sich das nur auf dem Server:

- **LiteLLM:** `timeout` bzw. `stream_timeout` pro Modell in `model_list` (oder `litellm_settings.request_timeout`); bei Proxys davor (nginx/Traefik) `proxy_read_timeout`.
- **Open WebUI:** `AIOHTTP_CLIENT_TIMEOUT` (Standard 300 s, `env.py`, Zeile 598) für Modellanfragen, `AIOHTTP_CLIENT_TIMEOUT_TOOL_SERVER` für OpenAPI-Werkzeugserver (Standard wie oben), `AIOHTTP_CLIENT_TIMEOUT_TOOL_SERVER_DATA` (10 s, Laden der Spezifikation), `MCP_INITIALIZE_TIMEOUT` (10 s, Verbindung zum MCP-Server).

Die App selbst bricht erst nach 5 Minuten ohne jedes Zeichen ab. Läuft ein Werkzeug auf dem Server (Wege A–C unten), wartet sie auf den Chat, nicht auf einen Datenstrom. Ein langsames Werkzeug lässt dort also nichts abreissen. Die Grenze dafür liegt bei 10 Minuten.

## 3. Lassen sich Server- und App-Werkzeuge in einem Lauf mischen?

**In einer einzigen Anfrage nein**, und das liegt an Open WebUI, nicht an der App:

- Schickt die App eigene `tools`, ignoriert der Server `tool_ids` (2.2).
- Schickt sie `tool_ids` ohne eigene `tools`, führt der Server die Server-Werkzeuge aus. Die App-Werkzeuge (Dateien, Terminal, Docs) kennt das Modell dann nicht. Einen Rückkanal, über den der Server die App ein Werkzeug ausführen lässt («direct tools»), gibt es in 0.13.5 nicht mehr.

**Über mehrere Anfragen ja:** Die Schleife bleibt in der App. Wenn das Modell ein Server-Werkzeug braucht, macht die App dafür eine eigene Anfrage an ASK in einem kurzen Chat (wie Flux heute) und gibt das Ergebnis dem Modell zurück. «NetBox abfragen, dann Datei schreiben» geht so in einem Auftrag. Wie genau, unterscheidet die Wege A und B.

## 4. Mögliche Wege

### Weg A: ein Stellvertreter-Werkzeug pro Server-Funktion

Die App holt die Liste `/api/v1/tools/` und baut für jede Funktion mit Parametern (Python-Werkzeuge, OpenAPI-Server) ein Werkzeug `ask__<funktion>` mit denselben Parametern. Ruft das Modell es auf, macht die App eine kurze Anfrage an ASK: vorübergehender Chat, `tool_ids` = nur dieses Werkzeug, Anweisung «rufe `<funktion>` mit genau diesen Argumenten auf». Danach wartet sie auf das Ergebnis im Chat, hält die Aufgabe an, sobald `function_call_output` da ist, und löscht den Chat.

- **Vorteile:**
  - Das Modell der App sieht jedes Werkzeug mit seinen echten Parametern und entscheidet selbst.
  - Es lässt sich mit allen App-Werkzeugen mischen, und App-Freigaben, Stopp und Anzeige bleiben wie bisher.
  - In die App gelangen nur Parameter und Ergebnis.
  - Die Rechte prüft der Server bei jedem Aufruf.
- **Nachteile:**
  - Pro Aufruf eine zusätzliche kurze Modellanfrage (einige Sekunden).
  - Das Modell in ASK könnte die Argumente leicht ändern. Das lässt sich prüfen und melden, aber nicht ganz verhindern.
  - **MCP-Server gehen so nicht sauber**, weil ASK ihre Parameter nicht herausgibt (2.1).
  - Bei vielen Werkzeugen wird die Liste für das Modell lang; Grenze nötig, Vorschlag 40.

### Weg B: ein Werkzeug «ASK-Werkzeuge» als Unterauftrag

Das Modell der App bekommt **ein** Werkzeug `ask_werkzeuge(auftrag, werkzeuge)`. Die Werkzeuge sind nur mit Namen und Beschreibung aufgelistet. Die App schickt den Auftrag als eigene Anfrage an ASK, mit `tool_ids` = den gewählten Werkzeugen. Das Modell in ASK erledigt ihn mit den Server-Werkzeugen, auch mehrere nacheinander. Die App bekommt die Antwort und alle Aufrufe mit Ergebnis zurück.

- **Vorteile:**
  - Geht für alle Arten gleich, **auch MCP**.
  - Server-seitig läuft es genau wie im Browser, also auf denselben Daten.
  - Mehrere Server-Werkzeuge in einem Unterauftrag kosten nur eine Anfrage aus der App.
  - Mischen mit App-Werkzeugen geht.
- **Nachteile:**
  - Zwei Modelle arbeiten hintereinander: Die App gibt einen Auftrag in Worten weiter, und welche Parameter benutzt werden, entscheidet ASK. Die App zeigt sie trotzdem an, weil sie im Ergebnis stehen.
  - Etwas mehr Rechenaufwand.
  - Die Antwort an das Modell der App ist eine Zusammenfassung plus Rohdaten.

### Weg C: Chats mit Server-Werkzeugen ganz an ASK abgeben

Sind in einem Chat Server-Werkzeuge an, schickt die App die Runde als normalen ASK-Chat mit `tool_ids` und ohne eigene `tools`. ASK macht alles selbst, die App zeigt nur an.

- **Vorteile:**
  - Genau wie im Browser.
  - Am wenigsten eigener Code.
  - Alle Arten inklusive MCP.
  - Nur eine Anfrage.
- **Nachteile:**
  - **In solchen Runden gibt es keine App-Werkzeuge**: keine Dateien, kein Terminal, keine Docs, keine Freigaben der App. Die gemischte Aufgabe (NetBox → Datei) geht nicht, obwohl sie verlangt ist.
  - Die App-Chats würden in ASK gespeichert.
  - Bestehende Funktionen ändern ihr Verhalten, sobald ein Werkzeug an ist.

### Entscheid: A und B zusammen (umgesetzt, ENTSCHEIDE E90)

- Funktionen mit bekannten Parametern (Python-Werkzeuge wie Flux und «TF Bern Dokumente», OpenAPI-Server wie NetBox) gehen über **A**. Das Modell ruft sie direkt mit Parametern auf.
- **MCP-Server** gehen über **B**, als ein Werkzeug pro Server mit Parameter `auftrag`. Ihre Parameter kennt nur ASK.

Beides benutzt denselben Ablauf in der App: kurzer Chat, `tool_ids`, auf das Ergebnis warten, anhalten, löschen. Flux bleibt, wie es ist (eigener Weg mit Speichern der Bilder), und erscheint nicht doppelt.

Dazu kommt, was für alle Wege gilt:

- **Liste dynamisch:** bei jeder Anmeldung und auf Knopfdruck neu von `/api/v1/tools/`. Nichts ist fest eingetragen. Es erscheint nur, was ASK für das Konto liefert.
- **Vorgaben des Modells:** `info.meta.toolIds` aus `/api/models` ist beim gewählten Modell automatisch an.
- **Auswahl pro Chat:** wie das «+»-Menü in ASK, als Liste mit Schaltern im Eingabefeld, gespeichert am Chat.
- **Anzeige:**
  - Während das Werkzeug läuft, zeigt die App «Frage NetBox ab …» bzw. die Status-Meldung des Werkzeugs aus ASK.
  - Danach ein aufklappbarer Block mit Werkzeug, Parametern und Ergebnis.
  - Fehler, Zeitüberschreitung und fehlendes Recht erscheinen als verständliche Meldung. Das Modell bekommt sie als Ergebnis und kann weitermachen.
- **Freigaben:**
  - Server-Werkzeuge, die nur lesen, laufen ohne Rückfrage.
  - Was die App nicht einschätzen kann, fragt sie wie bei anderen Werkzeugen mit Aussenwirkung (Vorschlag: fragen, ausser die Person hat «immer erlauben» gewählt).
  - Verlangt ASK selbst eine Freigabe (2.3), zeigt die App sie an und gibt die Antwort über `/resolve` weiter.

## 5. Was nicht geht oder offen ist

- **Eine einzige Anfrage mit beiden Arten von Werkzeugen** geht mit Open WebUI 0.13.5 nicht (Abschnitt 3).
- **MCP-Parameter** gibt ASK nicht heraus. Darum laufen MCP-Server über einen Auftrag in Worten (Weg B).
- **Live-Fortschritt** (Text und Aufrufe während der Arbeit) gibt es über `GET /api/v1/chats/{id}` nur, wenn ASK mit Redis läuft. Die Status-Meldungen der Werkzeuge kommen immer. Ob ASK Redis hat, muss der ASK-Admin sagen. Ohne Redis zeigt die App bis zum Ergebnis die Status-Meldungen und «läuft …».
- **Vorgaben von «ASK TFBern» / «ASK TFBern (Beta)»** konnte ich nicht nachsehen (kein Zugang zu ASK von hier).
- Die kurzen Chats erscheinen für ein paar Sekunden in der ASK-Chatliste der Person und werden danach gelöscht (wie bei Flux). Bricht die App mittendrin ab, kann einer liegen bleiben. Die App räumt beim nächsten Start auf.

## 6. Für den ASK-Admin bzw. LiteLLM

1. LiteLLM: `timeout`/`stream_timeout` für die ASK-Modelle erhöhen (Vorschlag 600 s), ebenso `proxy_read_timeout` eines Proxys davor. Das behebt «Timeout on reading data from socket».
2. Open WebUI: `AIOHTTP_CLIENT_TIMEOUT` (Standard 300 s) und `AIOHTTP_CLIENT_TIMEOUT_TOOL_SERVER` für langsame Werkzeugserver (NetBox) prüfen; `MCP_INITIALIZE_TIMEOUT` bei langsamen MCP-Servern.
3. Sagen, ob ASK mit Redis läuft (Live-Fortschritt).
4. Bei NetBox und den anderen Servern unter «Integrationen» die Gruppen setzen. Die App zeigt genau das, was dort freigegeben ist.
5. Wenn gewünscht, Standard-Werkzeuge bei «ASK TFBern» / «ASK TFBern (Beta)» unter Modelle → Werkzeuge setzen. Die App übernimmt sie.
