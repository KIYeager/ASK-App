// Keine Updates aus der App (ENTSCHEIDE E130) in der Attrappe. Aufruf: npm run test:ui
// Neue Versionen kommen über das Unternehmensportal: kein «Nach Updates suchen», kein «Beta», keine Befehle dafür.
import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { start } from './harness.mjs';

let h;
before(async () => { h = await start(); });
after(async () => { await h?.stop(); });

test('Profilmenü: Version mit Hinweis aufs Unternehmensportal, ohne Updates und Beta', async () => {
  const page = await h.page();
  await page.click('#account-btn');
  const menu = await page.locator('.profile-menu').innerText();
  assert.match(menu, /ASK 0\.2\.3/);
  assert.match(menu, /Unternehmensportal/);
  assert.doesNotMatch(menu, /Nach Updates suchen|Beta/i);
  assert.equal(await page.locator('#update-pill, #update-bar').count(), 0);
  assert.deepEqual(page.errors, []);
});

test('Einstellungen → Über ASK: nur Version und Hinweis, keine Schalter für Updates', async () => {
  const page = await h.page();
  await page.keyboard.press('Control+,');
  await page.waitForSelector('.dialog');
  await page.click('.settings-nav >> text=Über ASK');
  const pane = await page.locator('.settings-pane').innerText();
  assert.match(pane, /Version 0\.2\.3/);
  assert.match(pane, /Unternehmensportal/);
  assert.doesNotMatch(pane, /Nach Updates suchen|Beta-Versionen|Automatisch nach Updates/);
  assert.equal(await page.locator('#settings-update, #pref-beta, #pref-auto-update').count(), 0);
  // Die Suche findet die Version auch mit «update»
  await page.fill('.settings-search input', 'update');
  assert.match(await page.locator('.settings-pane').innerText(), /Unternehmensportal/);
  assert.deepEqual(page.errors, []);
});

test('Befehle: kein /update und kein /beta', async () => {
  const page = await h.page();
  await page.fill('#input', '/');
  const cmds = await page.locator('#slash [role="option"]').allInnerTexts();
  assert.ok(cmds.length > 0);
  assert.ok(!cmds.some((c) => c.startsWith('/update') || c.startsWith('/beta')), cmds.join(' | '));
  assert.deepEqual(page.errors, []);
});

test('Hilfe: neue Version über das Unternehmensportal', async () => {
  const page = await h.page();
  await page.keyboard.press('F1');
  await page.waitForSelector('.dialog');
  await page.fill('.dialog input[type=search]', 'update');
  const text = await page.locator('.dialog').innerText();
  assert.match(text, /Wie bekomme ich eine neue Version\?/);
  assert.doesNotMatch(text, /Kann ASK nach Updates suchen|Updates und Beta-Versionen/);
  assert.deepEqual(page.errors, []);
});

test('«Neu in ASK» aus dem Profil und der Hilfe zeigt den Text dieser Version, ohne Link nach GitHub', async () => {
  const page = await h.page();
  await page.click('#account-btn');
  await page.click('.profile-menu >> text=Neu in ASK');
  await page.waitForSelector('#dlg-whatsnew');
  assert.match(await page.locator('#dlg-whatsnew').innerText(), /Neu in ASK 0\.2\.3[\s\S]*Unternehmensportal[\s\S]*Seitenleiste/);
  await page.click('#whatsnew-ok');
  await page.waitForSelector('#dlg-whatsnew', { state: 'detached' });
  await page.keyboard.press('F1');
  await page.click('#dlg-help >> text=Neu in ASK');
  await page.waitForSelector('#dlg-whatsnew');
  await page.click('#whatsnew-ok');
  await page.waitForSelector('#dlg-help'); // zurück zur Hilfe
  assert.deepEqual(await page.calls('openLink'), []);
  assert.deepEqual(page.errors, []);
});
