// Chats eines geteilten Ordners: Liste aus ASK und eigene Chats der App zusammen (src/renderer/src/lib/sharedFolder.mjs, ENTSCHEIDE E125)
const test = require('node:test');
const assert = require('node:assert');
const path = require('node:path');
const { pathToFileURL } = require('node:url');

const load = () => import(pathToFileURL(path.join(__dirname, '..', 'src', 'renderer', 'src', 'lib', 'sharedFolder.mjs')).href);

const remote = [
  { id: 'r1', title: 'AK Governance', updated: 5000, ownerName: 'Tim Keller' },
  { id: 'r2', title: 'Projektantrag', updated: 3000, ownerName: 'Lea Muster', mine: true },
];

test('eigener Chat, den ASK schon kennt, steht nur einmal da, als Chat der App', async () => {
  const { mergeShared } = await load();
  const local = { folder: 'geteilt/sf2', current: false, chats: [{ id: 'l1', title: 'Projektantrag', updated: 3100, remote: 'r2' }, { id: 'l2', title: 'Noch nicht in ASK', updated: 9000 }] };
  const rows = mergeShared(remote, local, 'Lea Muster');
  assert.deepEqual(rows.map((r) => [r.id, r.local, r.ownerName]), [['l2', true, 'Lea Muster'], ['r1', false, 'Tim Keller'], ['l1', true, 'Lea Muster']]);
});

test('ohne eigene Chats bleibt die Liste aus ASK, neueste zuerst', async () => {
  const { mergeShared } = await load();
  assert.deepEqual(mergeShared([...remote].reverse(), null).map((r) => r.id), ['r1', 'r2']);
  assert.deepEqual(mergeShared([], null), []);
});

test('der offene, noch leere Chat steht als «Neuer Chat» dabei; archivierte fehlen', async () => {
  const { mergeShared } = await load();
  const local = { folder: 'geteilt/sf2', current: true, chats: [{ id: 'l1', title: 'Alt', updated: 1, archived: true }] };
  const rows = mergeShared([], local, 'Lea Muster', 'neu1');
  assert.deepEqual(rows.map((r) => [r.id, r.title, r.placeholder]), [['neu1', 'Neuer Chat', true]]);
  // offen und archiviert: bleibt sichtbar
  assert.deepEqual(mergeShared([], local, '', 'l1').map((r) => r.id), ['l1']);
  // anderer Ort offen: kein Platzhalter
  assert.deepEqual(mergeShared([], { ...local, current: false }, '', 'neu1'), []);
});
