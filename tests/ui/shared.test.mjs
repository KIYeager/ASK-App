// Klicktests: geteilte Ordner von ASK in der linken Leiste (ENTSCHEIDE E118). Aufruf: npm run test:ui
import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { start } from './harness.mjs';

let h;
before(async () => { h = await start(); });
after(async () => { await h?.stop(); });

test('«Geteilt»: Ordner aufklappen, Chat lesen, im Browser öffnen', async () => {
  const page = await h.page();
  await page.evaluate(() => { try { localStorage.removeItem('ask.geteiltOffen'); } catch { /* egal */ } });
  await page.waitForSelector('.chat-group.shared');
  assert.deepEqual(await page.locator('.shared-tree > .shared-folder > .shared-row .shared-head .ctitle').allInnerTexts(), ['Kernteam KI'], 'nur oberste Ebene');
  await page.click('.shared-folder[data-shared="sf1"] > .shared-row .shared-head');
  assert.deepEqual(await page.locator('.shared-folder[data-shared="sf1"] .shared-folder > .shared-row .shared-head .ctitle').allInnerTexts(), ['APP ASK', 'Governance']);
  await page.click('.shared-folder[data-shared="sf3"] > .shared-row .shared-head');
  await page.waitForSelector('.shared-chat[data-chat="sc2"]');
  assert.match(await page.locator('.shared-chat[data-chat="sc2"]').innerText(), /TK\s*AK Governance\s*4 Min\./);
  await page.click('.shared-chat[data-chat="sc2"]');
  await page.waitForSelector('.shared-view .shared-msg.assistant .mermaid-block.drawn svg', { timeout: 20000 });
  assert.equal(await page.locator('.shared-view h1').innerText(), 'AK Governance');
  assert.match(await page.locator('.shared-where').innerText(), /Governance · von Tim Keller/);
  assert.equal(await page.locator('#input').isVisible(), false, 'nur lesen: keine Eingabe');
  assert.equal(await page.locator('.shared-chat.active').count(), 1);
  assert.equal(await page.locator('.chat-groups .chat-item.active:not(.shared-chat)').count(), 0, 'kein eigener Chat aktiv');
  assert.equal(await page.locator('#shared-open-ask').innerText(), 'Im Browser öffnen', 'fremder Chat, nur lesen');
  await page.click('#shared-open-ask');
  // Offener Ordner bleibt offen (Fenster merkt es sich)
  assert.deepEqual(JSON.parse(await page.evaluate(() => localStorage.getItem('ask.geteiltOffen'))).sort(), ['sf1', 'sf3']);
  // Eigener Chat öffnen: Leseansicht weg
  await page.click('.tab-new');
  await page.waitForSelector('.shared-view', { state: 'detached' });
  assert.equal(await page.locator('#input').isVisible(), true);
  assert.deepEqual(page.errors, []);
});

test('Rechte im geteilten Ordner: mit Schreibrecht Ordner anlegen und umbenennen, sonst nur lesen', async () => {
  const page = await h.page();
  await page.evaluate(() => { try { localStorage.setItem('ask.geteiltOffen', '["sf1"]'); } catch { /* egal */ } });
  await page.reload();
  await page.waitForSelector('.shared-folder[data-shared="sf3"]');
  // Governance: nur lesen, kein + und kein Stift
  const gov = page.locator('.shared-folder[data-shared="sf3"] > .shared-row');
  assert.equal(await gov.locator('.shared-new').count(), 0);
  assert.equal(await gov.locator('.shared-readonly').count(), 1);
  assert.match(await gov.locator('.shared-head').getAttribute('title'), /nur lesen/);
  // Kernteam KI: Schreibrecht, + legt einen Unterordner an
  const top = page.locator('.shared-folder[data-shared="sf1"] > .shared-row');
  await top.hover();
  await top.locator('.shared-new').click();
  await page.fill('.shared-head.editing input', 'Protokolle');
  await page.keyboard.press('Enter');
  await page.waitForSelector('.shared-folder[data-shared="sf1"] .shared-head .ctitle:text-is("Protokolle")');
  assert.deepEqual((await page.calls('sharedFolderCreate')).at(-1), ['sf1', 'Protokolle']);
  // Gleicher Name: Meldung, nichts doppelt
  await top.hover();
  await top.locator('.shared-new').click();
  await page.fill('.shared-head.editing input', 'Protokolle');
  await page.keyboard.press('Enter');
  await page.waitForSelector('text=schon einen Ordner mit diesem Namen');
  assert.equal(await page.locator('.shared-folder[data-shared="sf1"] .ctitle:text-is("Protokolle")').count(), 1);
  // Umbenennen mit dem Stift; Escape bricht ab
  const app = page.locator('.shared-folder[data-shared="sf2"] > .shared-row');
  await app.hover();
  await app.locator('.shared-rename').click();
  await page.keyboard.press('Escape');
  assert.equal((await page.calls('sharedFolderRename')).length, 0, 'Escape: nichts geändert');
  await app.hover();
  await app.locator('.shared-rename').click();
  await page.fill('.shared-head.editing input', 'App ASK 2027');
  await page.keyboard.press('Enter');
  await page.waitForSelector('.shared-folder[data-shared="sf2"] .ctitle:text-is("App ASK 2027")');
  assert.deepEqual(page.errors, []);
});
