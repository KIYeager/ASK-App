// Neue Seitenleiste (ENTSCHEIDE E124): Tagesgruppen und kurze Zeit rechts (src/renderer/src/lib/sidebar.mjs)
// Alle Zeiten in Ortszeit, damit die Tests in jeder Zeitzone gleich laufen
const test = require('node:test');
const assert = require('node:assert');
const path = require('node:path');
const { pathToFileURL } = require('node:url');

const load = () => import(pathToFileURL(path.join(__dirname, '..', 'src', 'renderer', 'src', 'lib', 'sidebar.mjs')).href);
const at = (...a) => new Date(...a).getTime();
const NOW = at(2026, 11, 4, 15, 30); // Freitag, 04.12.2026

test('Tagesgruppen: Heute, Gestern, Diese Woche ab Montag, sonst Älter', async () => {
  const { dayGroup } = await load();
  assert.equal(dayGroup(at(2026, 11, 4, 0, 0), NOW), 'Heute');
  assert.equal(dayGroup(at(2026, 11, 4, 18, 0), NOW), 'Heute'); // Uhr eines anderen Geräts geht vor
  assert.equal(dayGroup(at(2026, 11, 3, 23, 59), NOW), 'Gestern');
  assert.equal(dayGroup(at(2026, 11, 1, 12, 0), NOW), 'Diese Woche');
  assert.equal(dayGroup(at(2026, 10, 30, 0, 0), NOW), 'Diese Woche'); // Montag
  assert.equal(dayGroup(at(2026, 10, 29, 23, 59), NOW), 'Älter'); // Sonntag davor
});

test('Am Montag gibt es nur Heute, Gestern (Sonntag) und Älter', async () => {
  const { dayGroup } = await load();
  const monday = at(2026, 10, 30, 10, 0);
  assert.equal(dayGroup(at(2026, 10, 29, 20, 0), monday), 'Gestern');
  assert.equal(dayGroup(at(2026, 10, 28, 20, 0), monday), 'Älter');
});

test('Nach der Umstellung auf Winterzeit zählt der ganze Sonntag zu Gestern', async () => {
  const { dayGroup } = await load();
  // In Mitteleuropa hat der 25.10.2026 25 Stunden; «minus 24 Stunden» würde 00:10 zu Älter schieben
  assert.equal(dayGroup(at(2026, 9, 25, 0, 10), at(2026, 9, 26, 0, 30)), 'Gestern');
});

test('Zeit rechts: Uhrzeit, Wochentag oder Datum', async () => {
  const { sideTime } = await load();
  assert.equal(sideTime(at(2026, 11, 4, 9, 5), NOW), '09:05');
  assert.equal(sideTime(at(2026, 11, 3, 18, 40), NOW), '18:40');
  assert.equal(sideTime(at(2026, 11, 1, 8, 0), NOW), 'Di');
  assert.equal(sideTime(at(2026, 10, 30, 8, 0), NOW), 'Mo');
  assert.equal(sideTime(at(2026, 10, 20, 8, 0), NOW), '20.11.');
  assert.equal(sideTime(at(2025, 11, 24, 8, 0), NOW), '24.12.25');
  assert.equal(sideTime(undefined, NOW), '');
  assert.equal(sideTime(NaN, NOW), '');
});

test('Gruppen in fester Reihenfolge, ohne leere, Reihenfolge innerhalb bleibt', async () => {
  const { dayGroups } = await load();
  const chats = [
    { id: 'a', updated: at(2026, 11, 4, 14, 0) },
    { id: 'b', updated: at(2026, 9, 1, 9, 0) },
    { id: 'c', updated: at(2026, 11, 4, 8, 0) },
    { id: 'd', updated: at(2026, 11, 2, 9, 0) },
  ];
  assert.deepEqual(dayGroups(chats, NOW).map((g) => [g.label, g.chats.map((c) => c.id)]),
    [['Heute', ['a', 'c']], ['Diese Woche', ['d']], ['Älter', ['b']]]);
  assert.deepEqual(dayGroups([], NOW), []);
});
