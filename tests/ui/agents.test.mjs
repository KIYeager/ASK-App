// Klicktests der Ansicht «Agents» (ENTSCHEIDE E100): ein aufgeteilter Auftrag in der Attrappe. Aufruf: npm run test:ui
import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { start, type } from './harness.mjs';

let h;
before(async () => { h = await start(); });
after(async () => { await h?.stop(); });

test('Aufgeteilter Auftrag: Reiter «Agents» geht auf, Karten, Aufgaben, Phase, Klick zeigt Schritte und Bericht', async () => {
  const page = await h.page();
  await type(page, 'Untersuche die Webseite: Startseite, Kontaktformular und Galerie');
  await page.waitForSelector('#tab-agents[aria-selected="true"]', { timeout: 8000 });
  await page.waitForSelector('.agent-card[data-agent="1"] .agent-status.s-arbeitet');
  assert.equal(await page.locator('.agent-card').count(), 3);
  assert.match(await page.locator('.agent-card[data-agent="3"]').innerText(), /wartet/);
  assert.match(await page.locator('.agents-tasks').innerText(), /Startseite\s+Agent 1/);
  await page.waitForSelector('.agents-phase .phase.p-fertig', { timeout: 20000 });
  assert.match(await page.locator('.agents-tasks').innerText(), /Zusammenführen und prüfen\s+Haupt-Agent/);
  await page.click('.agent-card[data-agent="3"] .agent-head');
  await page.waitForSelector('.agent-card[data-agent="3"] .agent-steps li');
  assert.equal(await page.locator('.agent-card[data-agent="3"] .agent-steps li').count(), 4);
  assert.match(await page.locator('.agent-card[data-agent="3"] .agent-report').innerText(), /## Geänderte Dateien\nkeine/);
  // Im Chat steht jeder Subagent als eigene Zeile
  assert.ok(await page.locator('text=Teilaufgabe').count() >= 1);
  assert.deepEqual(page.errors, []);
});

test('Selbst gewählter Reiter bleibt: der Reiter «Agents» drängt sich nicht vor', async () => {
  const page = await h.page();
  await page.click('.rt button:has-text("Dateien")');
  await type(page, 'Untersuche die Webseite und teil es auf');
  await page.waitForSelector('#tab-agents');
  assert.equal(await page.locator('#tab-agents').getAttribute('aria-selected'), 'false');
  await page.click('#tab-agents');
  await page.waitForSelector('.agent-card');
  assert.deepEqual(page.errors, []);
});

test('Einstellungen «Subagents gleichzeitig» und «Aufteilen in ASK Code»', async () => {
  const page = await h.page();
  await type(page, '/einstellungen');
  await page.click('text=Modelle');
  await page.selectOption('#subagents-parallel', '1');
  const calls = await page.calls('setSettings');
  assert.ok(calls.some((c) => c[0]?.subagents === 1), JSON.stringify(calls));
  // Orchestrator in ASK Code (E105)
  assert.equal(await page.locator('#code-subagents').inputValue(), 'oft', 'Standard: so oft wie möglich');
  await page.selectOption('#code-subagents', 'gross');
  assert.deepEqual((await page.calls('setSettings')).pop(), [{ codeSubagents: 'gross' }]);
});

test('Umsetzen: Dateien pro Agent, Korrektur sichtbar, Rückgängig für den ganzen Auftrag (E101)', async () => {
  const page = await h.page();
  await type(page, 'Bau mir eine Webseite mit Startseite, Kontaktformular und Galerie');
  await page.waitForSelector('.agent-card[data-agent="4"]', { timeout: 20000 });
  assert.match(await page.locator('.agent-card[data-agent="4"] .agent-name').innerText(), /Korrektur 1/);
  assert.match(await page.locator('.agent-card[data-agent="2"] .agent-status').innerText(), /zurückgewiesen/);
  await page.waitForSelector('.agents-phase .phase.p-fertig', { timeout: 20000 });
  await page.click('.agent-card[data-agent="3"] .agent-head');
  assert.match(await page.locator('.agent-card[data-agent="3"] .agent-files').innerText(), /galerie\.html, scripts\/galerie\.js, bilder\/\*/);
  assert.match(await page.locator('.agent-card[data-agent="3"] .agent-report').innerText(), /## Geänderte Dateien\n- galerie\.html\n- scripts\/galerie\.js/);
  // Ein Rückgängig für den ganzen Auftrag (inklusive Subagents)
  await page.waitForSelector('text=Rückgängig');
  assert.deepEqual(page.errors, []);
});
