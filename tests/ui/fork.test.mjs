// Klicktests für die Funktionen aus der Fork (ENTSCHEIDE E91–E97). Aufruf: npm run test:ui
import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { start, type } from './harness.mjs';

let h;
before(async () => { h = await start(); });
after(async () => { await h?.stop(); });

const until = async (fn, ms = 8000) => {
  const end = Date.now() + ms;
  let last;
  while (Date.now() < end) { last = await fn(); if (last) return last; await new Promise((r) => setTimeout(r, 80)); }
  return last;
};

test('Lernmodus: /lernen zeigt den Balken, × schaltet aus', async () => {
  const page = await h.page();
  await type(page, '/lernen');
  await page.waitForSelector('#learn-bar');
  assert.deepEqual((await page.calls('chatLearn'))[0], [true]);
  await page.click('#learn-off');
  await page.waitForSelector('#learn-bar', { state: 'detached' });
  assert.deepEqual(page.errors, []);
});

test('Abgabe-Check: /abgabe sendet die Datei nur lesend', async () => {
  const page = await h.page();
  await type(page, '/abgabe "Meine Arbeit.docx" Zitate');
  const [text, options] = (await until(() => page.calls('chatSend').then((c) => c[0])));
  assert.equal(text, 'Prüfe meine Arbeit @"Meine Arbeit.docx" vor der Abgabe. Achte besonders auf: Zitate');
  assert.deepEqual(options, { check: 'abgabe' });
});

test('/review zeigt eine Karte «Prüfung» mit dem Urteil', async () => {
  const page = await h.page();
  await type(page, '/review Randfälle');
  await page.waitForSelector('.msg.btw .btw-label:text("Prüfung")');
  await page.waitForSelector('.msg.btw:has-text("Urteil")');
  assert.deepEqual((await page.calls('chatReview'))[0], ['Randfälle']);
});

test('Mehrere Fragen in einer Karte: Weiter, Zurück, Überspringen, eine Antwort', async () => {
  const page = await h.page();
  await type(page, 'Bitte mehrere Fragen stellen');
  await page.waitForSelector('.question.multi');
  assert.match(await page.textContent('.question.multi .eyebrow'), /Frage 1 von 3/);
  await page.click('.question.multi button.option:text("Blau")');
  await page.fill('.question.multi .free input', 'Mein Titel');
  await page.click('.question.multi button:text("Zurück")');
  assert.match(await page.textContent('.question.multi .eyebrow'), /Frage 1 von 3/);
  await page.click('.question.multi button.option:text("Blau")');
  await page.fill('.question.multi .free input', 'Mein Titel');
  await page.click('.question.multi button[type=submit]');
  await page.click('.question.multi button:text("Überspringen")');
  await page.waitForSelector('.question.multi', { state: 'detached' });
  await page.waitForSelector('.msg.assistant:has-text("Danke für die Antworten")');
  assert.deepEqual((await page.calls('chatAnswer'))[0], ['mq', '1. Welche Farbe?\n→ Blau\n2. Welcher Titel?\n→ Mein Titel\n3. Mit Fusszeile?\n→ (übersprungen)']);
});

test('Rückfrage vor einer Dateiänderung zeigt + und −, Ablehnen mit Hinweis', async () => {
  const page = await h.page();
  await type(page, 'Bitte Datei schreiben');
  await page.waitForSelector('.approval-diff .diff-view .add');
  assert.match(await page.textContent('.approval-diff .diff-view'), /- <p>alt<\/p>/);
  await page.click('button:text("Ablehnen mit Hinweis …")');
  await page.fill('.msg.approval input', 'Bitte Grossbuchstaben');
  await page.click('button:text("Ablehnen und Hinweis senden")');
  await page.waitForSelector('.msg.approval.done.no');
  assert.deepEqual((await page.calls('chatApprove'))[0], ['pd', 'no:Bitte Grossbuchstaben']);
});

test('Steuern: Enter während der Arbeit geht an ASK, Alt+Enter reiht ein', async () => {
  const page = await h.page();
  await type(page, 'Bitte lange arbeit');
  await until(() => page.evaluate(() => document.querySelector('#send-btn')?.classList.contains('stop')));
  await type(page, 'Nimm Blau statt Grün');
  await page.waitForSelector('.msg.steer:has-text("Nimm Blau statt Grün")');
  assert.deepEqual((await page.calls('chatSteer'))[0], ['Nimm Blau statt Grün']);
  await type(page, 'Danach noch das', { key: 'Alt+Enter' });
  await page.waitForSelector('.queue-chip:has-text("Danach noch das")');
});

test('Frühere Nachricht bearbeiten: «Bearbeiten» unter jeder Eingabe mit ihrer Zeit', async () => {
  const page = await h.page();
  await type(page, 'Zweite Nachricht');
  // Frage und Rückfrage der Vorführung beantworten, dann ist der Auftrag fertig
  await page.click('.question.open button.option:text("Nichts löschen")');
  await page.click('.msg.approval.open button:text-is("Ablehnen")');
  await page.waitForSelector('.msg.assistant:has-text("Erledigt")');
  await until(() => page.evaluate(() => !document.querySelector('#send-btn')?.classList.contains('stop')));
  const users = page.locator('.msg.user');
  await until(async () => (await users.count()) >= 2);
  await users.first().hover();
  await users.first().locator('.user-edit').click();
  const [time] = (await until(() => page.calls('chatRewind').then((c) => c[0])));
  assert.equal(typeof time, 'number', 'frühere Nachricht: mit Zeit');
});

test('Ctrl+K springt zu einem Chat', async () => {
  const page = await h.page();
  await page.keyboard.press('Control+k');
  await page.waitForSelector('#dlg-switcher');
  await page.keyboard.type('budgetpl');
  assert.match(await page.textContent('.sw-item.on'), /Budgetplan 2027/);
  await page.keyboard.press('Enter');
  await page.waitForSelector('#dlg-switcher', { state: 'detached' });
});

test('Archivieren im Menü eines Chats, danach unter «Archiv (1)»', async () => {
  const page = await h.page();
  const row = page.locator('.chat-item:has-text("Budgetplan 2027")');
  await row.hover();
  await row.locator('.cmenu-btn').click();
  await page.click('[role=menuitem]:has-text("Archivieren")');
  await page.waitForSelector('.archive-toggle:has-text("Archiv (1)")');
  assert.equal(await page.locator('.chat-items > .chat-item:has-text("Budgetplan 2027")').count(), 0);
});

test('Papierkorb im Benutzermenü: wiederherstellen', async () => {
  const page = await h.page();
  await page.click('#account-btn');
  await page.click('[role=menuitem]:has-text("Papierkorb")');
  await page.waitForSelector('#dlg-trash .trash-item:has-text("Alter Chat")');
  await page.click('#dlg-trash button:has-text("Wiederherstellen")');
  await page.waitForSelector('#dlg-trash .panel-empty');
  assert.deepEqual((await page.calls('trashRestore'))[0], ['1_alt']);
});

test('Geplante Aufgaben: neue Aufgabe anlegen', async () => {
  const page = await h.page();
  await type(page, '/geplant');
  await page.waitForSelector('#dlg-schedule .trash-item:has-text("Wochenplan")');
  await page.click('#schedule-new');
  await page.fill('#schedule-name', 'Zusammenfassung');
  await page.fill('#schedule-prompt', 'Fass die Woche zusammen');
  await page.selectOption('#schedule-kind', 'intervall');
  await page.fill('#schedule-minutes', '30');
  await page.click('#schedule-save');
  await page.waitForSelector('#dlg-schedule .trash-item:has-text("Zusammenfassung")');
  const [task] = (await page.calls('scheduleSave')).at(-1);
  assert.equal(task.art, 'intervall');
  assert.equal(task.minuten, 30);
});

test('/loop zeigt den Balken, × beendet', async () => {
  const page = await h.page();
  await type(page, '/loop 10m Prüfe die Ausgabe');
  await page.waitForSelector('#loop-bar:has-text("Prüfe die Ausgabe")');
  assert.deepEqual((await page.calls('chatLoop'))[0], ['10m', 'Prüfe die Ausgabe']);
  await page.click('#loop-off');
  await page.waitForSelector('#loop-bar', { state: 'detached' });
});

test('Nachsehen von ASK: Karte über dem Eingabefeld, × bricht ab (E120)', async () => {
  const page = await h.page();
  await type(page, 'Pushe und schau später nachsehen, ob die CI grün ist');
  const card = page.locator('.check-bar:has-text("PR 70")');
  await card.waitFor();
  assert.match(await card.innerText(), /Nachsehen um \d{2}:\d{2}/);
  await card.locator('.check-off').click();
  await page.waitForSelector('.check-bar', { state: 'detached' });
  assert.equal((await page.calls('scheduleRemove')).length, 1);
});

test('Dateien eines Auftrags einzeln ansehen und zurücksetzen', async () => {
  const page = await h.page();
  await page.click('.files-toggle');
  const row = page.locator('.changed-file:has-text("auswertung.py")');
  await row.locator('button:text("Änderung ansehen")').click();
  await row.locator('.diff-view .add').waitFor();
  await row.locator('button:has-text("Zurücksetzen")').click();
  assert.deepEqual((await until(() => page.calls('chatRevertFile').then((c) => c[0]))), ['s1', 'auswertung.py']);
});

test('Dateiverwaltung: umbenennen und neuer Ordner', async () => {
  const page = await h.page();
  const row = page.locator('.ex-row:has-text("ausgaben.csv")');
  await row.click({ button: 'right' });
  await page.click('[role=menuitem]:has-text("Umbenennen")');
  await page.fill('.ex-rename', 'kosten.csv');
  await page.press('.ex-rename', 'Enter');
  assert.deepEqual((await until(() => page.calls('renameFile').then((c) => c[0]))), ['ausgaben.csv', 'kosten.csv']);
  await page.click('#new-folder');
  await page.fill('.ex-rename', 'Entwürfe');
  await page.press('.ex-rename', 'Enter');
  assert.deepEqual((await until(() => page.calls('makeFolder').then((c) => c[0]))), ['', 'Entwürfe']);
});

test('Einstellungen: Akzentfarbe, Schrift und Breite wirken sofort', async () => {
  const page = await h.page();
  await page.keyboard.press('Control+,');
  await page.waitForSelector('.dialog');
  await page.click('.settings-nav >> text=Darstellung').catch(() => page.click('text=Darstellung'));
  await page.click('[role=radiogroup][aria-label="Akzentfarbe"] >> text=Violett').catch(() => page.click('button:text("Violett")'));
  assert.equal(await until(() => page.evaluate(() => document.documentElement.dataset.accent)), 'violett');
  await page.click('button:text("Gross")');
  assert.equal(await until(() => page.evaluate(() => document.documentElement.dataset.font === 'gross' && 'gross')), 'gross');
});

test('Skills: Grenze für Skills von ASK abschaltbar, Standard an (E123)', async () => {
  const page = await h.page();
  await page.keyboard.press('Control+,');
  await page.waitForSelector('#dlg-settings');
  await page.click('.settings-nav >> text=Skills');
  const toggle = page.locator('#pref-skill-limit');
  await toggle.waitFor();
  assert.equal(await toggle.getAttribute('aria-checked'), 'true', 'Standard an');
  // unter «Eigene Skills», vor «Mitgeliefert» (nicht hinter den Katalogen)
  const order = await page.evaluate(() => [...document.querySelectorAll('.settings-pane h3, .settings-pane #pref-skill-limit')]
    .map((e) => (e.id ? 'schalter' : e.textContent)).slice(0, 3));
  assert.deepEqual(order, ['Eigene Skills', 'schalter', 'Mitgeliefert']);
  assert.equal(await page.locator('.settings-pane #pref-skill-limit').count(), 1, 'nur einmal');
  await toggle.click();
  assert.deepEqual(await until(() => page.calls('setSettings').then((c) => c.find((a) => 'skillLimit' in a[0])?.[0])), { skillLimit: false });
  assert.equal(await until(() => toggle.getAttribute('aria-checked').then((v) => v === 'false' && v)), 'false');
  // Die Suche findet den Schalter
  await page.fill('.settings-search input', '3000');
  await page.waitForSelector('.settings-pane .s-title:text("Skills von ASK kurz halten")');
  assert.deepEqual(page.errors, []);
});

test('Keine Mods mehr: Profilmenü, Einstellungen und Befehle (E121)', async () => {
  const page = await h.page();
  await page.click('#account-btn');
  await page.waitForSelector('[role=menuitem]:has-text("Skills")');
  assert.equal(await page.locator('[role=menuitem]:has-text("Mods")').count(), 0, 'Profilmenü ohne Mods');
  await page.keyboard.press('Escape');
  await page.keyboard.press('Control+,');
  await page.waitForSelector('#dlg-settings');
  assert.equal(await page.locator('#dlg-settings nav >> text=/^Mods$/').count(), 0, 'kein Bereich Mods');
  await page.keyboard.press('Escape');
  await page.fill('#input', '/mo');
  await page.waitForTimeout(200);
  assert.equal(await page.locator('text=/^\\/mods$/').count(), 0, 'kein Befehl /mods');
  assert.deepEqual(page.errors, []);
});
