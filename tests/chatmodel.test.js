// Datenmodell der Chat-Anzeige (src/renderer/src/lib/chatModel.mjs)
const test = require('node:test');
const assert = require('node:assert');
const path = require('node:path');
const { pathToFileURL } = require('node:url');

const load = () => import(pathToFileURL(path.join(__dirname, '..', 'src', 'renderer', 'src', 'lib', 'chatModel.mjs')).href);

const stats = { tokens: 100, genMs: 1000, totalMs: 1500, firstMs: 200 };

test('Live-Ereignisse ergeben Eingabe, Arbeitsschritte, Antwort und Statistik', async () => {
  const { emptyChat, applyEvent, buildTurns } = await load();
  let m = emptyChat();
  const evs = [
    { type: 'user', text: 'Werte aus' },
    { type: 'assistant-start' },
    { type: 'reasoning', text: 'Ich lese ' },
    { type: 'reasoning', text: 'zuerst.' },
    { type: 'assistant-end', content: '', stats, calls: [] },
    { type: 'tool-start', id: 'a', name: 'read_file', label: 'Lesen', detail: 'a.csv' },
    { type: 'tool-end', id: 'a', ok: true, summary: '60 Zeilen', output: 'x' },
    { type: 'tool-start', id: 'b', name: 'read_file', label: 'Lesen', detail: 'b.csv' },
    { type: 'tool-end', id: 'b', ok: true, summary: '3 Zeilen', output: 'x' },
    { type: 'tool-start', id: 'c', name: 'run_command', label: 'Befehl', detail: 'python x.py' },
    { type: 'tool-progress', id: 'c', output: 'läuft' },
    { type: 'tool-end', id: 'c', ok: false, summary: 'Exitcode 1', output: 'Traceback (most recent call last)' },
    { type: 'assistant-start' },
    { type: 'text', text: 'Fer' },
    { type: 'text', text: 'tig.' },
    { type: 'assistant-end', content: 'Fertig.', stats, sources: [{ url: 'https://a.ch', title: 'A' }] },
    { type: 'changes', snapshot: 's1', changes: { changed: ['a.csv'], added: [], removed: [] } },
    { type: 'done' },
  ];
  for (const ev of evs) m = applyEvent(m, ev);
  const turns = buildTurns(m, false);
  assert.strictEqual(turns.length, 1);
  const t = turns[0];
  assert.strictEqual(t.user.text, 'Werte aus');
  assert.strictEqual(t.answer.text, 'Fertig.');
  assert.deepStrictEqual(t.steps.map((s) => s.type), ['thought', 'group', 'tool']);
  assert.strictEqual(t.steps[1].entries.length, 2);
  assert.strictEqual(t.steps[2].entry.ok, false);
  assert.match(t.steps[2].entry.summary, /Exitcode 1 · Traceback/);
  assert.strictEqual(t.toolCount, 3);
  assert.strictEqual(t.failed, 1);
  assert.deepStrictEqual(t.after.map((e) => e.k), ['sources', 'changes', 'stats']);
  assert.strictEqual(t.after[2].list.length, 2);
});

test('Gespeicherter Chat entspricht dem Live-Ablauf, unbeendete Werkzeuge gelten als fehlgeschlagen', async () => {
  const { fromTranscript, buildTurns } = await load();
  const items = [
    { role: 'user', content: 'Hallo', time: 1, snapshot: 's1', changes: { changed: [], added: ['n.txt'], removed: [] } },
    { role: 'assistant', content: '', reasoning: '', stats, calls: [{ id: 'a', name: 'write_file', label: 'Schreiben', detail: 'n.txt' }] },
    { role: 'tool', id: 'a', ok: true, summary: '1 Zeile', output: 'hi' },
    { role: 'assistant', content: 'Erledigt', stats, calls: [] },
    { role: 'user', content: 'Noch was', time: 2 },
    { role: 'assistant', content: '', stats, calls: [{ id: 'b', name: 'run_command', label: 'Befehl', detail: 'dir' }] },
  ];
  const m = fromTranscript(items, false);
  const turns = buildTurns(m, false);
  assert.strictEqual(turns.length, 2);
  assert.strictEqual(turns[0].answer.text, 'Erledigt');
  assert.strictEqual(turns[0].steps[0].entry.summary, '1 Zeile geschrieben');
  assert.deepStrictEqual(turns[0].after.map((e) => e.k), ['changes', 'stats']);
  assert.strictEqual(turns[1].steps[0].entry.ok, false);
  assert.strictEqual(turns[1].steps[0].entry.summary, 'nicht beendet');
  assert.strictEqual(turns[1].answer, null);
});

test('Während der Arbeit: Text vor einem Werkzeug ist ein Zwischenschritt, Rückfragen werden beantwortet', async () => {
  const { emptyChat, applyEvent, buildTurns } = await load();
  let m = emptyChat();
  for (const ev of [
    { type: 'user', text: 'Lösch alt' },
    { type: 'assistant-start' },
    { type: 'text', text: 'Ich lösche die Datei.' },
    { type: 'assistant-end', content: 'Ich lösche die Datei.', stats },
    { type: 'tool-start', id: 'x', name: 'run_command', label: 'Befehl', detail: 'del alt.txt' },
    { type: 'approval', id: 'p1', title: 'Datei löschen?', detail: 'del alt.txt' },
  ]) m = applyEvent(m, ev);
  let t = buildTurns(m, true)[0];
  assert.strictEqual(t.answer, null);
  assert.strictEqual(t.steps[0].type, 'thought');
  assert.strictEqual(t.running, true);
  assert.strictEqual(t.after[0].k, 'approval');
  assert.strictEqual(t.after[0].answer, null);
  m = applyEvent(m, { type: 'approval-end', id: 'p1', answer: 'yes' });
  const answered = buildTurns(m, true)[0];
  assert.strictEqual(answered.after.length, 0);
  assert.strictEqual(answered.steps.find((s) => s.type === 'approval').entry.answer, 'yes');
  m = applyEvent(m, { type: 'approval', id: 'p2', title: 'Noch eine?' });
  m = applyEvent(m, { type: 'done' });
  t = buildTurns(m, false)[0];
  assert.strictEqual(t.steps.find((s) => s.entry.id === 'p2').entry.answer, 'no');
});

test('Rückgängig markiert die Änderungen und fügt einen Hinweis an', async () => {
  const { emptyChat, applyEvent } = await load();
  let m = emptyChat();
  m = applyEvent(m, { type: 'user', text: 'x' });
  m = applyEvent(m, { type: 'changes', snapshot: 's9', changes: { changed: ['a'], added: [], removed: [] } });
  m = applyEvent(m, { type: 'done' });
  m = applyEvent(m, { type: 'undo', snapshot: 's9', text: 'Rückgängig gemacht' });
  assert.strictEqual(m.entries.find((e) => e.k === 'changes').undone, true);
  assert.strictEqual(m.entries.at(-1).text, 'Rückgängig gemacht');
});

test('Statistikzeile und Gruppentitel', async () => {
  const { statsText, groupTitle } = await load();
  const s = statsText([stats, { ...stats, estimated: true }]);
  assert.match(s.text, /^2 Schritte · ≈ 200 Token · ≈ 100 Token\/s · Modell 3[.,]0 s$/);
  assert.match(s.title, /geschätzt/);
  assert.strictEqual(statsText([]), null);
  assert.strictEqual(groupTitle([{ name: 'read_file' }, { name: 'read_file' }, { name: 'list_files' }, { name: 'search_text' }]),
    '2 Dateien gelesen, 1 Ordner angesehen, 1 Suche');
  // Quellen (E84)
  assert.strictEqual(groupTitle([{ name: 'quellen_suchen' }, { name: 'quellen_suchen' }, { name: 'quelle_lesen' }]), '2× in den Quellen gesucht, 1 Stelle in den Quellen gelesen');
  assert.strictEqual(groupTitle([{ name: 'quellen_suchen' }]), 'In den Quellen gesucht');
});

test('Dauer: Sekunden, ab einer Minute Minuten und Sekunden, ab einer Stunde Stunden', async () => {
  const { dauer, statsText } = await load();
  assert.strictEqual(dauer(0), '0 s');
  assert.strictEqual(dauer(45_000), '45 s');
  assert.strictEqual(dauer(59_600), '1 min', 'nie «60 s»');
  assert.strictEqual(dauer(60_000), '1 min');
  assert.strictEqual(dauer(1_000_000), '16 min 40 s', 'nicht «1000 s»');
  assert.strictEqual(dauer(3_599_000), '59 min 59 s');
  assert.strictEqual(dauer(3_600_000), '1 h');
  assert.strictEqual(dauer(3_725_000), '1 h 2 min');
  assert.match(dauer(3000, { decimals: true }), /^3[.,]0 s$/);
  assert.strictEqual(dauer(59_970, { decimals: true }), '1 min', 'nie «60,0 s»');
  assert.strictEqual(dauer(-5), '0 s');
  const long = statsText([{ ...stats, totalMs: 1_234_500, genMs: 1_200_000 }]);
  assert.match(long.text, /Modell 20 min 35 s$/, long.text);
  assert.ok(!/\d{3,} s/.test(long.title), long.title);
});

test('Markdown bleibt maskiert und kennt Zitate', async () => {
  const { renderMarkdown } = await import(pathToFileURL(path.join(__dirname, '..', 'src', 'renderer', 'src', 'lib', 'md.mjs')).href);
  const html = renderMarkdown('> **Hinweis** <script>x</script>\n\n`a.txt`');
  assert.match(html, /<blockquote><p><strong>Hinweis<\/strong> &lt;script&gt;/);
  assert.match(html, /<code>a.txt<\/code>/);
  assert.doesNotMatch(html, /<script>/);
});

test('Fragen des Modells stehen unter der Karte und zählen nicht als Arbeitsschritt', async () => {
  const { emptyChat, applyEvent, buildTurns, fromTranscript } = await load();
  let m = emptyChat();
  for (const ev of [
    { type: 'user', text: 'Werte aus' },
    { type: 'assistant-end', content: '', stats },
    { type: 'tool-start', id: 'q', name: 'frage_stellen', label: 'Frage', detail: 'Welche Datei?' },
    { type: 'question', id: 'q', frage: 'Welche Datei?', optionen: ['a.csv', 'b.csv'] },
  ]) m = applyEvent(m, ev);
  let t = buildTurns(m, true)[0];
  assert.strictEqual(t.toolCount, 0);
  assert.strictEqual(t.after[0].question.open, true);
  assert.deepStrictEqual(t.after[0].question.optionen, ['a.csv', 'b.csv']);
  m = applyEvent(m, { type: 'question-end', id: 'q', answer: 'b.csv' });
  m = applyEvent(m, { type: 'tool-end', id: 'q', ok: true, summary: 'b.csv', output: 'Frage: Welche Datei?\nAntwort: b.csv' });
  t = buildTurns(m, true)[0];
  assert.strictEqual(t.after.length, 0);
  assert.strictEqual(t.steps[0].type, 'question');
  assert.strictEqual(t.steps[0].entry.question.answer, 'b.csv');
  // gespeichert: Frage aus dem Aufruf, Antwort aus dem Ergebnis
  const saved = fromTranscript([{ role: 'user', content: 'x' }, { role: 'assistant', content: '', stats, calls: [{ id: 'q', name: 'frage_stellen', label: 'Frage', detail: 'Welche?', optionen: ['A'] }] },
    { role: 'tool', id: 'q', ok: true, summary: 'A', output: '' }]);
  const q = buildTurns(saved)[0].steps[0].entry;
  assert.deepStrictEqual([q.question.frage, q.question.optionen, q.summary], ['Welche?', ['A'], 'A']);
});

test('«merken» steht als eigener Eintrag im Chat, live und aus dem gespeicherten Chat', async () => {
  const { emptyChat, applyEvent, fromTranscript, buildTurns } = await load();
  const output = 'Gemerkt (id m1a2b3c4, alle Projekte): Mag Antworten in Stichworten.';
  let m = [{ type: 'user', text: 'Merk dir das' }, { type: 'assistant-start' }, { type: 'tool-start', id: 't1', name: 'merken', label: 'Merken', detail: 'x' },
    { type: 'tool-end', id: 't1', ok: true, summary: 'x', output }, { type: 'text', text: 'Gemerkt.' }, { type: 'assistant-end', content: 'Gemerkt.', stats }]
    .reduce(applyEvent, emptyChat());
  const note = m.entries.find((e) => e.k === 'remembered');
  assert.deepStrictEqual({ id: note.memoryId, scope: note.scope, text: note.text }, { id: 'm1a2b3c4', scope: 'alle Projekte', text: 'Mag Antworten in Stichworten.' });
  assert.ok(buildTurns(m)[0].after.some((e) => e.k === 'remembered'));
  m = fromTranscript([{ role: 'user', content: 'Merk dir das' }, { role: 'assistant', content: '', calls: [{ id: 't1', name: 'merken' }] },
    { role: 'tool', id: 't1', ok: true, output }]);
  assert.ok(m.entries.some((e) => e.k === 'remembered' && e.memoryId === 'm1a2b3c4'));
  const failed = [{ type: 'tool-start', id: 't2', name: 'merken' }, { type: 'tool-end', id: 't2', ok: false, output: 'Nicht gemerkt' }].reduce(applyEvent, emptyChat());
  assert.ok(!failed.entries.some((e) => e.k === 'remembered'));
});

test('Chat laden: offene Frage und Rückfrage eines arbeitenden Chats sind nach dem Wechsel wieder da', async () => {
  const { loadChat } = await import('../src/renderer/src/lib/chatModel.mjs');
  const items = [
    { role: 'user', content: 'Räum auf' },
    { role: 'assistant', content: '', calls: [{ id: 'q1', name: 'frage_stellen', label: 'Frage', detail: 'Was löschen?' }] },
  ];
  const question = { type: 'question', id: 'q1', frage: 'Was löschen?', optionen: ['Alles', 'Nichts'] };
  const approval = { type: 'approval', id: 'p1', title: 'Darf ASK löschen?', detail: 'del x' };
  const m = loadChat(items, true, [question, approval]);
  const q = m.entries.find((e) => e.id === 'q1');
  assert.equal(q.question.open, true);
  assert.deepEqual(q.question.optionen, ['Alles', 'Nichts']);
  assert.equal(m.entries.filter((e) => e.k === 'tool' && e.id === 'q1').length, 1, 'die Frage steht nicht doppelt da');
  assert.equal(m.entries.find((e) => e.k === 'approval').answer, null);
  // Arbeitet der Chat nicht mehr, ist nichts offen (veraltete Angaben zählen nicht)
  assert.equal(loadChat(items, false, [question]).entries.find((e) => e.id === 'q1').question.open, false);
});

test('Aufträge: unveränderte behalten ihr Objekt, nur der geänderte ist neu', async () => {
  const { applyEvent, buildTurns, emptyChat, reuseTurns } = await import('../src/renderer/src/lib/chatModel.mjs');
  let m = [{ type: 'user', text: 'eins' }, { type: 'text', text: 'Antwort eins' }, { type: 'assistant-end', content: 'Antwort eins' }, { type: 'done' },
    { type: 'user', text: 'zwei' }, { type: 'text', text: 'Ant' }].reduce(applyEvent, emptyChat());
  const first = reuseTurns([], buildTurns(m, true));
  m = applyEvent(m, { type: 'text', text: 'wort' });
  const second = reuseTurns(first, buildTurns(m, true));
  assert.equal(second.length, 2);
  assert.equal(second[0], first[0], 'der fertige Auftrag ist dasselbe Objekt');
  assert.notEqual(second[1], first[1], 'der laufende Auftrag ist neu');
  assert.equal(second[1].answer.text, 'Antwort');
  // Ende des Auftrags: «arbeitet» ändert sich, also ist der letzte Auftrag neu
  const third = reuseTurns(second, buildTurns(m, false));
  assert.equal(third[0], first[0]);
  assert.notEqual(third[1], second[1]);
});

test('Gespeicherte Hinweise und Fehler stehen nach dem Öffnen wieder im Chat; dieselbe Rückfrage nur einmal', async () => {
  const { applyEvent, buildTurns, fromTranscript, loadChat } = await load();
  const m = fromTranscript([
    { role: 'user', content: 'eins' },
    { role: 'error', text: 'ASK: kaputt' },
    { role: 'notice', text: 'Der Chat ist lang geworden: Ältere Aufträge gehen ab hier als Zusammenfassung an das Modell.' },
    { role: 'user', content: 'zwei' },
    { role: 'assistant', content: 'Antwort' },
  ]);
  const turns = buildTurns(m);
  assert.equal(turns.length, 2);
  assert.deepEqual(turns[0].after.map((e) => e.k), ['error', 'notice']);
  assert.equal(turns[0].after[0].text, 'ASK: kaputt');
  // Rückfrage kommt mit dem Verlauf und gleich nochmals als Ereignis: eine Karte, die sich beantworten lässt
  const approval = { type: 'approval', id: 'p1', title: 'Darf ASK löschen?' };
  let live = loadChat([{ role: 'user', content: 'x' }], true, [approval]);
  live = applyEvent(live, approval);
  assert.equal(live.entries.filter((e) => e.k === 'approval').length, 1);
  live = applyEvent(live, { type: 'approval-end', id: 'p1', answer: 'yes' });
  assert.equal(live.entries.find((e) => e.k === 'approval' && !e.answer), undefined);
});

test('Nebenfrage mit /btw: neben dem Auftrag, unterbricht die laufende Antwort nicht, bleibt nach dem Laden (E86)', async () => {
  const { applyEvent, buildTurns, emptyChat, fromTranscript, reuseTurns } = await load();
  let m = [
    { type: 'user', text: 'Schreib einen Bericht' },
    { type: 'assistant-start' },
    { type: 'text', text: 'Ich schreibe ' },
  ].reduce(applyEvent, emptyChat());
  m = applyEvent(m, { type: 'btw-start', id: 'b1', question: 'Was ist ein Abstract?', time: 5 });
  m = applyEvent(m, { type: 'btw-delta', id: 'b1', text: 'Eine kurze ' });
  // Die Antwort des Auftrags läuft im selben Eintrag weiter, nicht in einem neuen
  m = applyEvent(m, { type: 'text', text: 'den Bericht.' });
  assert.strictEqual(m.entries.filter((e) => e.k === 'assistant').length, 1);
  assert.strictEqual(m.entries.find((e) => e.k === 'assistant').text, 'Ich schreibe den Bericht.');
  m = applyEvent(m, { type: 'btw-delta', id: 'b1', text: 'Zusammenfassung.' });
  m = applyEvent(m, { type: 'btw-delta', id: 'unbekannt', text: 'x' });
  let turns = buildTurns(m, true);
  assert.strictEqual(turns.length, 1);
  assert.deepStrictEqual(turns[0].btw.map((b) => [b.question, b.text, b.done]), [['Was ist ein Abstract?', 'Eine kurze Zusammenfassung.', false]]);
  m = applyEvent(m, { type: 'btw-end', id: 'b1', question: 'Was ist ein Abstract?', text: 'Eine kurze Zusammenfassung.', error: '' });
  turns = buildTurns(m, true);
  assert.strictEqual(turns[0].btw[0].done, true);
  // Ende ohne Anfang (Chat inzwischen neu geladen): Frage und Antwort kommen mit dem Ende
  const fresh = applyEvent(emptyChat(), { type: 'btw-end', id: 'b2', question: 'Und?', text: 'So.', error: '' });
  assert.deepStrictEqual(fresh.btw.map((b) => [b.question, b.text, b.done]), [['Und?', 'So.', true]]);
  // Fehler
  const failed = applyEvent(applyEvent(emptyChat(), { type: 'btw-start', id: 'b3', question: 'Q' }), { type: 'btw-end', id: 'b3', error: 'Keine Antwort' });
  assert.strictEqual(failed.btw[0].error, 'Keine Antwort');
  // Gespeichert: gehört zum Auftrag, in dem sie gestellt wurde
  const saved = fromTranscript([
    { role: 'user', content: 'eins', time: 1 }, { role: 'assistant', content: 'A1', calls: [] },
    { role: 'btw', id: 'b9', question: 'nebenbei?', answer: 'ja', error: '', time: 2 },
    { role: 'user', content: 'zwei', time: 3 }, { role: 'assistant', content: 'A2', calls: [] },
  ]);
  const t2 = buildTurns(saved);
  assert.deepStrictEqual(t2.map((t) => t.btw.map((b) => b.text)), [['ja'], []]);
  assert.strictEqual(t2[0].answer.text, 'A1', 'die Nebenfrage verdrängt die Antwort nicht');
  // Unveränderte Aufträge behalten ihr Objekt, ein Auftrag mit neuer Nebenantwort nicht
  const again = reuseTurns(t2, buildTurns(applyEvent(saved, { type: 'btw-start', id: 'b10', question: 'noch was' })));
  assert.strictEqual(again[0], t2[0]);
  assert.notStrictEqual(again[1], t2[1]);
});

test('Rückgängig zurücknehmen: nur das letzte, Aufträge gelten wieder', async () => {
  const { emptyChat, applyEvent, redoable, fromTranscript } = await import(pathToFileURL(path.join(__dirname, '..', 'src', 'renderer', 'src', 'lib', 'chatModel.mjs')).href);
  const ch = { changed: ['a.txt'], added: [], removed: [] };
  let m = emptyChat();
  for (const s of ['s1', 's2']) m = applyEvent(m, { type: 'changes', snapshot: s, changes: ch });
  m = applyEvent(m, { type: 'undo', snapshot: 's1', text: 'Rückgängig gemacht', redo: 'v1' });
  assert.deepStrictEqual(m.entries.filter((e) => e.k === 'changes').map((e) => e.undone), [true, true]);
  assert.strictEqual(redoable(m), 'v1');
  m = applyEvent(m, { type: 'redo', redo: 'v1', snapshots: ['s1', 's2'], later: [], text: 'Wiederhergestellt' });
  assert.deepStrictEqual(m.entries.filter((e) => e.k === 'changes').map((e) => e.undone), [false, false]);
  assert.strictEqual(redoable(m), null, 'nur einmal');
  // ein älteres Rückgängig nach einem neueren: nicht mehr zurücknehmbar
  let n = emptyChat();
  n = applyEvent(n, { type: 'undo', snapshot: 'x', text: 'eins', redo: 'v1' });
  n = applyEvent(n, { type: 'undo', snapshot: 'y', text: 'zwei', redo: 'v2' });
  assert.strictEqual(redoable(n), 'v2');
  // aus dem gespeicherten Verlauf, ohne Sicherung (alte Chats): kein Knopf
  assert.strictEqual(redoable(fromTranscript([{ role: 'undo', text: 'alt' }])), null);
  assert.strictEqual(redoable(fromTranscript([{ role: 'undo', text: 'neu', redo: 'v3', redone: false }])), 'v3');
});

test('Mehrere Fragen in einer Karte und Vorschau einer Dateiänderung (aus der Fork)', async () => {
  const m = await load();
  const apply = (model, evs) => evs.reduce((acc, ev) => m.applyEvent(acc, ev), model);
  let model = apply(m.emptyChat(), [
    { type: 'user', text: 'Mach eine Website' },
    { type: 'question', id: 'q1', frage: 'Einige Fragen', optionen: [], fragen: [{ frage: 'Farbe?', optionen: ['Blau', 'Grün'] }, { frage: 'Titel?' }] },
    { type: 'approval', id: 'a1', title: 'Datei schreiben?', detail: 'index.html', diff: { path: 'index.html', diff: '+ <h1>', added: 1, removed: 0, new: true } },
  ]);
  const q = model.entries.find((e) => e.question);
  assert.equal(q.question.fragen.length, 2);
  assert.equal(model.entries.find((e) => e.k === 'approval').diff.added, 1);
  assert.equal(m.joinAnswers(q.question.fragen, ['Blau', '']), '1. Farbe?\n→ Blau\n2. Titel?\n→ (übersprungen)');
  model = apply(model, [{ type: 'approval-end', id: 'a1', answer: 'task' }]);
  assert.equal(model.entries.find((e) => e.k === 'approval').answer, 'task');
});

test('Subagents: Stand am Werkzeug, Ansicht «Agents» mit Aufgaben und Phase (E100)', async () => {
  const m = await load();
  const apply = (model, evs) => evs.reduce((acc, ev) => m.applyEvent(acc, ev), model);
  let model = apply(m.emptyChat(), [
    { type: 'user', text: 'Bau mir eine Webseite' },
    { type: 'tool-start', id: 't', name: 'update_tasks', label: 'Aufgaben' },
    { type: 'tool-end', id: 't', ok: true, summary: '', tasks: [{ titel: 'Startseite bauen', status: 'in_arbeit' }, { titel: 'Galerie', status: 'offen' }, { titel: 'Zusammenführen', status: 'offen' }] },
    { type: 'tool-start', id: 's1', name: 'teilaufgabe', label: 'Teilaufgabe', detail: 'Startseite' },
    { type: 'sub-start', id: 's1', nr: 1, titel: 'Startseite', typ: 'erkunden', status: 'wartet' },
    { type: 'tool-start', id: 's2', name: 'teilaufgabe', label: 'Teilaufgabe', detail: 'Galerie' },
    { type: 'sub-start', id: 's2', nr: 2, titel: 'Galerie', typ: 'erkunden', status: 'wartet' },
    { type: 'phase', phase: 'abarbeiten' },
    { type: 'sub-status', id: 's1', status: 'arbeitet', time: 1000 },
    { type: 'sub-step', id: 's1', step: { i: 0, name: 'read_file', label: 'Lesen', detail: 'index.html' } },
  ]);
  let v = m.agentsOf(model, true);
  assert.equal(v.phase, 'abarbeiten');
  assert.deepEqual(v.agents.map((a) => [a.nr, a.titel, a.status]), [[1, 'Startseite', 'arbeitet'], [2, 'Galerie', 'wartet']]);
  assert.deepEqual(v.agents[0].current, { i: 0, name: 'read_file', label: 'Lesen', detail: 'index.html' }, 'laufender Schritt');
  assert.deepEqual(v.tasks.map((t) => [t.text, t.agent, t.done]), [['Startseite bauen', 1, false], ['Galerie', 2, false], ['Zusammenführen', 0, false]], 'zuständiger Agent über den Titel');
  model = apply(model, [
    { type: 'sub-step', id: 's1', step: { i: 0, name: 'read_file', label: 'Lesen', detail: 'index.html', ok: true, summary: '84 Zeilen' } },
    { type: 'sub-end', id: 's1', ok: true, status: 'fertig', ms: 2500 },
    { type: 'tool-end', id: 's1', ok: true, summary: '1 Schritt', output: 'Bericht der Teilaufgabe «Startseite»:\n## Gemacht\nx' },
    { type: 'sub-end', id: 's2', ok: false, status: 'fehler', ms: 10 },
    { type: 'phase', phase: 'zusammenführen' },
  ]);
  v = m.agentsOf(model, true);
  assert.equal(v.phase, 'zusammenführen');
  assert.equal(v.agents[0].steps.length, 1, 'derselbe Schritt ersetzt, nicht doppelt');
  assert.equal(v.agents[0].ms, 2500);
  assert.match(v.agents[0].bericht, /## Gemacht/);
  assert.equal(v.agents[1].status, 'fehler');
  // Neue Eingabe ohne Subagents: die Ansicht zeigt weiter den letzten Auftrag mit Subagents
  model = apply(model, [{ type: 'done' }, { type: 'user', text: 'Danke' }]);
  assert.equal(m.agentsOf(model).agents.length, 2);
  // Arbeitet ASK an dieser späteren Eingabe, gelten die Agents von vorhin nicht wieder als laufend
  // (ohne gemerkte Phase, wie nach dem Laden des Chats)
  assert.equal(m.agentsOf({ ...model, phase: null }, true).phase, 'fertig');
  // Gespeicherter Chat zeigt dasselbe
  const saved = m.fromTranscript([
    { role: 'user', content: 'Untersuche' },
    { role: 'assistant', content: '', calls: [{ id: 'h', name: 'teilaufgabe', label: 'Teilaufgabe', detail: 'Links' }] },
    { role: 'tool', id: 'h', ok: true, summary: '2 Schritte', output: 'Bericht', sub: { nr: 1, titel: 'Links', typ: 'erkunden', status: 'fertig', ms: 900, schritte: [{ i: 0, label: 'Suchen', detail: 'href', ok: true }] } },
  ]);
  v = m.agentsOf(saved);
  assert.equal(v.phase, 'fertig');
  assert.equal(v.agents[0].steps[0].label, 'Suchen');
  assert.deepEqual(m.agentsOf(m.emptyChat()), { phase: null, tasks: [], agents: [] });
});

test('Subagents umsetzen: Dateien, «wartet auf», Korrektur (E101)', async () => {
  const m = await load();
  const apply = (model, evs) => evs.reduce((acc, ev) => m.applyEvent(acc, ev), model);
  const model = apply(m.emptyChat(), [
    { type: 'user', text: 'Bau' },
    { type: 'tool-start', id: 'a', name: 'teilaufgabe', label: 'Teilaufgabe', detail: 'Galerie' },
    { type: 'sub-start', id: 'a', nr: 1, titel: 'Galerie', typ: 'umsetzen', status: 'wartet', dateien: ['galerie/*'] },
    { type: 'tool-start', id: 'b', name: 'teilaufgabe', label: 'Teilaufgabe', detail: 'Bild' },
    { type: 'sub-start', id: 'b', nr: 2, titel: 'Bild', typ: 'umsetzen', status: 'wartet', dateien: ['galerie/b.html'] },
    { type: 'sub-status', id: 'b', status: 'wartet', wartetAuf: 'Agent 1 · Galerie' },
    { type: 'sub-status', id: 'a', status: 'zurückgewiesen' },
    { type: 'tool-start', id: 'c', name: 'teilaufgabe', label: 'Teilaufgabe', detail: 'Galerie' },
    { type: 'sub-start', id: 'c', nr: 3, titel: 'Galerie', typ: 'umsetzen', status: 'wartet', dateien: ['galerie/*'] },
    { type: 'sub-status', id: 'c', status: 'wartet', korrektur: 1, korrekturVon: 'Galerie' },
    { type: 'sub-status', id: 'b', status: 'arbeitet' },
  ]);
  const v = m.agentsOf(model, true);
  assert.deepEqual(v.agents[0].dateien, ['galerie/*']);
  assert.equal(v.agents[0].status, 'zurückgewiesen');
  assert.equal(v.agents[1].wartetAuf, '', '«wartet auf» gilt nur, solange er wartet');
  assert.equal(v.agents[2].korrektur, 1);
});

test('ASK Code: Änderungen der Sitzung und Befehle (E102)', async () => {
  const m = await load();
  const apply = (model, evs) => evs.reduce((acc, ev) => m.applyEvent(acc, ev), model);
  let model = m.fromTranscript([
    { role: 'user', content: 'Login', snapshot: 's1', changes: { added: ['login.html'], changed: ['app.js'], removed: [] } },
    { role: 'assistant', content: '', calls: [{ id: 'r', name: 'run_command', label: 'Befehl', detail: 'npm test' }] },
    { role: 'tool', id: 'r', ok: true, summary: 'Exitcode 0', output: '3 ok' },
    { role: 'user', content: 'Weiter', snapshot: 's2', changes: { added: ['neu.js'], changed: ['login.html'], removed: ['alt.css'] } },
  ]);
  model = apply(model, [{ type: 'tool-start', id: 'r2', name: 'run_command', label: 'Befehl', detail: 'npm run build' }]);
  const c = m.changesOf(model);
  assert.equal(c.snapshot, 's1', 'Vergleich mit der Sicherung vor der ersten Eingabe');
  assert.deepEqual(c.files, [{ path: 'alt.css', status: 'gelöscht' }, { path: 'app.js', status: 'geändert' }, { path: 'login.html', status: 'neu' }, { path: 'neu.js', status: 'neu' }]);
  const cmds = m.commandsOf(model);
  assert.deepEqual(cmds.map((x) => [x.detail, x.ok]), [['npm run build', null], ['npm test', true]], 'neueste zuerst, laufende mit ok null');
});

test('Orchestrator: Absprache als Runden am Prüfer, Workflow und Verlauf (E105)', async () => {
  const m = await load();
  const apply = (model, evs) => evs.reduce((acc, ev) => m.applyEvent(acc, ev), model);
  let model = m.fromTranscript([{ role: 'user', content: 'Login' }]);
  model = apply(model, [
    { type: 'tool-start', id: 'w', name: 'teilaufgabe', label: 'Teilaufgabe', detail: 'Login' },
    { type: 'sub-start', id: 'w', nr: 1, titel: 'Login', typ: 'umsetzen', status: 'wartet', dateien: ['login.js'] },
    { type: 'tool-start', id: 's', name: 'teilaufgabe', label: 'Teilaufgabe', detail: 'Login prüfen' },
    { type: 'sub-start', id: 's', nr: 2, titel: 'Login prüfen', typ: 'security', status: 'wartet', prueft: 'Login' },
    { type: 'phase', phase: 'abarbeiten' },
    { type: 'sub-end', id: 'w', ok: true, status: 'fertig', ms: 10 },
    { type: 'sub-status', id: 's', status: 'arbeitet' },
  ]);
  let wf = m.workflowOf(m.agentsOf(model, true));
  assert.equal(wf.lanes.length, 1, 'Prüfer hängt in der Bahn seines Workers');
  assert.deepEqual([wf.lanes[0].worker.role, wf.lanes[0].checks[0].role], ['Worker', 'Security']);
  assert.deepEqual(wf.lanes[0].checks[0].link, { state: 'live', text: 'Security prüft «Login»' });
  model = apply(model, [
    { type: 'sub-end', id: 's', ok: true, status: 'fertig', ms: 10 },
    { type: 'sub-status', id: 's', ergebnis: 'befunde' },
    { type: 'sub-start', id: 's~k1', nr: 3, titel: 'Login', typ: 'umsetzen', status: 'wartet', von: 'Login prüfen' },
    { type: 'sub-status', id: 's~k1', status: 'arbeitet' },
  ]);
  const v = m.agentsOf(model, true);
  assert.equal(v.agents.length, 3, 'Korrektur als eigene Karte, obwohl ohne eigenen Werkzeugeintrag');
  assert.equal(v.agents[1].status, 'fertig', 'sub-status ohne status lässt den Stand');
  wf = m.workflowOf(v);
  assert.equal(wf.lanes[0].worker.korrekturen, 1);
  assert.deepEqual(wf.lanes[0].checks[0].link, { state: 'live', text: '«Login» bessert nach: Befunde von Security' });
  model = apply(model, [
    { type: 'sub-end', id: 's~k1', ok: true, status: 'fertig', ms: 10 },
    { type: 'sub-start', id: 's~r2', nr: 4, titel: 'Login prüfen (Runde 2)', typ: 'security', status: 'wartet', prueft: 'Login', runde: 2 },
    { type: 'sub-end', id: 's~r2', ok: true, status: 'fertig', ms: 10 },
    { type: 'sub-status', id: 's~r2', ergebnis: 'ok', bericht: 'Ergebnis: ok' },
    { type: 'phase', phase: 'fertig' },
  ]);
  wf = m.workflowOf(m.agentsOf(model, false));
  assert.deepEqual(wf.lanes[0].checks[0].link, { state: 'ok', text: 'abgesprochen nach 2 Runden' });
  assert.equal(wf.orchestrator.text, 'fertig');
  assert.deepEqual(wf.log.map((x) => `${x.from} → ${x.to}: ${x.text}`), [
    'Orchestrator → Worker «Login»: Auftrag', '«Login» → Security: zur Prüfung', 'Security → «Login»: Befunde, bitte beheben',
    '«Login» → Security: korrigiert', '«Login» → Security: zur Prüfung (Runde 2)', 'Security → Orchestrator: ok']);
  // Gespeichert: «weitere» als Liste am Prüfer
  const saved = m.fromTranscript([{ role: 'user', content: 'Login' }, { role: 'assistant', content: '', calls: [{ id: 's', name: 'teilaufgabe', label: 'Teilaufgabe', detail: 'Login prüfen' }] },
    { role: 'tool', id: 's', ok: true, output: 'ok', sub: { nr: 2, titel: 'Login prüfen', typ: 'security', status: 'fertig', prueft: 'Login', schritte: [], weitere: [{ id: 's~r2', nr: 3, titel: 'Login prüfen (Runde 2)', typ: 'security', status: 'fertig', prueft: 'Login', ergebnis: 'ok', bericht: 'gut', schritte: [] }] } }]);
  const a = m.agentsOf(saved, false).agents;
  assert.deepEqual(a.map((x) => [x.id, x.bericht]), [['s', 'ok'], ['s~r2', 'gut']]);
});

test('Robuste Subagents: zweiter Versuch in derselben Bahn, Prüfer vom Typ umsetzen heisst «Prüfer» (E107)', async () => {
  const m = await load();
  const apply = (model, evs) => evs.reduce((acc, ev) => m.applyEvent(acc, ev), model);
  let model = m.fromTranscript([{ role: 'user', content: 'Bau' }]);
  model = apply(model, [
    { type: 'tool-start', id: 'w', name: 'teilaufgabe', label: 'Teilaufgabe', detail: 'Renderer' },
    { type: 'sub-start', id: 'w', nr: 1, titel: 'Renderer', typ: 'umsetzen', status: 'wartet' },
    { type: 'sub-end', id: 'w', ok: false, status: 'fehler', ms: 5 },
    { type: 'sub-start', id: 'w~w1', nr: 2, titel: 'Renderer (2. Versuch)', typ: 'umsetzen', status: 'wartet' },
    { type: 'sub-status', id: 'w~w1', status: 'arbeitet' },
    { type: 'tool-start', id: 'p', name: 'teilaufgabe', label: 'Teilaufgabe', detail: 'Renderer prüfen' },
    { type: 'sub-start', id: 'p', nr: 3, titel: 'Renderer prüfen', typ: 'umsetzen', status: 'wartet', prueft: 'Renderer' },
  ]);
  const wf = m.workflowOf(m.agentsOf(model, true));
  assert.equal(wf.lanes.length, 1, 'zweiter Versuch und Prüfer in der Bahn des Workers');
  assert.equal(wf.lanes[0].worker.status, 'arbeitet', 'Stand des zweiten Versuchs');
  assert.equal(wf.lanes[0].checks[0].role, 'Prüfer');
  assert.ok(wf.log.some((x) => x.from === 'App' && x.text === 'zweiter Versuch nach Abbruch' && x.state === 'live'), JSON.stringify(wf.log));
});

test('Mindmap der Agents: Orchestrator in der Mitte, Äste, Zweige, Seiten (E108)', async () => {
  const { agentMap, edgeLabel } = await import('../src/renderer/src/lib/agentmap.mjs');
  const lane = (k, checks = []) => ({ key: k, worker: { id: k, role: 'Worker', titel: `Teil ${k}`, status: 'fertig', korrekturen: 0 }, checks });
  const check = (id, state, text) => ({ id, role: 'Security', titel: 'Prüfen', status: 'fertig', runden: 2, link: { state, text } });
  const wf = { orchestrator: { text: 'fertig', live: false }, lanes: [lane('a', [check('s', 'ok', 'abgesprochen nach 2 Runden')]), lane('b'), lane('c', [check('t', 'live', '«Teil c» bessert nach: Befunde von Security')])] };
  const one = agentMap(wf);
  assert.equal(one.nodes[0].kind, 'root');
  assert.equal(one.nodes.filter((n) => n.kind === 'worker').length, 3);
  assert.ok(one.nodes.filter((n) => n.kind !== 'root').every((n) => n.x > 0), 'schmal: alles nach rechts');
  assert.equal(one.edges.length, 5, 'drei Äste, zwei Zweige');
  assert.ok(one.edges.every((e) => e.d.startsWith('M ') && e.d.includes(' C ')), 'Kurven');
  assert.deepEqual(one.nodes.filter((n) => n.kind === 'check').map((n) => [n.badge, n.badgeState]), [['✓ 2 R.', 'ok'], ['behebt', 'live']]);
  assert.equal(one.edges.find((e) => e.to.startsWith('c:c')).state, 'live');
  const two = agentMap(wf, { twoSided: true });
  assert.ok(two.nodes.some((n) => n.x < 0) && two.nodes.some((n) => n.x > 0), 'breit: beide Seiten');
  assert.ok(two.box.w > 0 && two.box.h > 0);
  assert.equal(edgeLabel({ state: 'befunde', text: 'Befunde offen' }), 'Befunde');
  assert.equal(edgeLabel({ state: 'wartet', text: 'wartet auf «x»' }), 'wartet');
});

test('Korrektur mit neuem Titel in der Bahn der korrigierten Teilaufgabe (E110)', async () => {
  const m = await load();
  const agents = [
    { id: 'a', nr: 1, titel: 'A: Gelaende und Welt', typ: 'umsetzen', status: 'zurückgewiesen', steps: [] },
    { id: 'k', nr: 2, titel: 'A korrigieren: Rauschen fertigstellen', typ: 'umsetzen', status: 'arbeitet', korrektur: 1, korrekturVon: 'A: Gelaende und Welt', steps: [] },
    { id: 'b', nr: 3, titel: 'B: Renderer', typ: 'umsetzen', status: 'arbeitet', steps: [] },
  ];
  const wf = m.workflowOf({ phase: 'abarbeiten', agents });
  assert.equal(wf.lanes.length, 2);
  assert.deepEqual([wf.lanes[0].worker.titel, wf.lanes[0].worker.status, wf.lanes[0].worker.korrekturen], ['A: Gelaende und Welt', 'arbeitet', 1]);
});

test('Chat mitten im Auftrag geöffnet: laufende Subagents kommen mit ihrem Stand, weitere Ereignisse wirken', async () => {
  const m = await load();
  // Im Verlauf steht nur der Aufruf; das Ergebnis mit dem Stand kommt erst am Ende
  let model = m.loadChat([
    { role: 'user', content: 'Bau mir eine Webseite' },
    { role: 'assistant', content: '', calls: [{ id: 's1', name: 'teilaufgabe', label: 'Teilaufgabe', detail: 'Startseite' }, { id: 's2', name: 'teilaufgabe', label: 'Teilaufgabe', detail: 'Prüfen' }] },
  ], true, [
    { type: 'sub-sync', id: 's1', nr: 1, titel: 'Startseite', typ: 'umsetzen', status: 'arbeitet', start: 1000, dateien: ['index.html'],
      schritte: [{ i: 0, name: 'read_file', label: 'Lesen', detail: 'index.html', ok: true, summary: '84 Zeilen' }, { i: 1, name: 'edit_file', label: 'Bearbeiten', detail: 'index.html' }] },
    { type: 'sub-sync', id: 's2', nr: 2, titel: 'Prüfen', typ: 'reviewer', status: 'wartet', prueft: 'Startseite', schritte: [] },
    { type: 'sub-sync', id: 's2~k1', nr: 3, titel: 'Startseite', typ: 'umsetzen', status: 'arbeitet', von: 'Prüfen', korrektur: 1, korrekturVon: 'Startseite', schritte: [] },
  ]);
  let v = m.agentsOf(model, true);
  assert.deepEqual(v.agents.map((a) => [a.id, a.nr, a.status, a.steps.length]), [['s1', 1, 'arbeitet', 2], ['s2', 2, 'wartet', 0], ['s2~k1', 3, 'arbeitet', 0]]);
  assert.equal(v.agents[0].current.detail, 'index.html');
  assert.equal(v.agents[0].start, 1000, 'Laufzeit zählt ab dem echten Beginn');
  // Früher liefen diese Ereignisse ins Leere, weil die Karte fehlte
  model = [
    { type: 'sub-step', id: 's1', step: { i: 1, name: 'edit_file', label: 'Bearbeiten', detail: 'index.html', ok: true, summary: '+3 −1' } },
    { type: 'sub-end', id: 's1', ok: true, status: 'fertig', ms: 4000 },
    { type: 'sub-status', id: 's2', status: 'arbeitet', time: 5000 },
    { type: 'sub-step', id: 's2~k1', step: { i: 0, name: 'edit_file', label: 'Bearbeiten', detail: 'index.html' } },
  ].reduce(m.applyEvent, model);
  v = m.agentsOf(model, true);
  assert.deepEqual(v.agents.map((a) => [a.id, a.status, a.steps.length]), [['s1', 'fertig', 2], ['s2', 'arbeitet', 0], ['s2~k1', 'arbeitet', 1]]);
});

test('Verlauf der Agents in der Reihenfolge der Arbeit, nicht der Nummern', async () => {
  const m = await load();
  // Reviewer (Nr. 3) bekommt seine Nummer mit dem Schritt, arbeitet aber erst nach der Absprache mit Security
  const sub = (o) => ({ schritte: [], dateien: [], ms: 5, ...o });
  const model = m.fromTranscript([
    { role: 'user', content: 'Login' },
    { role: 'assistant', content: '', calls: [{ id: 'w', name: 'teilaufgabe', label: 'Teilaufgabe', detail: 'Login' }, { id: 's', name: 'teilaufgabe', label: 'Teilaufgabe', detail: 'Login prüfen' }, { id: 'r', name: 'teilaufgabe', label: 'Teilaufgabe', detail: 'Login reviewen' }] },
    { role: 'tool', id: 'w', ok: true, output: 'Bericht', sub: sub({ nr: 1, titel: 'Login', typ: 'umsetzen', status: 'fertig', start: 100 }) },
    { role: 'tool', id: 's', ok: true, output: 'Bericht', sub: sub({ nr: 2, titel: 'Login prüfen', typ: 'security', status: 'fertig', start: 200, prueft: 'Login', ergebnis: 'befunde',
      weitere: [sub({ id: 's~k1', nr: 4, titel: 'Login', typ: 'umsetzen', status: 'fertig', start: 300, von: 'Login prüfen', korrektur: 1, korrekturVon: 'Login' }),
        sub({ id: 's~r2', nr: 5, titel: 'Login prüfen (Runde 2)', typ: 'security', status: 'fertig', start: 400, prueft: 'Login', runde: 2, ergebnis: 'ok' })] }) },
    { role: 'tool', id: 'r', ok: true, output: 'Bericht', sub: sub({ nr: 3, titel: 'Login reviewen', typ: 'reviewer', status: 'fertig', start: 500, prueft: 'Login', ergebnis: 'ok' }) },
  ]);
  const log = m.workflowOf(m.agentsOf(model)).log.map((l) => `${l.from} → ${l.to}: ${l.text}`);
  assert.deepEqual(log, [
    'Orchestrator → Worker «Login»: Auftrag',
    '«Login» → Security: zur Prüfung',
    'Security → «Login»: Befunde, bitte beheben',
    '«Login» → Security: korrigiert',
    '«Login» → Security: zur Prüfung (Runde 2)',
    'Security → Orchestrator: ok',
    '«Login» → Reviewer: zur Prüfung',
    'Reviewer → Orchestrator: ok',
  ]);
});
