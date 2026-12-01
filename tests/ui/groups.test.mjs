// Klicktests für Gruppen (ENTSCHEIDE E109) in der Attrappe. Aufruf: npm run test:ui
import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { start } from './harness.mjs';

let h;
before(async () => { h = await start(); });
after(async () => { await h?.stop(); });

test('Gruppen links, Gruppenchat mit Nachrichten, Dokument rechts, @ASK antwortet allen', async () => {
  const page = await h.page();
  await page.waitForSelector('.team-item');
  assert.deepEqual(await page.locator('.team-item .ctitle').allInnerTexts(), ['Projektgruppe 293', 'Lerngruppe Mathe']);
  assert.equal(await page.locator('.team-item:has-text("Projektgruppe 293") .team-unread').innerText(), '2');
  await page.click('.team-item:has-text("Projektgruppe 293")');
  await page.waitForSelector('.group-view .group-msg');
  assert.deepEqual((await page.calls('groupsOpen'))[0], ['g1']);
  assert.equal(await page.locator('.team-item.active .team-unread').count(), 0, 'gelesen');
  assert.match(await page.locator('.group-msg.ask .group-bubble').first().innerText(), /^Erledigt/, 'ASK ohne «🤖 ASK:»');
  assert.equal(await page.locator('.group-msg.ask .group-who').first().innerText(), 'ASK');
  // Das gemeinsame Dokument ist rechts im Reiter «Docs» offen
  await page.waitForSelector('#tab-docs[aria-selected="true"]');
  assert.match(await page.locator('.docs-pane, .right-panel').first().innerText(), /Projektplan Modul 293/);
  // Senden mit @ASK: «ASK arbeitet …», dann die Antwort
  await page.fill('#group-input', '@ASK ergänze die Präsentation');
  await page.keyboard.press('Enter');
  await page.waitForSelector('.group-msg.pending');
  assert.deepEqual((await page.calls('groupsSend')).at(-1), ['g1', '@ASK ergänze die Präsentation']);
  assert.equal(await page.locator('.group-msg.mine').last().innerText().then((t) => t.includes('@ASK ergänze die Präsentation')), true);
  await page.waitForSelector('.group-msg.pending', { state: 'detached', timeout: 8000 });
  assert.match(await page.locator('.group-msg.ask .group-bubble').last().innerText(), /Dokument angeschaut/);
  // Modell für ASK in dieser Gruppe (E111)
  assert.equal(await page.locator('#group-model').inputValue(), '', 'Standard: wie in der App');
  const model = await page.locator('#group-model option').nth(1).getAttribute('value');
  await page.selectOption('#group-model', model);
  assert.deepEqual((await page.calls('groupsSetModel')).at(-1), ['g1', model]);
  // Ein normaler Chat schliesst die Gruppe
  await page.click('.chat-item:has-text("Ausgaben auswerten")');
  await page.waitForSelector('.group-view', { state: 'detached' });
  assert.deepEqual(page.errors, []);
});

test('Neue Gruppe mit Personensuche, Mitglieder einladen', async () => {
  const page = await h.page();
  await page.waitForSelector('#team-new');
  const warnings = [];
  page.on('console', (m) => { if (m.type() === 'error') warnings.push(m.text()); });
  await page.click('#team-new');
  // Ein Buchstabe in der Suche: früher eine Endlosschleife beim Rendern (E111)
  await page.fill('#people-search', 'T');
  await page.waitForTimeout(400);
  assert.deepEqual(warnings.filter((w) => /Maximum update depth/.test(w)), []);
  await page.fill('#group-name', 'Abschlussprojekt');
  await page.fill('#people-search', 'Ti');
  await page.click('.people-hits button:has-text("Tim Keller")');
  await page.fill('#people-search', 'sa');
  await page.click('.people-hits button:has-text("Sara Rossi")');
  assert.deepEqual(await page.locator('.people-chips .chip').allInnerTexts(), ['Tim Keller ×', 'Sara Rossi ×']);
  await page.click('#group-create');
  await page.waitForSelector('.group-view h1:text("Abschlussprojekt")');
  assert.deepEqual((await page.calls('groupsCreate'))[0], ['Abschlussprojekt', ['u-tim', 'u-sara']]);
  assert.match(await page.locator('.group-msg.doc').innerText(), /Gemeinsames Dokument/);
  assert.equal(await page.locator('.team-item .ctitle').first().innerText(), 'Abschlussprojekt');
  // Mitglieder: Liste und einladen
  await page.click('#group-members');
  await page.waitForSelector('.group-members li');
  assert.match(await page.locator('.group-members').innerText(), /Tim Keller[\s\S]*Sara Rossi/);
  await page.fill('#people-search', 'no');
  await page.click('.people-hits button:has-text("Noah Frei")');
  await page.click('#group-add');
  await page.waitForFunction(() => document.querySelector('.group-members')?.textContent.includes('Noah Frei'));
  assert.equal((await page.calls('groupsAdd'))[0][1][0], 'u-noah');
  assert.deepEqual(page.errors, []);
});

test('Jede Gruppe hat ihren eigenen Entwurf; ein anderes Projekt schliesst die Gruppe', async () => {
  const page = await h.page();
  await page.waitForSelector('.team-item');
  await page.click('.team-item:has-text("Projektgruppe 293")');
  await page.waitForSelector('.group-view[data-group="g1"] .group-msg');
  await page.fill('#group-input', 'Nur für die Projektgruppe');
  // Andere Gruppe: Der Entwurf wandert nicht mit (früher ging er mit Enter an die falsche Gruppe)
  await page.click('.team-item:has-text("Lerngruppe Mathe")');
  await page.waitForSelector('.group-view[data-group="g2"]');
  assert.equal(await page.locator('#group-input').inputValue(), '');
  await page.keyboard.press('Enter');
  assert.equal((await page.calls('groupsSend')).length, 0, 'nichts an die falsche Gruppe gesendet');
  // Über Ctrl+K in ein Projekt: Die Gruppe liegt nicht weiter über dem Chat
  await page.keyboard.press('Control+k');
  await page.waitForSelector('#dlg-switcher');
  await page.keyboard.type('budgetpl');
  await page.keyboard.press('Enter');
  await page.waitForSelector('.group-view', { state: 'detached' });
  await page.waitForSelector('#input');
  assert.deepEqual(page.errors, []);
});
