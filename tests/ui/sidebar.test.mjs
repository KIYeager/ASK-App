// Klicktests für die neue Seitenleiste und «Tabs zeigen» (ENTSCHEIDE E124). Aufruf: npm run test:ui
import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { start } from './harness.mjs';

let h;
before(async () => { h = await start(); });
after(async () => { await h?.stop(); });

const until = async (fn, ms = 8000) => {
  const end = Date.now() + ms;
  let last;
  while (Date.now() < end) { last = await fn(); if (last) return last; await new Promise((r) => setTimeout(r, 80)); }
  return last;
};
const prefCall = (page, key) => until(() => page.calls('setPrefs').then((c) => c.find((a) => key in a[0])?.[0]));

test('Darstellung: neue Seitenleiste Standard aus, Tabs Standard an, beide wirken sofort', async () => {
  const page = await h.page();
  await page.keyboard.press('Control+,');
  await page.waitForSelector('#dlg-settings');
  await page.click('.settings-nav >> text=Darstellung');
  const side = page.locator('#pref-sidebar-new');
  const tabs = page.locator('#pref-tabs');
  assert.equal(await side.getAttribute('aria-checked'), 'false');
  assert.equal(await tabs.getAttribute('aria-checked'), 'true');
  assert.equal(await page.locator('#chatbar.modern').count(), 0);
  assert.equal(await page.locator('.topbar .tabs').count(), 1);

  await side.click();
  assert.deepEqual(await prefCall(page, 'sidebarNew'), { sidebarNew: true });
  await page.waitForSelector('#chatbar.modern');
  await tabs.click();
  assert.deepEqual(await prefCall(page, 'tabs'), { tabs: false });
  await page.waitForSelector('.topbar .tabs', { state: 'detached' });

  await page.fill('.settings-search input', 'tabs');
  await page.waitForSelector('.settings-pane .s-title:text("Tabs zeigen")');
  assert.deepEqual(page.errors, []);
});

test('Neue Seitenleiste: Tage mit Zeit, Projektkarten, nur das aktuelle offen, Angeheftet oben', async () => {
  const page = await h.page('leiste=neu');
  await page.waitForSelector('#chatbar.modern');
  assert.equal(await page.locator('.chat-group.free .day-label').first().textContent(), 'Heute');
  assert.match(await page.locator('.chat-group.free .stime').first().textContent(), /^\d\d:\d\d$/);

  // Reihenfolge: Chats, Projekte, Gruppen, Geteilt
  const order = await page.evaluate(() => [...document.querySelectorAll('#chat-groups > *')].map((e) => e.className.split(' ').slice(0, 2).join(' ')));
  assert.deepEqual(order, ['chat-group free', 'projects-block', 'chat-group teams', 'chat-group shared']);

  const card = (name) => page.locator('.chat-group.project', { hasText: name });
  assert.doesNotMatch(await card('Haushaltsbudget').getAttribute('class'), /collapsed/, 'aktuelles Projekt offen');
  assert.match(await card('Modul 293').getAttribute('class'), /collapsed/, 'andere zu');
  assert.equal(await card('Modul 293').locator('.pcount').textContent(), '2');

  // Aufklappen, anheften: Der Chat steht oben unter «Angeheftet» und nicht mehr im Projekt
  await card('Modul 293').locator('.group-toggle').click();
  const row = card('Modul 293').locator('.chat-item', { hasText: 'Startseite in HTML' });
  await row.click({ button: 'right' });
  await page.getByRole('menuitem', { name: /Anheften/ }).first().click();
  const pinned = page.locator('.chat-group.pinned .chat-item', { hasText: 'Startseite in HTML' });
  await pinned.waitFor();
  assert.equal(await pinned.locator('.swatch').count(), 1, 'Farbe des Projekts');
  await row.waitFor({ state: 'detached' });
  assert.equal(await page.evaluate(() => document.querySelector('#chat-groups > *').className), 'chat-group pinned');

  // «Projekte» lässt sich ganz zuklappen
  await page.click('.projects-block .label-toggle');
  await page.waitForSelector('.projects-list', { state: 'detached' });
  assert.deepEqual(page.errors, []);
});

test('Neue Seitenleiste ohne Kanäle: eine Zeile «Kanal erstellen»', async () => {
  const page = await h.page('leiste=neu&erst=1');
  await page.waitForSelector('#team-new-row');
  assert.equal((await page.textContent('#team-new-row')).trim(), 'Kanal erstellen');
  assert.deepEqual(page.errors, []);
});

test('Tabs aus: keine Leiste, Ctrl+Tab und Ctrl+N wirken weiter', async () => {
  const page = await h.page('tabs=aus');
  assert.equal(await page.locator('.topbar .tabs').count(), 0);
  const active = () => page.evaluate(() => document.querySelector('#chatbar .chat-item.active')?.textContent || '');
  await page.click('#chatbar .chat-item:has-text("Budgetplan 2027")');
  assert.match(await until(() => active().then((t) => t.includes('Budgetplan') && t)), /Budgetplan/);
  await page.keyboard.press('Control+Tab');
  assert.match(await until(() => active().then((t) => t.includes('Ausgaben') && t)), /Ausgaben auswerten/, 'zurück zum ersten Tab');
  await page.keyboard.press('Control+n');
  await page.waitForSelector('#chatbar .chat-item.active.placeholder');
  assert.equal(await page.locator('.topbar .tabs').count(), 0);
  assert.deepEqual(page.errors, []);
});
