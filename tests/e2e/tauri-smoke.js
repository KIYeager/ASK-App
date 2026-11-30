// End-to-End-Test der gebauten Tauri-App unter Windows (aus der Fork «ASK 2», ENTSCHEIDE E98): startet ASK.exe
// gegen den Nachbau von ASK (mock-ask.js) und steuert die Oberfläche über das DevTools-Protokoll von WebView2.
// Prüft Start, Terminal, einen Auftrag mit Befehl und Datei und die Funktionen aus der Fork: Lernmodus,
// Abgabe-Check, mehrere Fragen in einer Karte, Steuern, /review, Ziel-Prüfer mit Absage, Vorschau vor Dateiänderung,
// eine Datei zurücksetzen, geplante Aufgabe, /loop.
//
// Aufruf: node tests/e2e/tauri-smoke.js <pfad zu ask.exe> [testordner]
// Sichert vorhandene Einstellungen in %APPDATA%\ASK und stellt sie am Ende wieder her.
const fs = require('node:fs');
const os = require('node:os');
const http = require('node:http');
const path = require('node:path');
const { spawn, execFileSync } = require('node:child_process');

const exe = path.resolve(process.argv[2] || '');
const base = process.argv[3] || path.join(os.homedir(), 'ASK-Test-smoke');
const appData = path.join(process.env.APPDATA || os.homedir(), 'ASK');
const settingsFile = path.join(appData, 'einstellungen.json');
const scheduleFile = path.join(appData, 'geplant.json');
const workdir = path.join(base, 'projekt');
const mockPort = 18700 + Math.floor(Math.random() * 90);
const mockUrl = `http://127.0.0.1:${mockPort}`;
const debugPort = 9334;
const checks = [];
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const isUi = (u) => /^https?:\/\/tauri\.localhost\//.test(String(u)) || /^tauri:\/\//.test(String(u));

function check(name, ok, detail = '') {
  checks.push({ name, ok: !!ok, detail });
  console.log(`${ok ? 'OK    ' : 'FEHLER'} ${name}${!ok && detail ? `\n       ${String(detail).slice(0, 600)}` : ''}`);
}

async function until(label, fn, timeout = 60000) {
  const end = Date.now() + timeout;
  let last;
  while (Date.now() < end) {
    try { last = await fn(); if (last) return last; } catch (e) { if (e.fatal) throw e; last = e.message; }
    await wait(400);
  }
  throw new Error(`Zeitüberschreitung: ${label} (${JSON.stringify(last)?.slice(0, 300)})`);
}

function get(url) {
  return new Promise((resolve, reject) => {
    http.get(url, (res) => {
      let b = '';
      res.on('data', (c) => { b += c; });
      res.on('end', () => resolve({ status: res.statusCode, body: b }));
    }).on('error', reject);
  });
}
const mock = async (p) => JSON.parse((await get(`${mockUrl}${p}`)).body);

let socket = null;
let seq = 0;
const waiting = new Map();
async function connect() {
  const targets = JSON.parse((await get(`http://127.0.0.1:${debugPort}/json/list`)).body);
  const target = targets.find((t) => t.type === 'page' && isUi(t.url));
  if (!target) throw new Error(`Oberfläche nicht gefunden: ${targets.map((t) => t.url).join(', ')}`);
  socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((r, j) => { socket.onopen = r; socket.onerror = j; });
  socket.onmessage = (m) => {
    const msg = JSON.parse(m.data);
    const w = waiting.get(msg.id);
    if (!w) return;
    waiting.delete(msg.id);
    if (msg.result?.exceptionDetails) w.reject(new Error(msg.result.exceptionDetails.exception?.description || msg.result.exceptionDetails.text));
    else w.resolve(msg.result?.result?.value);
  };
}
// Ausdruck in der Oberfläche auswerten (awaitPromise), Ergebnis als Wert
function ui(expression) {
  return new Promise((resolve, reject) => {
    const id = ++seq;
    waiting.set(id, { resolve, reject });
    socket.send(JSON.stringify({ id, method: 'Runtime.evaluate', params: { expression, awaitPromise: true, returnByValue: true } }));
    setTimeout(() => { if (waiting.delete(id)) reject(new Error(`Keine Antwort auf ${expression.slice(0, 80)}`)); }, 30000);
  });
}
const api = (call) => ui(`(async () => await window.ask.${call})()`);
const state = () => api('getState()');
const transcript = () => api('chatTranscript()');
const idle = () => until('Auftrag fertig', async () => !(await state()).chat?.running, 90000);
const lastAssistant = async () => ((await transcript()).items || []).filter((i) => i.role === 'assistant' && i.content).pop()?.content || '';
async function newChat() {
  await api('chatNew()');
  await until('leerer Chat', async () => ((await transcript()).items || []).length === 0, 10000);
}
async function run(name, fn) {
  try { await fn(); } catch (e) { check(name, false, e.stack || e.message); }
}

async function main() {
  if (!fs.existsSync(exe)) throw new Error(`ASK.exe nicht gefunden: ${exe}`);
  const backup = fs.existsSync(settingsFile) ? fs.readFileSync(settingsFile) : null;
  const scheduleBackup = fs.existsSync(scheduleFile) ? fs.readFileSync(scheduleFile) : null;
  fs.mkdirSync(appData, { recursive: true });
  fs.rmSync(base, { recursive: true, force: true });
  fs.mkdirSync(workdir, { recursive: true });
  fs.writeFileSync(path.join(workdir, 'arbeit.txt'), 'Meine Arbeit mit einem Fehler im Satz.\n');
  fs.writeFileSync(settingsFile, JSON.stringify({ askUrl: mockUrl, folder: workdir, recent: [workdir], projects: [{ folder: workdir, name: 'Smoke', color: '#0082B4' }],
    warningAccepted: true, sidebarOpen: true, port: 0, mode: 'auto', approvals: 'heikel', prefs: { tourDone: true, notify: false } }));
  fs.rmSync(scheduleFile, { force: true });
  const server = spawn(process.execPath, [path.join(__dirname, 'mock-ask.js'), String(mockPort), 'angemeldet'], { stdio: 'ignore' });
  await wait(500);
  // Ausgabe der App mitschreiben: Scheitert der Start, steht hier, warum
  const appLog = path.join(base, 'app.log');
  const out = fs.openSync(appLog, 'a');
  const app = spawn(exe, [], { stdio: ['ignore', out, out], env: { ...process.env, ASK_NO_UPDATES: '1', ASK_TEST_SCRIPT: '1', ASK_DEVTOOLS_PORT: String(debugPort), RUST_BACKTRACE: '1' } });
  let exited = null;
  app.on('exit', (code) => { exited = code ?? 'Signal'; });
  try {
    await until('DevTools der Oberfläche', async () => {
      if (exited !== null) throw Object.assign(new Error(`ASK hat sich beendet (Code ${exited})`), { fatal: true });
      await connect();
      return true;
    }, 120000).catch((e) => { throw new Error(`${e.message}\nAusgabe der App:\n${fs.existsSync(appLog) ? fs.readFileSync(appLog, 'utf8').slice(-4000) : '(leer)'}`); });
    await until('window.ask', () => ui('typeof window.ask?.getState === "function"'), 60000);
    check('App startet, Oberfläche lädt', true);
    await until('bei ASK angemeldet', async () => (await state()).ask?.state === 'angemeldet', 90000);
    check('Beim Nachbau von ASK angemeldet', true);
    await until('Terminal läuft', async () => (await state()).terminal?.state === 'läuft', 120000);
    check('Terminal läuft', true);

    await run('Auftrag mit Befehl und Datei', async () => {
      await newChat();
      await api('chatSend("Bitte teste die Werkzeuge")');
      await idle();
      const done = (await lastAssistant()).startsWith('Fertig');
      check('Auftrag: Befehl im Terminal, Datei geschrieben, Schlussantwort', done && fs.existsSync(path.join(workdir, 'ausgabe', 'bericht.txt')), await lastAssistant());
    });

    await run('Einzelne Datei ansehen und zurücksetzen', async () => {
      const t = await transcript();
      const turn = (t.items || []).filter((i) => i.role === 'user' && i.snapshot && i.changes).pop();
      if (!turn) throw new Error('kein Auftrag mit Änderungen');
      const rel = (turn.changes.added || []).find((p) => /bericht\.txt$/.test(p)) || 'ausgabe/bericht.txt';
      const d = await api(`chatFileDiff(${JSON.stringify(turn.snapshot)}, ${JSON.stringify(rel)})`);
      check('Änderung ansehen zeigt die neue Zeile', d?.ok && /\+ Inhalt des Berichts/.test(d.diff || ''), JSON.stringify(d));
      const r = await api(`chatRevertFile(${JSON.stringify(turn.snapshot)}, ${JSON.stringify(rel)})`);
      check('Nur diese Datei zurückgesetzt (neue Datei gelöscht)', r?.ok && !fs.existsSync(path.join(workdir, rel)), JSON.stringify(r));
    });

    await run('/review', async () => {
      const r = await api('chatReview("Vollständigkeit")');
      if (!r?.ok) throw new Error(JSON.stringify(r));
      await until('Prüfung im Chat', async () => ((await transcript()).items || []).some((i) => i.role === 'btw' && i.kind === 'review' && /Urteil/.test(i.answer || '')), 60000);
      const j = (await mock('/__mock/judge')).filter((x) => x.kind === 'review').pop();
      check('/review: Prüfer ohne Verlauf, nur lesende Werkzeuge, Karte im Chat', j && j.task.includes('Bitte teste die Werkzeuge') && !j.tools.includes('write_file') && !j.tools.includes('run_command'), JSON.stringify(j));
    });

    await run('Subagents', async () => {
      await newChat();
      await api('chatSend("Teilaufgaben test")');
      await idle();
      const items = (await transcript()).items || [];
      const subs = items.filter((i) => i.role === 'tool' && i.sub);
      check('Subagents: zwei Berichte im festen Aufbau, Stand gespeichert', subs.length === 2 && subs.every((i) => i.sub.status === 'fertig' && /## Geänderte Dateien\nkeine/.test(i.output || '')), JSON.stringify(subs.map((i) => i.sub)));
      check('Subagents: Reiter «Agents» mit zwei Karten', await ui('document.querySelectorAll(".agent-card").length === 2 && document.querySelector("#tab-agents") !== null'));
      check('Subagents: Schlussantwort vom Haupt-Agenten', /passen zusammen/.test(await lastAssistant()));
    });

    await run('Subagents umsetzen', async () => {
      await newChat();
      await api('chatSend("Umsetzen test")');
      await idle();
      const sub = ((await transcript()).items || []).find((i) => i.role === 'tool' && i.sub);
      check('Umsetzen: eigene Datei geschrieben, fremde abgelehnt, Bericht mit echter Datei',
        fs.existsSync(path.join(workdir, 'teil.txt')) && !fs.existsSync(path.join(workdir, 'fremd.txt')) && /## Geänderte Dateien\n- teil\.txt/.test(sub?.output || ''), JSON.stringify(sub));
    });

    await run('Absprache', async () => {
      await newChat();
      await api('chatSend("Absprache test")');
      await idle();
      const items = (await transcript()).items || [];
      const check2 = items.find((i) => i.role === 'tool' && i.sub?.prueft === 'Datei');
      const rounds = (check2?.sub?.weitere || []).map((x) => x.id.split('~')[1]);
      check('Absprache: Security findet etwas, der Worker bessert nach, zweite Runde ok',
        fs.readFileSync(path.join(workdir, 'sicher.txt'), 'utf8') === 'sicher' && /^\[Absprache mit «Datei»: ok nach 1 Korrektur\]/.test(check2?.output || '') && rounds.join(',') === 'k1,r2',
        JSON.stringify({ out: check2?.output, rounds }));
    });

    await run('ASK Code', async () => {
      await newChat();
      await api('chatSend("Code-Sitzung test", [], [], { code: true })');
      // «Nachfragen» ist der Anfangsmodus: vor dem Befehl kommt eine Rückfrage
      await until('Rückfrage in ASK Code', () => ui('!!document.querySelector(".msg.approval.open")'), 60000);
      await ui(`(() => { const b = [...document.querySelectorAll(".msg.approval.open button")].find((x) => x.textContent === "Alle in diesem Auftrag"); b.click(); return true; })()`);
      await idle();
      check('ASK Code: «Nachfragen» fragt vor dem Befehl, danach fertig', (await lastAssistant()) === 'Code geprüft.', await lastAssistant());
      const req = (await mock('/__mock/chatlog')).filter((c) => /code-sitzung test/i.test(c.lastUser || '')).pop();
      check('ASK Code: eigener Abschnitt im Systemprompt, keine Docs und Bilder', req && req.system.includes('# ASK Code') && !req.tools.some((t) => t.startsWith('doc_') || t === 'bild_erstellen'), JSON.stringify(req?.tools));
      check('ASK Code: Chat ist Code-Sitzung', (await state()).chat?.code === true, JSON.stringify((await state()).chat));
    });

    await run('Hooks', async () => {
      const file = path.join(workdir, '.ask', 'hooks.json');
      fs.mkdirSync(path.dirname(file), { recursive: true });
      fs.writeFileSync(file, JSON.stringify({ nach: [{ werkzeug: 'write_file', befehl: 'echo nach-hook {pfad}' }], ende: ['echo ende-hook'] }));
      await api('setSettings({ codeMode: "dateien" })');
      try {
        await newChat();
        await api('chatSend("Hooks test", [], [], { code: true })');
        // Neue hooks.json: zuerst bestätigen
        await until('Rückfrage zu den Hooks', () => ui('/Hooks dieses Projekts/.test(document.querySelector(".app-ask h1")?.textContent || "")'), 60000);
        const shown = await ui('document.querySelector(".app-ask-text")?.textContent || ""');
        await ui(`(() => { const b = [...document.querySelectorAll(".app-ask .actions button")].find((x) => x.textContent === "Ja"); b.click(); return true; })()`);
        await idle();
        const tool = ((await transcript()).items || []).find((i) => i.role === 'tool' && /\[Hook nach\]/.test(i.output || i.display || ''));
        const chat = (await mock('/__mock/chatlog')).filter((c) => /hooks test/i.test(c.lastUser || '')).length;
        check('Hooks: Bestätigung zeigt die Befehle, «nach» beim Schritt, Schlussantwort', /echo nach-hook/.test(shown) && !!tool && (await lastAssistant()) === 'Mit Hooks geschrieben.' && chat === 2,
          JSON.stringify({ shown, tool, chat }));
      } finally {
        fs.rmSync(file, { force: true });
        await api('setSettings({ codeMode: "nachfragen" })');
      }
    });

    await run('Gruppen', async () => {
      const r = await api('groupsCreate("E2E Gruppe", [])');
      if (!r?.ok) throw new Error(JSON.stringify(r));
      const doc = path.join(r.folder, ...String(r.doc || '').split('/'));
      const g = await mock('/__mock/groups');
      const note = g.notes[0];
      const pinned = g.channels[0]?.messages.find((m) => m.is_pinned);
      check('Gruppen: Channel, Ordner, Dokument als Note mit Protokoll, angeheftet',
        g.channels[0]?.type === 'group' && fs.existsSync(doc) && note && Object.keys(note.data?.askdoc?.logs || {}).length === 1 && pinned?.data?.ask_note === note.id,
        JSON.stringify({ r, note, pinned }));
      const sent = await api(`groupsSend(${JSON.stringify(r.group.id)}, "@ASK sag hallo")`);
      if (!sent?.ok || !sent.ask) throw new Error(JSON.stringify(sent));
      const answer = await until('Antwort von ASK in der Gruppe', async () => {
        const m = await api(`groupsMessages(${JSON.stringify(r.group.id)})`);
        return (m?.messages || []).find((x) => x.ask);
      }, 90000);
      check('Gruppen: @ASK antwortet allen im Channel', /Hallo Gruppe/.test(answer.text), JSON.stringify(answer));
      // Zurück ins Projekt der übrigen Prüfungen
      await api(`openFolder(${JSON.stringify(workdir)})`);
      await newChat();
    });

    await run('Lernmodus', async () => {
      await newChat();
      if (!(await api('chatLearn(true)'))) throw new Error('chatLearn abgelehnt');
      await api('chatSend("Lernmodus test")');
      await idle();
      const req = (await mock('/__mock/chatlog')).find((c) => /lernmodus test/i.test(c.lastUser || ''));
      check('Lernmodus: Abschnitt im Systemprompt, keine schreibenden Werkzeuge, nichts geschrieben',
        req && req.system.includes('# Lernmodus') && !req.tools.includes('write_file') && !fs.existsSync(path.join(workdir, 'loesung.py')), JSON.stringify(req?.tools));
      await api('chatLearn(false)');
    });

    await run('Abgabe-Check', async () => {
      await newChat();
      await api('chatSend("Prüfe meine Arbeit @arbeit.txt vor der Abgabe.", [], [], { check: "abgabe" })');
      await idle();
      const req = (await mock('/__mock/chatlog')).filter((c) => /vor der abgabe/i.test(c.lastUser || '')).pop();
      check('Abgabe-Check: eigener Abschnitt, nur lesend', req && req.system.includes('# Abgabe-Check') && !req.tools.includes('edit_file'), JSON.stringify(req?.tools));
    });

    await run('Mehrere Fragen', async () => {
      await newChat();
      await api('chatSend("Mehrere Fragen bitte")');
      await until('Karte mit mehreren Fragen', () => ui('!!document.querySelector(".question.multi")'), 60000);
      await ui('document.querySelector(".question.multi button.option").click()');
      await until('zweite Frage', () => ui('/Frage 2 von 2/.test(document.querySelector(".question.multi .eyebrow")?.textContent || "")'), 10000);
      await ui(`(() => { const b = [...document.querySelectorAll(".question.multi button")].find((x) => x.textContent === "Überspringen"); b.click(); return true; })()`);
      await idle();
      const tool = ((await transcript()).items || []).find((i) => i.role === 'tool' && /Welche Farbe/.test(i.output || i.display || ''));
      check('Mehrere Fragen: eine Karte, Antworten gesammelt an das Modell', (await lastAssistant()).startsWith('Danke') && (!tool || /übersprungen/.test(tool.output || tool.display || '')), await lastAssistant());
    });

    await run('Steuern', async () => {
      await newChat();
      await api('chatSend("Steuern test")');
      await until('arbeitet', async () => (await state()).chat?.running, 20000);
      await until('Befehl läuft', async () => (await mock('/__mock/chatlog')).some((c) => /steuern test/i.test(c.lastUser || '')), 20000);
      const ok = await api('chatSteer("Nimm Blau statt Grün")');
      await idle();
      const steered = (await mock('/__mock/chatlog')).some((c) => /Nimm Blau statt Grün/.test(c.lastUser || ''));
      check('Steuern: Nachricht kommt beim nächsten Schritt an, ohne Stopp', ok && steered && (await lastAssistant()).includes('Blau'), await lastAssistant());
    });

    await run('Ziel-Prüfer', async () => {
      await newChat();
      await api('chatGoal("Datei ziel.txt anlegen")');
      await api('chatSend("Ziel testen")');
      await idle();
      const s = await state();
      const judged = (await mock('/__mock/judge')).filter((x) => x.kind === 'ziel');
      check('Ziel-Prüfer: erst «noch nicht», dann erreicht', judged.length === 2 && s.chat?.goal?.done && fs.existsSync(path.join(workdir, 'ziel.txt')), JSON.stringify({ judged: judged.length, goal: s.chat?.goal }));
      await api('chatGoal("")');
    });

    await run('Vorschau vor Dateiänderung', async () => {
      await api('setSettings({ approveFiles: true })');
      await newChat();
      await api('chatSend("Bitte teste die Werkzeuge")');
      await until('Rückfrage mit Vorschau', () => ui('!!document.querySelector(".approval-diff .diff-view")'), 60000);
      const text = await ui('document.querySelector(".approval-diff .diff-view").textContent');
      await ui(`(() => { const b = [...document.querySelectorAll(".msg.approval.open button")].find((x) => x.textContent === "Alle in diesem Auftrag"); b.click(); return true; })()`);
      await idle();
      check('Rückfrage zeigt + und −, «Alle in diesem Auftrag» erlaubt', /\+ Inhalt des Berichts/.test(text) && fs.existsSync(path.join(workdir, 'ausgabe', 'bericht.txt')), text);
      await api('setSettings({ approveFiles: false })');
    });

    await run('/loop', async () => {
      await newChat();
      const r = await api('chatLoop("10m", "Bitte teste die Werkzeuge")');
      if (!r?.ok) throw new Error(JSON.stringify(r));
      await until('erster Lauf', async () => (await state()).chat?.loop?.runs === 1, 20000);
      await idle();
      await api('chatLoopStop()');
      check('/loop: erster Lauf sofort, /loop aus beendet', !(await state()).chat?.loop, JSON.stringify((await state()).chat?.loop));
    });

    await run('Geplante Aufgabe', async () => {
      const saved = await api(`scheduleSave(${JSON.stringify({ name: 'Smoke', auftrag: 'Bitte teste die Werkzeuge', ordner: workdir, art: 'intervall', minuten: 60 })})`);
      if (!saved?.ok) throw new Error(JSON.stringify(saved));
      const r = await api(`scheduleRun(${JSON.stringify(saved.task.id)})`);
      if (!r?.ok) throw new Error(JSON.stringify(r));
      const groups = await until('Chat «Geplant: Smoke»', async () => {
        const g = await api('chatGroups()');
        return g.some((x) => (x.chats || []).some((c) => c.title === 'Geplant: Smoke')) && g;
      }, 60000);
      await until('geplanter Lauf fertig', async () => !((await state()).running || []).length, 90000);
      check('Geplante Aufgabe: Lauf in einem neuen Chat «Geplant: …»', !!groups);
    });
  } finally {
    const failed = checks.filter((c) => !c.ok);
    console.log(`\n${checks.length - failed.length} von ${checks.length} Prüfungen bestanden.`);
    if (failed.length || !checks.length) {
      try { console.log(`\nAusgabe der App (Ende):\n${fs.readFileSync(appLog, 'utf8').slice(-6000)}`); } catch { /* keine */ }
    }
    try { socket?.close(); } catch { /* egal */ }
    try { execFileSync('taskkill', ['/PID', String(app.pid), '/T', '/F'], { stdio: 'ignore' }); } catch { app.kill(); }
    server.kill();
    await wait(1000);
    if (backup) fs.writeFileSync(settingsFile, backup); else fs.rmSync(settingsFile, { force: true });
    if (scheduleBackup) fs.writeFileSync(scheduleFile, scheduleBackup); else fs.rmSync(scheduleFile, { force: true });
    process.exitCode = failed.length || !checks.length ? 1 : 0;
  }
}

main().catch((e) => { console.error(e); process.exitCode = 1; });
