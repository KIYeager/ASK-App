// Ctrl+K: unscharfe Suche über Chats und Projekte (src/renderer/src/lib/switcher.mjs)
const test = require('node:test');
const assert = require('node:assert');
const path = require('node:path');
const { pathToFileURL } = require('node:url');

const load = () => import(pathToFileURL(path.join(__dirname, '..', 'src', 'renderer', 'src', 'lib', 'switcher.mjs')).href);

const groups = [
  { folder: 'F', name: 'Chats', free: true, chats: [{ id: 'a', title: 'Rezept für Brot', updated: 3 }] },
  { folder: 'P', name: 'Maturaarbeit', chats: [{ id: 'b', title: 'Einleitung schreiben', updated: 2 }, { id: 'c', title: 'Alte Gliederung', updated: 9, archived: true }] },
];

test('Unscharf, Wortanfang zuerst, Umlaute egal', async () => {
  const { fuzzyScore } = await load();
  assert.ok(fuzzyScore('einl', 'Einleitung schreiben') > fuzzyScore('einl', 'Die Einleitung'));
  assert.ok(fuzzyScore('fur', 'Rezept für Brot') > 0);
  assert.equal(fuzzyScore('xyz', 'Rezept'), -1);
  assert.ok(fuzzyScore('rzpt', 'Rezept') > 0);
});

test('Ohne Suche die letzten Chats ohne Archiv, mit Suche auch Projekte und Archiv', async () => {
  const { switcherItems } = await load();
  assert.deepEqual(switcherItems(groups, '').map((i) => i.id), ['a', 'b']);
  const hits = switcherItems(groups, 'matura');
  assert.equal(hits[0].kind, 'project');
  assert.ok(switcherItems(groups, 'gliederung').some((i) => i.id === 'c' && i.archived));
});
