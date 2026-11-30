// Klicktests: Kontext am Ring und Kontext der Subagents (ENTSCHEIDE E110). Aufruf: npm run test:ui
import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { start, type } from './harness.mjs';

let h;
before(async () => { h = await start(); });
after(async () => { await h?.stop(); });

test('Klick auf den Ring: wofür der Kontext verwendet wird, Zusammenfassen', async () => {
  const page = await h.page();
  await page.click('#ctx');
  await page.waitForSelector('#ctx-pop .ctx-rows li');
  const labels = await page.locator('#ctx-pop .ctx-rows .lbl').allInnerTexts();
  assert.deepEqual(labels, ['Nachrichten', 'Werkzeuge', 'Systemprompt', 'Skills', 'Gedächtnis', 'Projekt und Anweisungen', 'Reserve zum Zusammenfassen', 'Frei']);
  assert.match(await page.locator('#ctx-pop .ctx-sum').innerText(), /16 % genutzt[\s\S]*20.700 \/ 131.072/);
  assert.equal(await page.locator('#ctx-pop .ctx-bar > span').count(), 7, 'ein Stück pro Teil und die Reserve');
  await page.click('#ctx-compact');
  await page.waitForSelector('#ctx-pop .ctx-msg');
  await page.keyboard.press('Escape');
  await page.waitForSelector('#ctx-pop', { state: 'detached' });
  assert.deepEqual(page.errors, []);
});

test('Subagents zeigen ihren Kontext und ob sie gekürzt haben', async () => {
  const page = await h.page('ansicht=code');
  await page.click('text=Login-Seite mit Validierung');
  await page.waitForSelector('.msg.tool');
  await type(page, 'Bau einen sicheren Login mit Orchestrator');
  await page.waitForSelector('.agent-card[data-id="sb2"] .agent-ctx:has-text("komprimiert")', { timeout: 20000 });
  assert.match(await page.locator('.agent-card[data-id="sb2"] .agent-meta').innerText(), /Kontext \d+ %/);
  assert.deepEqual(page.errors, []);
});
