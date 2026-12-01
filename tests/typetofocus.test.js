const test = require('node:test');
const assert = require('node:assert');
const path = require('node:path');
const { pathToFileURL } = require('node:url');

const load = () => import(pathToFileURL(path.join(__dirname, '..', 'src', 'renderer', 'src', 'lib', 'typeToFocus.mjs')).href);

test('Lostippen: Buchstaben ins Eingabefeld, ausser in Textfeldern, bei Kürzeln und offenen Dialogen (E115)', async () => {
  const { typeToFocus, isTextField } = await load();
  const body = { tagName: 'BODY' };
  const key = (k, extra = {}) => ({ key: k, ctrlKey: false, metaKey: false, altKey: false, shiftKey: false, ...extra });
  // Nach Scrollen (nichts gewählt) und nach einem Klick auf einen Knopf: ins Eingabefeld
  assert.strictEqual(typeToFocus(key('h'), body, body, false), 'type');
  assert.strictEqual(typeToFocus(key('H', { shiftKey: true }), { tagName: 'BUTTON' }, body, false), 'type');
  assert.strictEqual(typeToFocus(key('ä'), { tagName: 'A' }, body, false), 'type');
  assert.strictEqual(typeToFocus(key('/'), body, body, false), 'type');
  // Textfelder behalten ihre Eingabe
  for (const el of [{ tagName: 'INPUT', type: 'search' }, { tagName: 'INPUT' }, { tagName: 'TEXTAREA' }, { tagName: 'SELECT' }, { tagName: 'DIV', isContentEditable: true }]) {
    assert.strictEqual(typeToFocus(key('a'), el, body, false), null, JSON.stringify(el));
  }
  assert.strictEqual(typeToFocus(key('a'), { tagName: 'INPUT', type: 'checkbox' }, body, false), 'type', 'Checkbox ist kein Textfeld');
  // Kürzel, Leertaste, Sondertasten, offene Dialoge
  assert.strictEqual(typeToFocus(key('c', { ctrlKey: true }), body, body, false), null);
  assert.strictEqual(typeToFocus(key('k', { altKey: true }), body, body, false), null);
  assert.strictEqual(typeToFocus(key(' '), body, body, false), null);
  for (const k of ['Enter', 'ArrowDown', 'Escape', 'F1', 'Dead', 'Backspace']) assert.strictEqual(typeToFocus(key(k), body, body, false), null, k);
  assert.strictEqual(typeToFocus(key('a'), body, body, true), null, 'Dialog offen');
  assert.strictEqual(typeToFocus({ ...key('a'), defaultPrevented: true }, body, body, false), null);
  // Tab nur, wenn nichts gewählt ist; Shift+Tab und Tab auf einem Knopf bleiben normal
  assert.strictEqual(typeToFocus(key('Tab'), body, body, false), 'tab');
  assert.strictEqual(typeToFocus(key('Tab'), null, body, false), 'tab');
  assert.strictEqual(typeToFocus(key('Tab'), { tagName: 'BUTTON' }, body, false), null);
  assert.strictEqual(typeToFocus(key('Tab', { shiftKey: true }), body, body, false), null);
  assert.strictEqual(isTextField(null), false);
});
