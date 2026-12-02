import { memo, useEffect, useRef, useState } from 'react';
import Icon, { TOOL_ICONS } from './Icon.jsx';
import Markdown from './Markdown.jsx';
import AnswerText from './UiBlocks.jsx';
import { groupTitle, joinAnswers, statsText } from '../lib/chatModel.mjs';
import { baseName, extOf, fileBadge, fileUrl } from '../lib/format.js';
import { parseSourceLink } from '../lib/md.mjs';
import { errorDetails, errorHelp } from '../lib/errorHelp.mjs';
import { api } from '../api.js';

// ---------- Eingabe der Person ----------

function Attachments({ list, ctx }) {
  if (!list?.length) return null;
  return (
    <div className="attachments">
      {list.map((a) => (a.image
        ? <img key={a.path} className="attach-thumb" src={fileUrl(a.path)} alt={a.name} title={a.path} onClick={() => ctx.openFile(a.path)} />
        : (
          <button key={a.path} type="button" className="attach-chip" title={a.path} onClick={() => ctx.openFile(a.path)}>
            <span className={`badge ext-${extOf(a.name)}`}>{fileBadge(a.name)}</span><span className="name">{a.name}</span>
          </button>
        )))}
    </div>
  );
}

function UserMessage({ entry, ctx, editable, last }) {
  // Nachsehen (E119): ASK sieht selbst nach, wie geplant; keine Eingabe der Person, darum ohne Bearbeiten
  if (entry.checkin) {
    const at = entry.checkin.um ? new Date(entry.checkin.um).toLocaleTimeString('de-CH', { hour: '2-digit', minute: '2-digit' }) : '';
    return (
      <div className="msg checkin">
        <Icon name="history" size={13} /> <span className="muted">ASK sieht nach{at ? ` (geplant für ${at}${entry.checkin.verspaetet ? ', verspätet' : ''})` : ''}:</span> <span className="checkin-text">{entry.text}</span>
      </div>
    );
  }
  return (
    <div className="msg user">
      <div className="bubble">
        {entry.text ? <div className="text">{entry.text}</div> : null}
        <Attachments list={entry.attachments} ctx={ctx} />
      </div>
      {editable ? (
        // Jede Eingabe, nur ohne laufenden Auftrag (E36; frühere Nachrichten aus der Fork). Bei einer früheren
        // Nachricht fallen die späteren Aufträge weg; ASK fragt vorher.
        <div className="user-actions">
          <button type="button" className="ghost-btn user-edit" title={last ? 'Die Nachricht zurücknehmen und im Eingabefeld ändern' : 'Ab hier neu beginnen: Die Nachricht kommt ins Eingabefeld, spätere Aufträge fallen weg'} onClick={() => ctx.editLast(false, last ? undefined : entry.time)}>
            <Icon name="pen" size={13} /> Bearbeiten
          </button>
          <button type="button" className="ghost-btn user-resend" title="Nochmals erzeugen, mit dem Modell und Denkaufwand, die unten gewählt sind" disabled={!!ctx.blocker} onClick={() => ctx.editLast(true, last ? undefined : entry.time)}>
            <Icon name="reload" size={13} /> Neu erzeugen
          </button>
        </div>
      ) : null}
    </div>
  );
}

// ---------- Arbeitsschritte ----------

function Detail({ entry, hidden }) {
  const out = String(entry.progress || entry.output || '').replace(/\s+$/, '');
  return (
    <div className="details" hidden={hidden}>
      {entry.detail && entry.name === 'run_command' ? <pre className="cmd">{entry.detail}</pre> : null}
      {entry.tasks?.length ? (
        <ul className="todo">
          {entry.tasks.map((t, i) => <li key={i} className={t.status}>{{ erledigt: '☒', in_arbeit: '▸', offen: '☐' }[t.status] || '☐'} {t.titel}</li>)}
        </ul>
      ) : out ? (
        <pre className="out">
          {entry.name === 'edit_file'
            ? out.split('\n').map((l, i) => <span key={i} className={l.startsWith('+ ') ? 'add' : l.startsWith('- ') ? 'del' : ''}>{l}{'\n'}</span>)
            : out}
        </pre>
      ) : null}
    </div>
  );
}

// Bild aus dem Arbeitsordner; lädt es nicht (Datei eben erst geschrieben und unter Windows kurz gesperrt),
// bis zu dreimal mit neuer Adresse nachladen, statt ein kaputtes Bild stehen zu lassen
// Fehler im Chat mit kurzer Hilfe in einfachen Worten und «Details kopieren» (ENTSCHEIDE E69)
function ErrorRow({ text, ctx }) {
  const help = errorHelp(text);
  const [copied, setCopied] = useState(false);
  return (
    <div className="msg error">
      <Icon name="alert" size={14} />
      <div className="error-body">
        <span>{text}</span>
        {help ? (
          <div className="error-help">
            <strong>{help.title}</strong>
            <ol>{help.steps.map((s) => <li key={s}>{s}</li>)}</ol>
          </div>
        ) : null}
        <button type="button" className="btn small error-copy" onClick={() => { ctx.copy(errorDetails(text, ctx.state)); setCopied(true); setTimeout(() => setCopied(false), 1500); }}>
          {copied ? 'Kopiert' : 'Details kopieren'}
        </button>
      </div>
    </div>
  );
}

// Bild aus dem Projekt: zuerst über das Protokoll askfile, bei Fehlern mehrmals neu (eine eben geschriebene Datei
// kann kurz gesperrt sein, etwa vom Virenschutz), zuletzt als data:-Adresse direkt vom Hauptprozess
function Shot({ p, big, ctx }) {
  const [tries, setTries] = useState(0);
  const [stamp] = useState(() => Date.now());
  const [data, setData] = useState('');
  const fail = () => {
    if (tries < 4) { setTimeout(() => setTries((t) => t + 1), 500 * (tries + 1)); return; }
    if (!data) api().fileData?.(p).then((url) => { if (url) setData(url); }).catch(() => {});
  };
  return (
    <img src={data || fileUrl(p, `${stamp}-${tries}`)} alt={big ? baseName(p) : ''} title={`${p} · klicken für die Vorschau`}
      onClick={(e) => { e.stopPropagation(); ctx.openFile(p); }} onLoad={ctx.onMediaLoad} onError={fail} />
  );
}

function Shots({ images, big, ctx }) {
  if (!images?.length) return null;
  return (
    <div className={big ? 'shots big' : 'shots'}>
      {images.map((p) => <Shot key={p} p={p} big={big} ctx={ctx} />)}
    </div>
  );
}

const ToolRow = memo(function ToolRow({ entry, ctx }) {
  const [open, setOpen] = useState(false);
  const expanded = open || ctx.verbose;
  const state = entry.ok === null ? 'running' : entry.ok === false ? 'bad' : 'ok';
  const summary = entry.ok === null ? (lastLine(entry.progress) || 'läuft …') : entry.summary;
  return (
    <div className={`msg tool ${state}${expanded ? ' expanded' : ''}`}>
      <button type="button" className="call" onClick={() => { if (!window.getSelection()?.toString()) setOpen(!open); }} title="Klicken für Details (Ctrl+O: alle)">
        <span className="ic"><Icon name={TOOL_ICONS[entry.name] || 'spark'} /></span>
        <span className="name">{entry.label}</span>
        {entry.detail ? <span className="arg">{entry.detail}</span> : null}
        <span className="result">{state === 'running' ? <span className="spin" aria-hidden="true" /> : null}<span className="res">{summary}</span></span>
      </button>
      <Shots images={entry.images} big={entry.name === 'bild_erstellen'} ctx={ctx} />
      <Detail entry={entry} hidden={!expanded} />
    </div>
  );
});

function lastLine(text) {
  return String(text || '').split('\n').map((l) => l.trim()).filter(Boolean).pop() || '';
}

function GroupRow({ step, ctx }) {
  const [open, setOpen] = useState(false);
  const entries = step.entries;
  const running = entries.some((e) => e.ok === null);
  const fails = entries.filter((e) => e.ok === false);
  const expanded = open || ctx.verbose;
  return (
    <div className={`msg tool group ${running ? 'running' : fails.length ? 'bad' : 'ok'}${expanded ? ' expanded' : ''}`}>
      <button type="button" className="call" onClick={() => setOpen(!open)}>
        <span className="ic"><Icon name="read" /></span>
        <span className="name">{groupTitle(entries)}</span>
        <span className="arg">{entries.map((e) => e.detail).filter(Boolean).join(', ')}</span>
        <span className="result">{running ? <span className="spin" aria-hidden="true" /> : null}
          <span className="res">{running ? 'läuft …' : fails.length ? `${fails.length} fehlgeschlagen` : ''}</span></span>
      </button>
      {(
        <div className="details" hidden={!expanded}>
          {entries.map((e) => (
            <div key={e.key} className={`sub${e.ok === false ? ' bad' : ''}`}>
              <span className="name">{e.label}</span> <span className="arg">{e.detail}</span>
              <span className="subsum"> · {e.ok === null ? 'läuft …' : e.summary}</span>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

function Thought({ entry, ctx }) {
  return (
    <div className="msg thought">
      {entry.reasoning ? <Reasoning text={entry.reasoning} verbose={ctx.verbose} live={!entry.done} /> : null}
      {String(entry.text || '').trim() ? <AnswerText text={entry.text} ctx={ctx} /> : null}
    </div>
  );
}

// Gedanken des Modells (E104): immer als Zeile «Gedanken» zum Aufklappen; solange das Modell noch denkt, offen und
// live mit «Denkt nach …», danach zu (mit Ctrl+O offen). Ein Klick der Person gilt, bis sie wieder klickt.
function Reasoning({ text, verbose, live }) {
  const [userOpen, setUserOpen] = useState(null);
  const open = userOpen ?? (verbose || !!live);
  const pre = useRef(null);
  useEffect(() => { if (live && open && pre.current) pre.current.scrollTop = pre.current.scrollHeight; }, [text, live, open]);
  return (
    <details className={`thinking${live ? ' live' : ''}`} open={open}>
      <summary onClick={(e) => { e.preventDefault(); setUserOpen(!open); }}>
        <Icon name="spark" size={13} /> {live ? 'Denkt nach …' : 'Gedanken'}
      </summary>
      <pre ref={pre}>{text}</pre>
    </details>
  );
}

function WorkCard({ turn, ctx }) {
  const [userOpen, setUserOpen] = useState(null);
  // Eingeklappt ab vier Schritten, sobald der Auftrag fertig ist; Ctrl+O klappt alles auf
  // «Schritte offen zeigen» (E97); in ASK Code (E102) immer offen, jeder Schritt eine Zeile wie in Claude Code
  const auto = turn.running || turn.toolCount < 4 || turn.pending || ctx.verbose || !!ctx.state?.prefs?.stepsOpen || ctx.state?.prefs?.view === 'code';
  const open = userOpen ?? auto;
  const parts = [];
  if (turn.toolCount) parts.push(`${turn.toolCount} ${turn.toolCount === 1 ? 'Arbeitsschritt' : 'Arbeitsschritte'}`);
  else parts.push('Überlegungen');
  if (turn.failed) parts.push(`${turn.failed} fehlgeschlagen`);
  return (
    <div className={`work${open ? ' open' : ''}${turn.running ? ' running' : ''}`}>
      <button type="button" className="work-head msg fold" onClick={() => setUserOpen(!open)} aria-expanded={open}>
        <span className={`state ${turn.running ? 'run' : turn.failed ? 'bad' : 'ok'}`}>
          {turn.running ? <span className="spin" aria-hidden="true" /> : <Icon name={turn.failed ? 'alert' : 'check'} size={15} />}
        </span>
        <span className="title">{turn.running ? 'Arbeitet' : parts[0]}</span>
        {turn.running ? <span className="muted">{parts[0]}</span> : parts.slice(1).map((p) => <span key={p} className="muted">· {p}</span>)}
        <span className="chev"><Icon name={open ? 'chevDown' : 'chevRight'} size={15} /></span>
      </button>
      <div className="work-body" hidden={!open}>
          {turn.steps.map((s) => {
            if (s.type === 'tool') return <ToolRow key={s.entry.key} entry={s.entry} ctx={ctx} />;
            if (s.type === 'group') return <GroupRow key={s.key} step={s} ctx={ctx} />;
            if (s.type === 'approval') return <Approval key={s.entry.key} entry={s.entry} ctx={ctx} />;
            if (s.type === 'question') return <Question key={s.entry.key} entry={s.entry} ctx={ctx} />;
            if (s.type === 'auto' && s.entry.steer) return <div key={s.entry.key} className="msg steer"><Icon name="chat" size={13} /> <span className="muted">Du, während ASK arbeitet:</span> {s.entry.steer}</div>;
            if (s.type === 'auto') return <div key={s.entry.key} className="msg notice auto"><Icon name="reload" size={13} /> Weiter am Ziel …</div>;
            return <Thought key={s.entry.key} entry={s.entry} ctx={ctx} />;
          })}
      </div>
      {/* Eingeklappt: erstellte Bilder bleiben sichtbar */}
      {!open ? <CollapsedImages turn={turn} ctx={ctx} /> : null}
    </div>
  );
}

function CollapsedImages({ turn, ctx }) {
  const big = turn.steps.filter((s) => s.type === 'tool' && s.entry.name === 'bild_erstellen' && s.entry.images?.length);
  if (!big.length) return null;
  return <div className="work-images">{big.map((s) => <Shots key={s.entry.key} images={s.entry.images} big ctx={ctx} />)}</div>;
}

// ---------- Antwort und was danach kommt ----------

function Answer({ entry, streaming, ctx }) {
  const [copied, setCopied] = useState(false);
  return (
    <div className={`msg assistant${streaming ? ' streaming' : ''}`}>
      {entry.reasoning ? <Reasoning text={entry.reasoning} verbose={ctx.verbose} live={streaming && !String(entry.text || '').trim()} /> : null}
      <AnswerText text={entry.text} streaming={streaming} ctx={ctx} />
      {!streaming ? (
        <div className="msg-actions">
          <button type="button" className="copy ghost-btn" data-text={entry.text}
            onClick={() => { ctx.copy(entry.text); setCopied(true); setTimeout(() => setCopied(false), 1500); }}>
            <Icon name={copied ? 'check' : 'copy'} size={14} /> {copied ? 'Kopiert' : 'Kopieren'}
          </button>
        </div>
      ) : null}
    </div>
  );
}

function Sources({ entry, ctx }) {
  const host = (url) => { try { return new URL(url).hostname.replace(/^www\./, ''); } catch { return ''; } };
  // Unterlagen aus dem Ordner «Quellen» (E84) und Webseiten getrennt
  const list = entry.sources.slice(0, 10);
  const docs = list.filter((s) => parseSourceLink(s.url));
  const web = list.filter((s) => /^https?:/i.test(s.url));
  return (
    <div className="msg sources">
      {docs.length ? (
        <>
          <div className="label"><Icon name="book" size={14} /> {docs.length} {docs.length === 1 ? 'Unterlage' : 'Unterlagen'}</div>
          <ol>
            {docs.map((s) => {
              const ref = parseSourceLink(s.url);
              return (
                <li key={s.url}><a href={s.url} className="quelle" title={`${ref.path}${ref.seite ? `, S. ${ref.seite}` : ''}`} onClick={(e) => { e.preventDefault(); ctx.openLink(s.url); }}>{s.title || baseName(ref.path)}</a>
                  <span className="host"> · {baseName(ref.path)}</span></li>
              );
            })}
          </ol>
        </>
      ) : null}
      {web.length ? (
        <>
          <div className="label"><Icon name="globe" size={14} /> {web.length} {web.length === 1 ? (docs.length ? 'Webquelle' : 'Quelle') : (docs.length ? 'Webquellen' : 'Quellen')}</div>
          <ol>
            {web.map((s) => (
              <li key={s.url}><a href={s.url} title={s.url} onClick={(e) => { e.preventDefault(); ctx.openLink(s.url); }}>{s.title || host(s.url)}</a>
                <span className="host"> · {host(s.url)}</span></li>
            ))}
          </ol>
        </>
      ) : null}
    </div>
  );
}

// Eine Datei unter einem Auftrag (aus der Fork): Änderung ansehen, nur diese Datei zurücksetzen
function ChangedFile({ path, kind, snapshot, reverted, canRevert, ctx }) {
  const [diff, setDiff] = useState(null);
  const [busy, setBusy] = useState(false);
  const show = async () => {
    if (diff) { setDiff(null); return; }
    let res;
    try { res = await api().chatFileDiff(snapshot, path); } catch (err) { res = { ok: false, reason: err?.message || String(err) }; }
    setDiff(res?.ok ? res : { error: res?.reason || 'Die Änderung lässt sich nicht zeigen.' });
  };
  const revert = async () => {
    setBusy(true);
    let res;
    try { res = await api().chatRevertFile(snapshot, path); } catch (err) { res = { ok: false, reason: err?.message || String(err) }; }
    setBusy(false);
    if (!res?.ok) ctx.notice?.(res?.reason || 'Nicht zurückgesetzt.');
    else { setDiff(null); ctx.reload?.(); }
  };
  return (
    <li className={`changed-file ${kind}${reverted ? ' reverted' : ''}`}>
      <span className={`mark ${kind}`}>{{ neu: 'neu', geaendert: 'geändert', geloescht: 'gelöscht' }[kind]}</span>
      <button type="button" className="fname" onClick={() => ctx.openFile(path)} disabled={kind === 'geloescht'}>{path.replaceAll('\\', '/')}</button>
      {reverted ? <span className="muted">zurückgesetzt</span> : (
        <span className="cf-actions">
          <button type="button" className="ghost-btn" onClick={show}>{diff ? 'Ausblenden' : 'Änderung ansehen'}</button>
          {canRevert ? <button type="button" className="ghost-btn" disabled={busy} title="Nur diese Datei auf den Stand vor dem Auftrag zurücksetzen" onClick={revert}><Icon name="undo" size={12} /> Zurücksetzen</button> : null}
        </span>
      )}
      {diff ? (diff.error ? <div className="btw-error">{diff.error}</div>
        : diff.binary ? <div className="muted">Keine Textdatei, der Vergleich geht hier nicht.</div>
          : <DiffView diff={diff.diff || '(keine Änderung mehr)'} />) : null}
    </li>
  );
}

function Changes({ entry, ctx }) {
  const c = entry.changes;
  const [open, setOpen] = useState(false);
  const [changed, added, removed] = c.counts || [c.changed.length, c.added.length, c.removed.length];
  const parts = [];
  if (added) parts.push(`${added} neu`);
  if (changed) parts.push(`${changed} geändert`);
  if (removed) parts.push(`${removed} gelöscht`);
  const names = [...c.added, ...c.changed, ...c.removed];
  const title = [...c.changed.map((f) => `geändert: ${f}`), ...c.added.map((f) => `neu: ${f}`), ...c.removed.map((f) => `gelöscht: ${f}`)].join('\n');
  // Rückgängig geht bei jedem Auftrag mit Sicherung; bei früheren setzt es auch alles danach zurück
  const latest = ctx.undoSnapshot === entry.snapshot;
  const canUndo = !entry.undone && !!entry.snapshot && !ctx.running;
  const reverted = new Set((c.reverted || []).map((p) => String(p)));
  const rows = [...c.added.map((p) => [p, 'neu']), ...c.changed.map((p) => [p, 'geaendert']), ...c.removed.map((p) => [p, 'geloescht'])];
  return (
    <div className={`msg changes${entry.undone ? ' undone' : ''}${latest ? ' latest' : ''}${open ? ' open' : ''}`} title={open ? undefined : title}>
      <div className="changes-head">
        <Icon name="file" size={14} />
        <span className="sum">Dateien: {parts.join(', ')}</span>
        <span className="names">
          {names.slice(0, 3).map((n, i) => <span key={n}>{i ? ', ' : ''}<button type="button" className="fname" onClick={() => ctx.openFile(n)}>{baseName(n)}</button></span>)}
          {names.length > 3 ? ` und ${names.length - 3} weitere` : ''}
        </span>
        {entry.undone ? <span className="muted undone-label">rückgängig gemacht</span> : null}
        {!entry.undone && entry.snapshot ? (
          <button type="button" className="ghost-btn files-toggle" aria-expanded={open} title="Jede Datei einzeln ansehen oder zurücksetzen" onClick={() => setOpen(!open)}>
            <Icon name={open ? 'chevDown' : 'chevRight'} size={12} /> Dateien
          </button>
        ) : null}
        <button type="button" className="undo-btn ghost-btn" hidden={!canUndo} title={latest ? 'Ordner auf den Stand vor diesem Auftrag zurücksetzen' : 'Ordner auf den Stand vor diesem Auftrag zurücksetzen, mit allem danach'}
          onClick={() => ctx.undo(entry.snapshot)}>
          <Icon name="undo" size={14} /> Rückgängig
        </button>
      </div>
      {open ? (
        <ul className="changed-files">
          {rows.map(([p, kind]) => <ChangedFile key={`${kind}:${p}`} path={p} kind={kind} snapshot={entry.snapshot} reverted={reverted.has(p)} canRevert={!ctx.running} ctx={ctx} />)}
          {names.length < (changed + added + removed) ? <li className="muted">Nur die ersten 50 je Art sind aufgeführt.</li> : null}
        </ul>
      ) : null}
    </div>
  );
}

function Stats({ entry }) {
  const s = statsText(entry.list);
  if (!s) return null;
  return <div className="msg stats" title={s.title}><Icon name="spark" size={12} /> {s.text}</div>;
}

const ANSWER_TEXT = { yes: 'Erlaubt', always: 'Erlaubt für diesen Chat', task: 'Erlaubt für diesen Auftrag', no: 'Abgelehnt' };

// Vorschau einer Dateiänderung mit + und − (aus der Fork); auch für «Änderung ansehen» nach dem Auftrag
export function DiffView({ diff }) {
  return (
    <pre className="diff-view" aria-label="Vorschau der Änderung">
      {String(diff || '').split('\n').map((l, i) => (
        <span key={i} className={l.startsWith('+ ') ? 'add' : l.startsWith('- ') ? 'del' : 'same'}>{l}{'\n'}</span>
      ))}
    </pre>
  );
}

function Approval({ entry, ctx }) {
  const [hinting, setHinting] = useState(false);
  const [hint, setHint] = useState('');
  if (entry.answer) {
    return (
      <div className={`msg approval done ${entry.answer === 'no' ? 'no' : 'yes'}`}>
        <Icon name={entry.answer === 'no' ? 'close' : 'check'} size={14} />
        <span>{ANSWER_TEXT[entry.answer] || ANSWER_TEXT.yes}:</span> <span className="arg">{entry.detail || entry.title}</span>
      </div>
    );
  }
  const d = entry.diff;
  return (
    <div className="msg approval open" role="group" aria-label={entry.title}>
      <span className="ic"><Icon name="alert" size={18} /></span>
      <div className="content">
        <div className="title">{entry.title}</div>
        {entry.detail ? <code className="cmdline">{entry.detail}</code> : null}
        {entry.reason ? <div className="reason">{entry.reason}</div> : null}
        {entry.reviewed ? <div className="reviewed"><Icon name="shield" size={12} /> Von ASK geprüft</div> : null}
        {d ? (
          <div className="approval-diff">
            <div className="muted">{d.new ? 'Neue Datei' : 'Änderung'}: <span className="add-n">+{d.added}</span> <span className="del-n">−{d.removed}</span></div>
            <DiffView diff={d.diff} />
          </div>
        ) : null}
        {hinting ? (
          <form className="free" onSubmit={(e) => { e.preventDefault(); ctx.approve(entry.id, hint.trim() ? `no:${hint.trim()}` : 'no'); }}>
            <input autoFocus value={hint} onChange={(e) => setHint(e.target.value)} placeholder="Was soll ASK stattdessen tun?" aria-label="Hinweis an ASK" />
            <button type="submit" className="btn primary">Ablehnen und Hinweis senden</button>
            <button type="button" className="btn" onClick={() => setHinting(false)}>Abbrechen</button>
          </form>
        ) : (
          <div className="btns">
            <button type="button" className="btn primary" onClick={() => ctx.approve(entry.id, 'yes')}>Erlauben</button>
            <button type="button" className="btn" onClick={() => ctx.approve(entry.id, 'task')}>Alle in diesem Auftrag</button>
            <button type="button" className="btn" onClick={() => ctx.approve(entry.id, 'always')}>Immer in diesem Chat</button>
            <button type="button" className="btn" onClick={() => ctx.approve(entry.id, 'no')}>Ablehnen</button>
            <button type="button" className="btn" onClick={() => setHinting(true)}>Ablehnen mit Hinweis …</button>
          </div>
        )}
      </div>
    </div>
  );
}

// Mehrere Fragen in einer Karte (aus der Fork): nacheinander, mit Zurück und Überspringen
function MultiQuestion({ entry, ctx }) {
  const q = entry.question;
  const [step, setStep] = useState(0);
  const [answers, setAnswers] = useState(() => q.fragen.map(() => ''));
  const [picked, setPicked] = useState([]);
  const [text, setText] = useState('');
  const f = q.fragen[step];
  const last = step === q.fragen.length - 1;
  const go = (value) => {
    const next = answers.slice();
    next[step] = String(value || '').trim();
    setAnswers(next);
    setPicked([]);
    setText('');
    if (last) ctx.answer(entry.id, joinAnswers(q.fragen, next));
    else setStep(step + 1);
  };
  const back = () => { if (step > 0) { setStep(step - 1); setText(answers[step - 1] || ''); setPicked([]); } };
  const opts = f.optionen || [];
  return (
    <div className="msg question open multi" role="group" aria-label="Fragen von ASK">
      <span className="ic"><Icon name="help" size={18} /></span>
      <div className="content">
        <div className="eyebrow">ASK fragt · Frage {step + 1} von {q.fragen.length}</div>
        <div className="q">{f.frage}</div>
        {opts.length ? (
          <div className="options">
            {opts.map((o) => (f.mehrfach ? (
              <label key={o} className={`option check${picked.includes(o) ? ' on' : ''}`}>
                <input type="checkbox" checked={picked.includes(o)} onChange={() => setPicked(picked.includes(o) ? picked.filter((x) => x !== o) : [...picked, o])} />
                {o}
              </label>
            ) : (
              <button key={o} type="button" className={`option${answers[step] === o ? ' on' : ''}`} onClick={() => go(o)}>{o}</button>
            )))}
          </div>
        ) : null}
        <form className="free" onSubmit={(e) => { e.preventDefault(); go(f.mehrfach && picked.length ? [...picked, text].filter(Boolean).join(', ') : text); }}>
          <input value={text} onChange={(e) => setText(e.target.value)} placeholder={opts.length ? 'Andere Antwort …' : 'Deine Antwort …'} aria-label="Eigene Antwort" />
          <button type="submit" className="btn primary" disabled={!text.trim() && !(f.mehrfach && picked.length)}>{last ? 'Antworten' : 'Weiter'}</button>
        </form>
        <div className="btns q-nav">
          <button type="button" className="btn small" disabled={step === 0} onClick={back}>Zurück</button>
          <button type="button" className="btn small" onClick={() => go('')}>Überspringen</button>
        </div>
      </div>
    </div>
  );
}

function Question({ entry, ctx }) {
  const q = entry.question;
  if (q.open && q.fragen?.length > 1) return <MultiQuestion entry={entry} ctx={ctx} />;
  return <SingleQuestion entry={entry} ctx={ctx} />;
}

function SingleQuestion({ entry, ctx }) {
  const q = entry.question;
  const [picked, setPicked] = useState([]);
  const [text, setText] = useState('');
  const answer = q.answer ?? (entry.ok !== null ? entry.summary : '');
  if (!q.open) {
    return (
      <div className="msg question done">
        <span className="ic"><Icon name="help" size={16} /></span>
        <div className="content">
          <div className="q">{q.frage}</div>
          <div className="a">{answer && entry.ok !== false ? <><Icon name="check" size={13} /> {answer}</> : <span className="muted">nicht beantwortet</span>}</div>
        </div>
      </div>
    );
  }
  const send = (value) => { if (String(value).trim()) ctx.answer(entry.id, String(value).trim()); };
  return (
    <div className="msg question open" role="group" aria-label="Frage von ASK">
      <span className="ic"><Icon name="help" size={18} /></span>
      <div className="content">
        <div className="eyebrow">ASK fragt</div>
        <div className="q">{q.frage}</div>
        {q.optionen.length ? (
          <div className="options">
            {q.optionen.map((o) => (q.mehrfach ? (
              <label key={o} className={`option check${picked.includes(o) ? ' on' : ''}`}>
                <input type="checkbox" checked={picked.includes(o)} onChange={() => setPicked(picked.includes(o) ? picked.filter((x) => x !== o) : [...picked, o])} />
                {o}
              </label>
            ) : (
              <button key={o} type="button" className="option" onClick={() => send(o)}>{o}</button>
            )))}
          </div>
        ) : null}
        <form className="free" onSubmit={(e) => { e.preventDefault(); send(q.mehrfach && picked.length ? [...picked, text].filter(Boolean).join(', ') : text); }}>
          <input value={text} onChange={(e) => setText(e.target.value)} placeholder={q.optionen.length ? 'Andere Antwort …' : 'Deine Antwort …'} aria-label="Eigene Antwort" />
          <button type="submit" className="btn primary" disabled={!text.trim() && !(q.mehrfach && picked.length)}>Antworten</button>
        </form>
      </div>
    </div>
  );
}

// Plan aus dem Planmodus: lesen, dann umsetzen (wechselt auf Auto) oder im Eingabefeld ändern lassen
function Plan({ entry, ctx }) {
  const isLast = ctx.lastPlanKey === entry.key;
  return (
    <div className="msg plan" role="group" aria-label="Plan">
      <div className="plan-head"><Icon name="map" size={15} /> <span>Plan</span></div>
      <div className="plan-body"><Markdown text={entry.plan} isFile={ctx.isFile} onFile={ctx.openFileByName} onLink={ctx.openLink} onCopy={ctx.copy} /></div>
      {isLast && !ctx.running ? (
        <div className="btns">
          <button type="button" className="btn primary" onClick={() => ctx.implementPlan()}>Umsetzen</button>
          <button type="button" className="btn" onClick={() => ctx.revisePlan()}>Ändern</button>
        </div>
      ) : null}
    </div>
  );
}

// «Gemerkt: …» mit einem Klick wieder vergessen
function Remembered({ entry, ctx }) {
  const [gone, setGone] = useState(false);
  const forget = async () => { if (await ctx.forgetMemory(entry.memoryId)) setGone(true); };
  return (
    <div className="msg notice remembered">
      <Icon name="merken" size={13} /> <span>{gone ? 'Vergessen: ' : `Gemerkt (${entry.scope}): `}{entry.text}</span>
      {gone ? null : <button type="button" className="btn small" onClick={forget}>Vergessen</button>}
    </div>
  );
}

function After({ entry, ctx }) {
  switch (entry.k) {
    case 'sources': return <Sources entry={entry} ctx={ctx} />;
    case 'changes': return <Changes entry={entry} ctx={ctx} />;
    case 'stats': return <Stats entry={entry} />;
    case 'approval': return <Approval entry={entry} ctx={ctx} />;
    case 'error': return <ErrorRow text={entry.text} ctx={ctx} />;
    case 'remembered': return <Remembered entry={entry} ctx={ctx} />;
    case 'notice': return (
      <div className={`msg notice${entry.retry ? ' retry' : ''}`}>
        <Icon name={entry.icon || 'chevRight'} size={13} /> <span>{entry.text}</span>
        {/* Rückgängig zurücknehmen (nur beim letzten): die Sicherung von direkt davor wieder herstellen */}
        {entry.redo && entry.redo === ctx.redoId && !ctx.running ? (
          <button type="button" className="undo-btn ghost-btn redo-btn" title="Dateien wieder auf den Stand vor dem Rückgängig setzen" onClick={() => ctx.redo(entry.redo)}>
            <Icon name="redo" size={14} /> Wiederherstellen
          </button>
        ) : null}
      </div>
    );
    case 'tool': return entry.plan ? <Plan entry={entry} ctx={ctx} /> : entry.question ? <Question entry={entry} ctx={ctx} /> : <ToolRow entry={entry} ctx={ctx} />;
    default: return null;
  }
}

// Nebenfrage mit /btw (E86): eigene Karte unter dem Auftrag, der beim Fragen lief
function Btw({ entry, ctx }) {
  return (
    <div className={`msg btw${entry.done ? '' : ' live'}`}>
      <div className="btw-head">
        <Icon name="chat" size={13} /><span className="btw-label">{entry.kind === 'review' ? 'Prüfung' : 'Nebenbei'}</span>
        <span className="btw-q" title={entry.question}>{entry.question}</span>
      </div>
      {entry.text ? <Markdown text={entry.text} isFile={ctx.isFile} onFile={ctx.openFileByName} onLink={ctx.openLink} onCopy={ctx.copy} /> : null}
      {entry.error ? <div className="btw-error">{entry.error}</div> : null}
      {!entry.done && !entry.text ? <div className="btw-wait"><span className="spin" aria-hidden="true" /> {entry.kind === 'review' ? 'Ein unabhängiger Prüfer sieht sich die Änderungen an …' : 'ASK antwortet nebenbei …'}</div> : null}
    </div>
  );
}

export const Turn = memo(function Turn({ turn, ctx, last }) {
  const streaming = turn.running && last && turn.answer && !turn.answer.done;
  return (
    <section className="turn">
      {turn.user ? <UserMessage entry={turn.user} ctx={ctx} editable={!ctx.running && (last || !!turn.user.time)} last={last} /> : null}
      {turn.steps.length ? <WorkCard turn={turn} ctx={ctx} /> : null}
      {turn.running && !turn.steps.length && !turn.answer ? (
        <div className="work running"><div className="work-head"><span className="state run"><span className="spin" aria-hidden="true" /></span><span className="title">{ctx.activity}</span></div></div>
      ) : null}
      {turn.answer ? <Answer entry={turn.answer} streaming={streaming} ctx={ctx} /> : null}
      {turn.after.map((e) => <After key={e.key} entry={e} ctx={ctx} />)}
      {turn.btw.map((b) => <Btw key={b.id} entry={b} ctx={ctx} />)}
    </section>
  );
});
