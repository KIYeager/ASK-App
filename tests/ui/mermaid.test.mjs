// Klicktests: Mermaid-Diagramme in Antworten wie in Open WebUI (ENTSCHEIDE E117). Aufruf: npm run test:ui
import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { start, type } from './harness.mjs';

let h;
before(async () => { h = await start(); });
after(async () => { await h?.stop(); });

test('```mermaid wird als Diagramm gezeichnet, «Code» zeigt den Text', async () => {
  const page = await h.page('frei=1');
  await type(page, 'Zeichne ein Diagramm vom Login');
  await page.waitForSelector('.mermaid-block.drawn .mermaid-view svg', { timeout: 20000 });
  const labels = await page.locator('.mermaid-view svg').textContent();
  for (const t of ['Login-Seite', 'Passwort richtig?', 'Startseite', 'Fehlermeldung']) assert.ok(labels.includes(t), `${t} in ${labels}`);
  assert.equal(await page.locator('.mermaid-block pre').isVisible(), false, 'Code versteckt, solange das Diagramm da ist');
  await page.click('.mermaid-toggle');
  assert.equal(await page.locator('.mermaid-block pre').isVisible(), true);
  assert.equal(await page.locator('.mermaid-view').isVisible(), false);
  assert.equal(await page.locator('.mermaid-toggle').innerText(), 'Diagramm');
  await page.click('.mermaid-toggle');
  assert.equal(await page.locator('.mermaid-view svg').isVisible(), true);
  // Kopieren gibt den Mermaid-Code, nicht das Bild
  await page.click('.mermaid-block .copy');
  assert.deepEqual(page.errors, []);
});

test('Fehlerhaftes Diagramm: Code bleibt sichtbar, mit kurzer Meldung', async () => {
  const page = await h.page('frei=1');
  await type(page, 'Ein kaputtes Diagramm bitte');
  await page.waitForSelector('.mermaid-view.mermaid-error', { timeout: 20000 });
  assert.match(await page.locator('.mermaid-view.mermaid-error').innerText(), /lässt sich nicht zeichnen/);
  assert.equal(await page.locator('.mermaid-block pre').isVisible(), true);
  assert.equal(await page.locator('.mermaid-toggle').isVisible(), false);
  assert.deepEqual(page.errors, []);
});
