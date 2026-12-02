// Klicktests für den Modus ASK Code (ENTSCHEIDE E102) in der Attrappe. Aufruf: npm run test:ui
import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { start, type } from './harness.mjs';

let h;
before(async () => { h = await start(); });
after(async () => { await h?.stop(); });

test('Umschalter «ASK | ASK Code»: gemerkt, Liste nur mit Code-Sitzungen, eigene Reiter', async () => {
  const page = await h.page();
  assert.equal(await page.locator('#view-ask').getAttribute('aria-selected'), 'true');
  await page.click('#view-code');
  await page.waitForSelector('.app.code-view');
  assert.deepEqual((await page.calls('setPrefs')).pop(), [{ view: 'code' }]);
  assert.ok(!/Ausgaben auswerten/.test(await page.locator('.chat-group').allInnerTexts().then((t) => t.join('\n'))), 'normale Chats nicht in ASK Code');
  assert.match(await page.locator('.chat-group').allInnerTexts().then((t) => t.join('\n')), /Login-Seite mit Validierung/);
  assert.equal(await page.locator('.chat-group.free').count(), 0, 'ohne Projekt gibt es in ASK Code nichts');
  for (const id of ['#tab-changes', '#tab-terminal', '#tab-agents', '#tab-github']) assert.equal(await page.locator(id).count(), 1, id);
  assert.equal(await page.locator('#tab-docs').count(), 0, 'Docs nur im normalen ASK');
  // Startseite: wofür ASK Code da ist, Beispiele füllen das Eingabefeld
  assert.match(await page.locator('#code-welcome').innerText(), /ASK Code ist für deine Programmier-Projekte da/);
  assert.deepEqual(await page.locator('.examples .example').allInnerTexts(), ['Projekt erklären', 'Fehler finden', 'Tests schreiben', 'Funktion bauen']);
  await page.click('.examples .example:has-text("Fehler finden")');
  assert.equal(await page.locator('#input').inputValue(), 'Finde und behebe den Fehler: ');
  await page.click('#view-ask');
  await page.waitForSelector('.app:not(.code-view)');
  assert.match(await page.locator('.chat-group').allInnerTexts().then((t) => t.join('\n')), /Ausgaben auswerten/);
  assert.deepEqual(page.errors, []);
});

test('Code-Sitzung: Schritte als Zeilen, Änderungen mit Diff und Zurücksetzen, Terminal, neue Eingabe als Code-Sitzung', async () => {
  const page = await h.page('ansicht=code');
  await page.click('text=Login-Seite mit Validierung');
  await page.waitForSelector('.msg.tool .name:text("Bearbeiten")');
  assert.equal(await page.locator('.work-head:visible').count(), 0, 'keine zugeklappte Karte');
  await page.click('#tab-changes');
  await page.waitForSelector('.change-list li');
  assert.deepEqual(await page.locator('.change-file .path').allInnerTexts(), ['login.html', 'src/app.js']);
  await page.click('.change-file:has-text("src/app.js")');
  await page.waitForSelector('.change-diff');
  assert.deepEqual((await page.calls('chatFileDiff'))[0], ['k0', 'src/app.js'], 'Vergleich mit der Sicherung vor der Sitzung');
  await page.click('.change:has-text("login.html") .change-revert');
  await page.waitForSelector('.change.st-zurückgesetzt');
  assert.deepEqual((await page.calls('chatRevertFile'))[0], ['k0', 'login.html']);
  await page.click('#tab-terminal');
  assert.match(await page.locator('.cmd-list').innerText(), /npm test/);
  // Code-Chats tragen in den Tabs oben ein Zeichen (E104)
  assert.equal(await page.locator('.tabs .tab.on .tab-code').count(), 1, 'Code-Sitzung im Tab markiert');
  assert.equal(await page.locator('.tabs .tab:has-text("Ausgaben auswerten") .tab-code').count(), 0, 'normaler Chat ohne Zeichen');
  await type(page, 'Prüf auch die Domain');
  // Gedanken live offen, danach zugeklappt als «Gedanken»
  await page.waitForSelector('.thinking.live[open]');
  assert.match(await page.locator('.thinking.live summary').innerText(), /Denkt nach/);
  await page.waitForSelector('.thinking.live', { state: 'detached', timeout: 15000 });
  assert.equal(await page.locator('.thinking:not([open])').count() >= 2, true, 'nach dem Denken zu');
  await page.locator('.thinking summary').first().click();
  assert.equal(await page.locator('.thinking[open]').count(), 1, 'Klick klappt auf');
  const sent = await page.calls('chatSend');
  assert.equal(sent.at(-1)[1].code, true, 'Eingaben aus ASK Code machen den Chat zur Code-Sitzung');
  assert.deepEqual(page.errors, []);
});

test('Modus-Wahl in ASK Code: fünf Stufen, gespeichert als codeMode', async () => {
  const page = await h.page('ansicht=code');
  await page.click('text=Login-Seite mit Validierung');
  await page.click('#mode-btn');
  const names = await page.locator('#mode-pop .mode-name').allInnerTexts();
  assert.deepEqual(names, ['Nachfragen', 'Änderungen erlauben', 'Planmodus', 'Auto (ASK prüft)', 'Alles erlauben']);
  await page.click('#mode-pop .mode-opt:has-text("Änderungen erlauben")');
  assert.deepEqual((await page.calls('setSettings')).pop(), [{ codeMode: 'dateien' }]);
  await page.waitForSelector('#mode-btn.mode-dateien');
  // «Alles erlauben» nur nach einer Warnung (E116): Dialog mit Ausrufezeichen oben links, «Nein» lässt den Modus, «Ja» schaltet um
  await page.click('#mode-btn');
  await page.click('#mode-pop .mode-opt:has-text("Alles erlauben")');
  await page.waitForSelector('.app-ask');
  assert.match(await page.locator('.app-ask').innerText(), /«Alles erlauben» einschalten\?/);
  assert.equal(await page.locator('.app-ask .app-ask-icon svg').getAttribute('data-icon'), 'alert', 'Ausrufezeichen statt Papierkorb');
  await page.click('.app-ask button:has-text("Nein")');
  await page.waitForSelector('.app-ask', { state: 'detached' });
  assert.equal(await page.locator('#mode-btn.mode-dateien').count(), 1, 'abgebrochen: Modus bleibt');
  await page.click('#mode-btn');
  await page.click('#mode-pop .mode-opt:has-text("Alles erlauben")');
  await page.click('.app-ask button:has-text("Ja")');
  await page.waitForSelector('#mode-btn.mode-alles');
  // Befehle: kein Lernmodus und kein Abgabe-Check in ASK Code
  await page.fill('#input', '/');
  const cmds = await page.locator('#slash [role="option"]').allInnerTexts();
  assert.ok(!cmds.some((c) => c.startsWith('/lernen') || c.startsWith('/abgabe')), cmds.join(' | '));
});

test('Orchestrator in ASK Code: Mindmap mit Rollen, Absprache Security ↔ Worker, Verlauf', async () => {
  const page = await h.page('ansicht=code');
  await page.click('text=Login-Seite mit Validierung');
  await page.waitForSelector('.msg.tool');
  await type(page, 'Bau einen sicheren Login mit Orchestrator');
  await page.waitForSelector('#tab-agents[aria-selected="true"]', { timeout: 8000 });
  await page.waitForSelector('.workflow .am-node.k-root.st-arbeitet');
  // Während der Absprache: «Jetzt» nennt sie, der Zweig läuft animiert, der Prüfer zeigt «behebt»
  await page.waitForSelector('.wf-now li.s-live:has-text("bessert nach: Befunde von Security")', { timeout: 30000 });
  assert.ok(await page.locator('.am-edge.s-live').count() >= 1, 'laufender Zweig');
  await page.waitForSelector('.am-badge.s-ok:has-text("✓ 2 R.")', { timeout: 30000 });
  await page.waitForSelector('.am-node.k-root:not(.st-arbeitet)', { timeout: 30000 });
  const roles = await page.locator('.am-node .am-role').evaluateAll((els) => els.map((e) => e.childNodes[0]?.textContent.split(' · ')[0].trim()));
  assert.deepEqual(roles, ['Orchestrator', 'Explorer', 'Worker', 'Security', 'Reviewer', 'Tester']);
  assert.equal(await page.locator('.am-edge').count(), 5, 'drei Äste, zwei Zweige');
  await page.click('.wf-log summary');
  assert.match(await page.locator('.wf-log').innerText(), /Security → «Login»: Befunde, bitte beheben/);
  // Klick auf einen Knoten öffnet die Karte
  await page.locator('.am-node.k-check').first().click();
  // Klick auf den Prüfer öffnet seine letzte Runde
  await page.waitForSelector('.agent-card.open[data-id="sb3~r2"] .agent-report');
  assert.match(await page.locator('.agent-card[data-id="sb3~r2"]').innerText(), /prüft «Login» · ok/);
  assert.match(await page.locator('.agent-card[data-id="sb3"]').innerText(), /prüft «Login» · Befunde/);
  assert.deepEqual(page.errors, []);
});

test('Knöpfe in ASK Code: Änderungen prüfen, Commit, Behebe das, Hooks einrichten, /hooks (E106)', async () => {
  const page = await h.page('ansicht=code');
  await page.click('text=Login-Seite mit Validierung');
  await page.waitForSelector('.msg.tool');
  await page.click('#tab-changes');
  await page.click('#changes-review');
  assert.equal((await page.calls('chatReview')).length, 1, '«Änderungen prüfen» startet /review');
  await page.click('#changes-commit');
  const sent = await page.calls('chatSend');
  assert.match(sent.at(-1)[0], /Commit-Nachricht .* git_hochladen/);
  await page.waitForSelector('#changes-review:not([disabled])', { timeout: 15000 });
  // Terminal: fehlgeschlagener Befehl mit «Behebe das»
  await page.click('#tab-terminal');
  assert.equal(await page.locator('.cmd.bad .cmd-fix').count(), 1, 'nur beim fehlgeschlagenen Befehl');
  await page.click('.cmd.bad .cmd-fix');
  await page.waitForTimeout(300); // während ASK arbeitet, landet der Auftrag im Eingabefeld, sonst geht er direkt los
  const fix = (await page.calls('chatSend')).at(-1)[0];
  const typed = await page.locator('#input').inputValue();
  assert.match(fix.includes('npm run lint') ? fix : typed, /Der Befehl `npm run lint` ist fehlgeschlagen \(Exitcode 1[^)]*\)\. Finde die Ursache[\s\S]*no-unused-vars/);
  // Hooks einrichten schreibt den Auftrag ins Eingabefeld, ebenso /hooks
  await page.fill('#input', '');
  await page.click('#hooks-setup');
  assert.match(await page.locator('#input').inputValue(), /^Richte Hooks für dieses Projekt ein/);
  await page.fill('#input', '/hoo');
  assert.match((await page.locator('#slash [role="option"]').allInnerTexts()).join('\n'), /\/hooks/);
  assert.deepEqual(page.errors, []);
});

test('Die Ansicht folgt dem geöffneten Chat: normaler Chat aus ASK Code heraus (Ctrl+K, Tab) zeigt ASK und seinen Modus', async () => {
  const page = await h.page('ansicht=code');
  await page.waitForSelector('.app.code-view #code-welcome');
  // Code-Sitzung öffnen: bleibt ASK Code, der Modus ist der von ASK Code
  await page.click('text=Login-Seite mit Validierung');
  await page.waitForSelector('.msg.tool');
  assert.equal(await page.locator('#view-code').getAttribute('aria-selected'), 'true');
  await page.click('#mode-btn');
  assert.ok((await page.locator('#mode-pop .mode-name').allInnerTexts()).includes('Alles erlauben'), 'Modi von ASK Code');
  await page.keyboard.press('Escape');
  // Mit Ctrl+K einen normalen Chat öffnen: Früher blieb die Ansicht «ASK Code» und zeigte dessen Modus zum falschen Chat
  await page.keyboard.press('Control+k');
  await page.waitForSelector('#dlg-switcher');
  await page.keyboard.type('budgetpl');
  await page.keyboard.press('Enter');
  await page.waitForSelector('.app:not(.code-view)');
  assert.equal(await page.locator('#view-ask').getAttribute('aria-selected'), 'true');
  assert.equal(await page.locator('#tab-docs').count(), 1, 'Reiter von ASK');
  await page.click('#mode-btn');
  assert.ok(!(await page.locator('#mode-pop .mode-name').allInnerTexts()).includes('Alles erlauben'), 'Modi von ASK');
  await page.keyboard.press('Escape');
  assert.deepEqual((await page.calls('setPrefs')).at(-1), [{ view: 'ask' }], 'gemerkte Ansicht folgt');
  // Zurück über den Tab der Code-Sitzung: wieder ASK Code
  await page.click('.tabs .tab:has-text("Login-Seite")');
  await page.waitForSelector('.app.code-view');
  assert.deepEqual((await page.calls('setPrefs')).at(-1), [{ view: 'code' }]);
  // Der Umschalter beginnt weiterhin einen neuen Chat der anderen Ansicht
  await page.click('#view-ask');
  await page.waitForSelector('.app:not(.code-view)');
  assert.equal(await page.locator('.msg.tool').count(), 0, 'neuer Chat, nicht die Code-Sitzung in der ASK-Ansicht');
  assert.deepEqual(page.errors, []);
});
