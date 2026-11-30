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
  // Befehle: kein Lernmodus und kein Abgabe-Check in ASK Code
  await page.fill('#input', '/');
  const cmds = await page.locator('#slash [role="option"]').allInnerTexts();
  assert.ok(!cmds.some((c) => c.startsWith('/lernen') || c.startsWith('/abgabe')), cmds.join(' | '));
});

test('Orchestrator in ASK Code: Workflow mit Rollen, Absprache Security ↔ Worker, Verlauf', async () => {
  const page = await h.page('ansicht=code');
  await page.click('text=Login-Seite mit Validierung');
  await page.waitForSelector('.msg.tool');
  await type(page, 'Bau einen sicheren Login mit Orchestrator');
  await page.waitForSelector('#tab-agents[aria-selected="true"]', { timeout: 8000 });
  await page.waitForSelector('.workflow .wf-orch.live');
  // Während der Absprache: der Worker bessert nach den Befunden von Security nach
  await page.waitForSelector('.wf-link.s-live:has-text("bessert nach: Befunde von Security")', { timeout: 30000 });
  await page.waitForSelector('.wf-link.s-ok:has-text("abgesprochen nach 2 Runden")', { timeout: 30000 });
  await page.waitForSelector('.wf-orch:not(.live)', { timeout: 30000 });
  const roles = await page.locator('.wf-node .wf-role').allInnerTexts();
  assert.deepEqual(roles.map((r) => r.trim()), ['Explorer', 'Worker', 'Security', 'Reviewer', 'Tester']);
  assert.match(await page.locator('.wf-log').innerText(), /Security → «Login»: Befunde, bitte beheben/);
  // Klick auf einen Knoten öffnet die Karte
  await page.click('.wf-node.checker:has-text("Login prüfen")');
  // Klick auf den Prüfer öffnet seine letzte Runde
  await page.waitForSelector('.agent-card.open[data-id="sb3~r2"] .agent-report');
  assert.match(await page.locator('.agent-card[data-id="sb3~r2"]').innerText(), /prüft «Login» · ok/);
  assert.match(await page.locator('.agent-card[data-id="sb3"]').innerText(), /prüft «Login» · Befunde/);
  assert.deepEqual(page.errors, []);
});
