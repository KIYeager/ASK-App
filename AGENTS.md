# Anweisungen für KI-Agenten

Gilt für alle Agenten, die in diesem Repository arbeiten (Claude Code, Codex, Copilot und andere).

## Neue Versionen: Unternehmensportal statt GitHub

ASK sucht nicht selbst nach Updates; neue Versionen kommen über das Unternehmensportal der Schule (Intune; ENTSCHEIDE E130). Ein Merge veröffentlicht nichts, und PRs brauchen kein Label für eine Release-Art mehr.

- Eine neue Version setzt man mit `npm run neue-version -- 0.6.0 "Text für «Neu in ASK»"` (`scripts/version.js`): Version in `package.json` und `package-lock.json`, Text in `resources/neu.json`. Danach unter Windows bauen (`npm run dist`) und ins Unternehmensportal stellen (README, «Neue Version bauen und verteilen»).
- Setz eine neue Version nur, wenn die Person darum bittet. Frag dann nach der Nummer und schlag einen Text vor: für Lernende verständlich, ohne Fachbegriffe.
- Baue keinen Weg ein, über den die App selbst Updates sucht, lädt oder installiert.

Mergen, freigeben und Labels an PRs anderer Personen ändern nur auf ausdrücklichen Wunsch.

## Vor dem Mergen: neuen Stand von `main` holen

Auf `main` kommen laufend Commits dazu, weil andere PRs gemergt werden.

1. **Vor der Arbeit:** `git fetch origin main` und vom neuesten `main` aus beginnen. Ist der PR deines Branches schon gemergt, den Branch neu von `origin/main` aufsetzen, statt auf dem alten Stand weiterzumachen.
2. **Vor dem Push und vor dem PR:** nochmals `git fetch origin main`. Ist `main` weiter als die Basis deines Branches (`git log --oneline HEAD..origin/main` zeigt etwas), `origin/main` in den Branch mergen (nicht rebasen, kein Force-Push auf fremde Branches), Konflikte lösen, Lint und Tests erneut laufen lassen.
3. **Vor dem Mergen:** direkt davor prüfen, ob `main` seit dem letzten Lauf der CI neue Commits hat (PR-Status «hinter `main`» oder `git log HEAD..origin/main`). Wenn ja: `main` in den Branch mergen, pushen und die CI auf diesem Stand abwarten. Erst mergen, wenn alle Prüfungen auf dem aktuellen Kopf des PRs grün sind und es keinen Konflikt gibt.
4. **Nach dem Merge:** `git fetch origin main`; dieser Stand ist die Basis der nächsten Arbeit.

## Neue Einstellungen: auch per Chat änderbar

ASK kann Einstellungen auf Bitte der Person selbst ändern («mach den hellen Modus an»): mit dem Werkzeug `einstellung_aendern` (`src-tauri/core/src/memorytools.rs`, ENTSCHEIDE E114 und E127). Jede Änderung zeigt zuerst einen Dialog mit «Jetzt» und «Neu», die Person bestätigt mit «Ja».

Wenn du eine neue Einstellung einbaust (Schalter, Auswahl, Zahl unter Einstellungen oder im Eingabefeld), bau sie in `einstellung_aendern` ein, ausser sie ist zu heikel dafür:

1. **Entscheiden.** Zu heikel und darum nicht per Chat sind Einstellungen, mit denen ASK sich selbst mehr Rechte gäbe, ohne dass der Dialog das Risiko klar zeigen kann, oder die die Person bewusst selbst setzt: Anmeldung und Adresse von ASK, Git-Konten und Tokens, Autostart, Chats in ASK speichern, Werkzeuge aus ASK, eigene Anweisungen, Prüfmodell und Stufe der Rückfragen, Kontextgrösse, Modus von ASK Code (vollständige Liste in E127). Im Zweifel: per Chat mit Warnsatz, statt gar nicht. Frag die Person, wenn es knapp ist.
2. **Einbauen** in `memorytools.rs`:
   - Schlüssel auf Deutsch ohne Umlaute in `SETTING_KEYS` (z. B. `neue_seitenleiste`) und mit den erlaubten Werten in die Beschreibung des Werkzeugs.
   - Ein Zweig in `plan_setting`, der denselben Befehl aufruft wie der Knopf in den Einstellungen (`prefs:set`, `settings:set` …), mit demselben Standardwert wie die Oberfläche (`pref_flag`, `setting_flag`, `choice`). Kein zweiter Weg an `App::handle` vorbei.
   - Bei heiklen Werten ein Warnsatz (`warn_on` bzw. `warn_off`): Dann ist «Ja» rot und der Satz sagt, was die Änderung bedeutet.
   - Der Befehl in `app.rs` muss den Schlüssel annehmen (Liste in `settings:set`, Standardwerte in `prefs()`).
3. **Oberfläche:** Ändert sich die Einstellung von aussen, muss die Oberfläche das ohne Neustart zeigen (Wert aus `state` lesen, nicht nur einmal beim Start).
4. **Texte:** Liste im Systemprompt (`app_facts` in `app.rs`) und im Skill `resources/standard-skills/ask-hilfe/SKILL.md` ergänzen.
5. **Tests:** In `memorytools.rs` einen Fall für Befehl und Wert, bei heiklen Werten die Warnung. `jede_einstellung_der_liste_ist_umgesetzt_und_beschrieben` prüft, dass jeder Schlüssel umgesetzt und beschrieben ist.
6. **Doku:** Im Eintrag in `docs/ENTSCHEIDE.md` festhalten, ob die Einstellung per Chat geht und, wenn nicht, warum.

## Öffentliches Repository: keine Zugangsdaten

Das Repository ist öffentlich, die ganze Git-Historie auch. Geschützt ist ASK durch die Anmeldung bei Open WebUI.

- Nie Passwörter, Tokens, API-Schlüssel, private Schlüssel oder andere Zugangsdaten committen, auch nicht in Tests, Doku oder PR-Texten. Test-Tokens sind erkennbar erfunden (z. B. `gh-test-token`).
- Welche Werkzeuge und Dienste es gibt (z. B. NetBox) und die Adresse von ASK dürfen dastehen.
- Erfundene Beispiele mit Platzhaltern schreiben: Geräte wie `server-01`, IP-Adressen aus `192.0.2.0/24`, E-Mail-Adressen unter `example.org`.
- Vor dem Push `git diff origin/main` auf Zugangsdaten durchsehen.
