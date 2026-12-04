// Klicktests: Übersicht geteilter Ordner und neue Chats darin (ENTSCHEIDE E125), nur mit der neuen Seitenleiste.
// Aufruf: npm run test:ui
import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { start } from './harness.mjs';

let h;
before(async () => { h = await start(); });
after(async () => { await h?.stop(); });

const head = (id) => `.shared-folder[data-shared="${id}"] > .shared-row .shared-head`;
const chev = (id) => `.shared-folder[data-shared="${id}"] > .shared-row .shared-chev`;

test('Gewohnte Leiste: Klick auf den Ordner klappt nur auf, keine Übersicht', async () => {
  const page = await h.page();
  await page.waitForSelector('.chat-group.shared');
  assert.equal(await page.locator('.shared-chev').count(), 0);
  await page.click(head('sf1'));
  await page.waitForSelector('.shared-folder[data-shared="sf2"]');
  assert.equal(await page.locator('[data-shared-folder]').count(), 0);
  assert.equal(await page.locator('.shared-folder.card, .shared-more').count(), 0, 'keine Karten und Farben (E126)');
  assert.equal(await page.$eval('.shared-folder[data-shared="sf1"]', (el) => el.style.getPropertyValue('--pc')), '');
  assert.deepEqual(page.errors, []);
});

test('Neue Seitenleiste: Name öffnet die Übersicht und klappt auf, der Pfeil klappt nur', async () => {
  const page = await h.page('leiste=neu');
  await page.click(head('sf1'));
  await page.waitForSelector('[data-shared-folder="sf1"]');
  assert.equal(await page.locator('.shared-view h1').innerText(), 'Kernteam KI');
  assert.equal(await page.getAttribute(chev('sf1'), 'aria-expanded'), 'true', 'aufgeklappt');
  assert.equal(await page.locator('.shared-row.active').count(), 1);
  assert.deepEqual(await page.locator('[data-shared-folder="sf1"] .sf-row .sf-title').allInnerTexts(), ['APP ASK', 'Governance']);
  assert.equal(await page.locator('#input').isVisible(), false, 'Übersicht statt Chat');
  // Pfeil: nur auf- und zuklappen, die Übersicht bleibt bei «Kernteam KI»
  await page.click(chev('sf3'));
  await page.waitForSelector('.shared-chat[data-chat="sc2"]');
  assert.equal(await page.locator('.shared-view h1').innerText(), 'Kernteam KI');
  await page.click(chev('sf1'));
  await page.waitForSelector('.shared-folder[data-shared="sf3"]', { state: 'detached' });
  assert.equal(await page.locator('[data-shared-folder="sf1"]').count(), 1, 'Übersicht bleibt');
  // Unterordner aus der Übersicht: Leiste klappt mit auf
  await page.click('[data-shared-folder="sf1"] .sf-row:has-text("Governance")');
  await page.waitForSelector('[data-shared-folder="sf3"] .sf-row[data-chat="sc2"]');
  assert.equal(await page.getAttribute(chev('sf1'), 'aria-expanded'), 'true');
  // Ohne Schreibrecht: kein «Neuer Chat», Hinweis
  assert.equal(await page.locator('#shared-new-chat').count(), 0);
  assert.match(await page.innerText('#shared-new-off'), /nur lesen/);
  // Fremder Chat aus der Übersicht: zum Lesen
  await page.click('[data-shared-folder="sf3"] .sf-row[data-chat="sc2"]');
  await page.waitForSelector('[data-shared-chat="sc2"]');
  assert.deepEqual(page.errors, []);
});

test('Neuer Chat im geteilten Ordner: legt an, öffnet ihn und zeigt ihn im Ordner', async () => {
  const page = await h.page('leiste=neu');
  await page.click(head('sf1'));
  await page.click('[data-shared-folder="sf1"] .sf-row:has-text("APP ASK")');
  await page.click('#shared-new-chat');
  await page.waitForSelector('[data-shared-folder]', { state: 'detached' });
  assert.deepEqual((await page.calls('sharedNewChat'))[0], ['sf2']);
  assert.equal(await page.innerText('#folder-name'), 'Geteilt: APP ASK');
  assert.equal(await page.locator('.welcome h1, h1').first().innerText(), 'Neuer Chat in «APP ASK»');
  const row = page.locator('.shared-folder[data-shared="sf2"] .shared-chat.own.placeholder.active');
  await row.waitFor();
  assert.equal(await row.innerText(), 'LM\nNeuer Chat');
  assert.equal(await page.locator('#input').isVisible(), true);
  assert.equal(await page.locator('.chat-group.project .chat-item.active').count(), 0, 'kein Projekt-Chat aktiv');
  assert.deepEqual(page.errors, []);
});

test('Eigene Chats aus der App: einmal im Ordner, öffnen zum Weiterschreiben', async () => {
  const page = await h.page('leiste=neu&geteilt=lokal');
  await page.click(head('sf1'));
  await page.click(head('sf2'));
  await page.waitForSelector('[data-shared-folder="sf2"] .sf-row[data-chat="gl2"]');
  assert.deepEqual(await page.locator('[data-shared-folder="sf2"] .sf-row .sf-title').allInnerTexts(), ['Budget 2027 fürs Kernteam', 'Projektantrag'], '«Projektantrag» nicht doppelt');
  assert.equal(await page.locator('.shared-folder[data-shared="sf2"] .shared-chat').count(), 2);
  await page.click('.shared-folder[data-shared="sf2"] .shared-chat[data-chat="gl2"]');
  await page.waitForSelector('[data-shared-folder]', { state: 'detached' });
  assert.deepEqual((await page.calls('chatOpen')).at(-1).at(-1), 'gl2');
  await page.waitForSelector('.shared-folder[data-shared="sf2"] .shared-chat.own.active[data-chat="gl2"]');
  assert.equal(await page.innerText('#folder-name'), 'Geteilt: APP ASK');
  assert.deepEqual(page.errors, []);
});

test('Ohne «Chats in ASK speichern» kein neuer Chat; Ausschalten der neuen Leiste schliesst die Übersicht', async () => {
  const page = await h.page('leiste=neu&abgleich=aus');
  await page.click(head('sf1'));
  await page.click('[data-shared-folder="sf1"] .sf-row:has-text("APP ASK")');
  await page.waitForSelector('#shared-new-off');
  assert.match(await page.innerText('#shared-new-off'), /Chats in ASK speichern/);
  await page.click('#shared-new-off .link');
  await page.waitForSelector('#pref-chatsync');
  await page.click('.settings-nav >> text=Darstellung');
  await page.click('#pref-sidebar-new');
  await page.keyboard.press('Escape');
  await page.waitForSelector('[data-shared-folder]', { state: 'detached' });
  assert.equal(await page.locator('.shared-chev').count(), 0);
  assert.deepEqual(page.errors, []);
});

test('Farben wie bei Projekten (E126): oberste Ordner als Karte, Farbe per Rechtsklick, auch im Tab', async () => {
  const page = await h.page('leiste=neu&geteilt=lokal');
  await page.waitForSelector('.shared-tree > .shared-folder.card[data-shared="sf1"]');
  const pc = (id) => page.$eval(`.shared-folder[data-shared="${id}"]`, (el) => el.style.getPropertyValue('--pc'));
  assert.match(await pc('sf1'), /^#[0-9A-F]{6}$/);
  await page.click(head('sf1'));
  await page.waitForSelector('.shared-folder[data-shared="sf2"]');
  assert.equal(await page.locator('.shared-folder.card').count(), 1, 'nur oberste Ordner als Karte');
  assert.notEqual(await page.$eval('[data-shared-folder="sf1"] .sf-icon', (el) => el.style.color), '', 'Symbol der Übersicht in der Farbe');
  // Rechtsklick: Farben direkt, die jetzige abgehakt
  const before = await pc('sf2');
  await page.click('.shared-folder[data-shared="sf2"] > .shared-row', { button: 'right' });
  const items = page.locator('[role="menu"] [role="menuitemradio"]');
  assert.equal(await items.count(), 7);
  assert.equal(await page.locator('[role="menu"] [role="menuitemradio"][aria-checked="true"]').count(), 1);
  const target = before === '#F28855' ? 'Grün' : 'Orange';
  const want = target === 'Orange' ? '#F28855' : '#4EB68E';
  await items.filter({ hasText: target }).click();
  await page.waitForFunction(([w]) => document.querySelector('.shared-folder[data-shared="sf2"]').style.getPropertyValue('--pc') === w, [want]);
  assert.deepEqual((await page.calls('sharedMenu')).at(-1), ['sf2']);
  // Eigener Chat im Ordner: Punkt im Tab in derselben Farbe
  await page.click('.shared-folder[data-shared="sf2"] > .shared-row .shared-chev');
  await page.click('.shared-folder[data-shared="sf2"] .shared-chat[data-chat="gl2"]');
  await page.waitForSelector('.tab-open[aria-current="page"]');
  const dot = await page.$eval('.tab-open[aria-current="page"] .swatch', (el) => getComputedStyle(el).backgroundColor);
  const rgb = (hex) => `rgb(${[1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)).join(', ')})`;
  assert.equal(dot, rgb(want));
  // «…» öffnet dasselbe Menü. Die Knöpfe zeigt der Fokus in der Zeile (wie beim Darüberfahren); der bleibt, auch wenn
  // die Leiste zum Klicken rollt oder die Zeile sich noch verschiebt (in CI mit anderer Schrift ist die Leiste länger).
  await page.waitForSelector('.shared-folder[data-shared="sf2"] .shared-chat.own.active[data-chat="gl2"]');
  await page.waitForSelector('.shared-tree .chat-empty:has-text("Lädt")', { state: 'detached' });
  await page.focus('.shared-folder[data-shared="sf3"] > .shared-row .shared-head');
  await page.click('.shared-folder[data-shared="sf3"] > .shared-row .shared-more');
  await page.waitForSelector('[role="menu"] [role="menuitemradio"]');
  assert.deepEqual((await page.calls('sharedMenu')).at(-1), ['sf3']);
  await page.keyboard.press('Escape');
  assert.deepEqual(page.errors, []);
});
