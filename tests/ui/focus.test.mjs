// Sofort tippen nach dem Start (ENTSCHEIDE E115, E128) in der Attrappe. Aufruf: npm run test:ui
// Den Tastaturfokus der Webansicht unter Windows prüft das nicht (Prüfliste Tauri); hier: Eingabefeld gewählt und die
// Hülle um den Fokus gebeten, Fokus zurück ins Eingabefeld, wenn das Fenster wieder nach vorne kommt.
import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { start } from './harness.mjs';

let h;
before(async () => { h = await start(); });
after(async () => { await h?.stop(); });

test('Nach dem Start: Eingabefeld gewählt, Hülle um den Tastaturfokus gebeten, Tippen geht ins Feld', async () => {
  const page = await h.page();
  await page.waitForFunction(() => document.activeElement?.id === 'input');
  await page.waitForFunction(() => window.__mockCalls.some((c) => c.name === 'winFocusUi'));
  await page.keyboard.type('Hallo');
  assert.equal(await page.inputValue('#input'), 'Hallo');
  assert.deepEqual(page.errors, []);
});

test('Fenster kommt nach vorne, nichts gewählt: Fokus ins Eingabefeld, sonst bleibt er, wo er ist', async () => {
  const page = await h.page();
  await page.waitForFunction(() => document.activeElement?.id === 'input');
  await page.evaluate(() => { document.activeElement.blur(); window.dispatchEvent(new Event('focus')); });
  assert.equal(await page.evaluate(() => document.activeElement?.id), 'input');
  // Ein anderes Feld behält den Fokus
  await page.evaluate(() => {
    const other = document.createElement('input');
    other.id = 'anderes-feld';
    document.body.append(other);
    other.focus();
    window.dispatchEvent(new Event('focus'));
  });
  assert.equal(await page.evaluate(() => document.activeElement?.id), 'anderes-feld');
  assert.deepEqual(page.errors, []);
});
