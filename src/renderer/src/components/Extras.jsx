// Aus der Fork «ASK 2»: Papierkorb für Chats und Ctrl+K zum Springen
import { useEffect, useRef, useState } from 'react';
import Icon from './Icon.jsx';
import { api } from '../api.js';
import { SubDialog } from './Settings.jsx';
import { switcherItems } from '../lib/switcher.mjs';
import { formatDuration } from '../lib/format.js';

export function TrashDialog({ onClose }) {
  const [list, setList] = useState(null);
  const [error, setError] = useState('');
  const load = async () => { try { setList(await api().trashList()); } catch (e) { setError(String(e?.message || e)); setList([]); } };
  useEffect(() => { load(); }, []);
  const restore = async (key) => {
    const res = await api().trashRestore(key);
    if (!res?.ok) { setError(res?.reason || 'Nicht wiederhergestellt.'); return; }
    setError('');
    load();
  };
  const remove = async (key) => { await api().trashRemove(key); load(); };
  return (
    <SubDialog id="dlg-trash" title="Papierkorb" onClose={onClose} actions={<button type="button" className="btn primary" onClick={onClose}>Fertig</button>}>
      <p className="muted">Gelöschte Chats bleiben 30 Tage hier, mit ihren Anhängen. Danach löscht ASK sie endgültig.</p>
      {error ? <div className="btw-error">{error}</div> : null}
      {list === null ? <div className="muted">Lädt …</div> : !list.length ? <div className="panel-empty">Der Papierkorb ist leer.</div> : (
        <ul className="trash-list">
          {list.map((e) => (
            <li key={e.key} className="trash-item">
              <span className="t-title">{e.title}</span>
              <span className="muted t-sub">{e.folder} · vor {formatDuration(Date.now() - e.deletedAt)} · noch {e.days} {e.days === 1 ? 'Tag' : 'Tage'}</span>
              <span className="t-actions">
                <button type="button" className="btn small" onClick={() => restore(e.key)}><Icon name="undo" size={13} /> Wiederherstellen</button>
                <button type="button" className="btn small" onClick={() => remove(e.key)}>Endgültig löschen</button>
              </span>
            </li>
          ))}
        </ul>
      )}
    </SubDialog>
  );
}

// Ctrl+K: unscharf nach Chat oder Projekt suchen, Enter springt hin
export function QuickSwitcher({ groups, onOpenChat, onOpenProject, onClose }) {
  const [q, setQ] = useState('');
  const [i, setI] = useState(0);
  const input = useRef(null);
  useEffect(() => { input.current?.focus(); }, []);
  const items = switcherItems(groups, q);
  const pick = (it) => {
    if (!it) return;
    onClose();
    if (it.kind === 'project') onOpenProject(it.folder);
    else onOpenChat(it.folder, it.id);
  };
  return (
    <div id="dlg-switcher" className="dialog switcher" role="dialog" aria-modal="true" aria-label="Zu Chat oder Projekt springen">
      <div className="sw-input">
        <Icon name="search" size={15} />
        <input ref={input} value={q} placeholder="Chat oder Projekt suchen …" aria-label="Chat oder Projekt suchen" spellCheck={false}
          onChange={(e) => { setQ(e.target.value); setI(0); }}
          onKeyDown={(e) => {
            if (e.key === 'ArrowDown') { e.preventDefault(); setI((x) => Math.min(x + 1, items.length - 1)); }
            else if (e.key === 'ArrowUp') { e.preventDefault(); setI((x) => Math.max(x - 1, 0)); }
            else if (e.key === 'Enter') { e.preventDefault(); pick(items[i]); }
            else if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); onClose(); }
          }} />
      </div>
      <ul className="sw-list" role="listbox">
        {items.map((it, k) => (
          <li key={`${it.kind}:${it.folder}:${it.id || ''}`} role="option" aria-selected={k === i} className={`sw-item${k === i ? ' on' : ''}`}
            onMouseEnter={() => setI(k)} onMouseDown={(e) => { e.preventDefault(); pick(it); }}>
            <Icon name={it.kind === 'project' ? 'folder' : 'chat'} size={14} />
            <span className="sw-title">{it.title}</span>
            <span className="muted sw-sub">{it.archived ? 'Archiv · ' : ''}{it.sub}</span>
          </li>
        ))}
        {!items.length ? <li className="muted sw-empty">Nichts gefunden.</li> : null}
      </ul>
    </div>
  );
}

// Geplante Aufgaben (/geplant, aus der Fork): Liste und Formular
const WEEKDAYS = [[1, 'Mo'], [2, 'Di'], [3, 'Mi'], [4, 'Do'], [5, 'Fr'], [6, 'Sa'], [7, 'So']];
const EMPTY_TASK = { name: '', auftrag: '', ordner: '', art: 'woechentlich', zeit: '07:30', tage: [1, 2, 3, 4, 5], datum: '', minuten: 60, nachholen: false, an: true };

function when(ms) {
  if (!ms) return '–';
  try { return new Date(ms).toLocaleString('de-CH', { weekday: 'short', day: 'numeric', month: 'numeric', hour: '2-digit', minute: '2-digit' }); } catch { return '–'; }
}

export function ScheduleDialog({ state, onClose }) {
  const [list, setList] = useState(null);
  const [edit, setEdit] = useState(null);
  const [error, setError] = useState('');
  const load = async () => { try { setList(await api().scheduleList()); } catch { setList([]); } };
  useEffect(() => {
    load();
    return api().onSchedule?.((l) => setList(l));
  }, []);
  const projects = [{ folder: state.freeDir || '', name: 'Chats ohne Projekt' }, ...(state.projects || []).map((p) => ({ folder: p.folder, name: p.name }))].filter((p) => p.folder);
  const save = async () => {
    const res = await api().scheduleSave(edit);
    if (!res?.ok) { setError(res?.reason || 'Nicht gespeichert.'); return; }
    setError(''); setEdit(null); load();
  };
  const toggle = async (t) => { await api().scheduleSave({ ...t, an: !t.an }); load(); };
  const run = async (t) => { const res = await api().scheduleRun(t.id); setError(res?.ok ? '' : res?.reason || 'Nicht gestartet.'); };
  const remove = async (t) => { await api().scheduleRemove(t.id); load(); };
  const set = (k, v) => setEdit((e) => ({ ...e, [k]: v }));
  if (edit) {
    return (
      <SubDialog id="dlg-schedule" title={edit.id ? 'Geplante Aufgabe ändern' : 'Neue geplante Aufgabe'} onClose={() => setEdit(null)}
        actions={<><button type="button" className="btn" onClick={() => setEdit(null)}>Abbrechen</button><button type="button" id="schedule-save" className="btn primary" onClick={save}>Speichern</button></>}>
        {error ? <div className="btw-error">{error}</div> : null}
        <div className="form-grid">
          <label>Name<input id="schedule-name" value={edit.name} onChange={(e) => set('name', e.target.value)} placeholder="z. B. Wochenplan" /></label>
          <label>Wo<select id="schedule-folder" value={edit.ordner} onChange={(e) => set('ordner', e.target.value)}>
            <option value="">Ordner wählen …</option>
            {projects.map((p) => <option key={p.folder} value={p.folder}>{p.name}</option>)}
          </select></label>
          <label className="wide">Auftrag<textarea id="schedule-prompt" rows={4} value={edit.auftrag} onChange={(e) => set('auftrag', e.target.value)} placeholder="Was soll ASK jedes Mal tun?" /></label>
          <label>Wann<select id="schedule-kind" value={edit.art} onChange={(e) => set('art', e.target.value)}>
            <option value="woechentlich">An Wochentagen</option><option value="einmal">Einmal</option><option value="intervall">In einem Takt</option>
          </select></label>
          {edit.art === 'intervall' ? (
            <label>Alle<span className="row-ctrl"><input id="schedule-minutes" type="number" min={5} max={10080} value={edit.minuten} onChange={(e) => set('minuten', Number(e.target.value))} /> Minuten</span></label>
          ) : (
            <label>Uhrzeit<input id="schedule-time" type="time" value={edit.zeit} onChange={(e) => set('zeit', e.target.value)} /></label>
          )}
          {edit.art === 'einmal' ? <label>Datum<input id="schedule-date" type="date" value={edit.datum} onChange={(e) => set('datum', e.target.value)} /></label> : null}
          {edit.art === 'woechentlich' ? (
            <div className="wide weekdays" role="group" aria-label="Wochentage">
              {WEEKDAYS.map(([n, l]) => (
                <label key={n} className={`option check${edit.tage.includes(n) ? ' on' : ''}`}>
                  <input type="checkbox" checked={edit.tage.includes(n)} onChange={() => set('tage', edit.tage.includes(n) ? edit.tage.filter((d) => d !== n) : [...edit.tage, n].sort())} />{l}
                </label>
              ))}
            </div>
          ) : null}
          <label className="wide check-row"><input type="checkbox" checked={!!edit.nachholen} onChange={(e) => set('nachholen', e.target.checked)} />
            Verpasste Läufe nachholen (war ASK zur Zeit zu, läuft die Aufgabe beim nächsten Start)</label>
        </div>
      </SubDialog>
    );
  }
  return (
    <SubDialog id="dlg-schedule" title="Geplante Aufgaben" onClose={onClose}
      actions={<><button type="button" id="schedule-new" className="btn" onClick={() => setEdit({ ...EMPTY_TASK, ordner: state.folder || '' })}><Icon name="plus" size={14} /> Neue Aufgabe</button><button type="button" className="btn primary" onClick={onClose}>Fertig</button></>}>
      <p className="muted">Jeder Lauf beginnt einen neuen Chat «Geplant: …» in seinem Ordner, auch wenn gerade ein anderes Projekt offen ist. ASK muss dafür laufen; mit «Im Hintergrund weiterlaufen» und «Mit Windows starten» (Einstellungen, Benachrichtigungen) auch bei geschlossenem Fenster.</p>
      {error ? <div className="btw-error">{error}</div> : null}
      {list === null ? <div className="muted">Lädt …</div> : !list.length ? <div className="panel-empty">Noch keine geplanten Aufgaben.</div> : (
        <ul className="trash-list schedule-list">
          {list.map((t) => (
            <li key={t.id} className={`trash-item${t.an ? '' : ' off'}`}>
              <span className="t-title">{t.name}</span>
              <span className="muted t-sub">{t.plan} · {t.an ? `nächster Lauf ${when(t.naechster)}` : 'aus'}{t.letzterLauf ? ` · zuletzt ${when(t.letzterLauf)}` : ''}</span>
              <span className="t-actions">
                <button type="button" className="btn small" onClick={() => run(t)}>Jetzt</button>
                <button type="button" className="btn small" onClick={() => toggle(t)}>{t.an ? 'Aus' : 'An'}</button>
                <button type="button" className="btn small" onClick={() => setEdit({ ...EMPTY_TASK, ...t })}>Ändern</button>
                <button type="button" className="btn small" onClick={() => remove(t)}>Löschen</button>
              </span>
            </li>
          ))}
        </ul>
      )}
    </SubDialog>
  );
}

// Eigene Anweisungen (aus der Fork): für alle Projekte und für dieses Projekt (.ask/anweisungen.md)
export function InstructionsDialog({ onClose }) {
  const [data, setData] = useState(null);
  const [error, setError] = useState('');
  useEffect(() => { api().instructionsGet().then((d) => setData({ global: d?.global || '', project: d?.project ?? null, free: !!d?.free })).catch(() => setData({ global: '', project: null, free: true })); }, []);
  const save = async () => {
    const res = await api().instructionsSet({ global: data.global, ...(data.project !== null ? { project: data.project } : {}) });
    if (!res?.ok) { setError(res?.reason || 'Nicht gespeichert.'); return; }
    onClose();
  };
  return (
    <SubDialog id="dlg-instructions" title="Eigene Anweisungen" onClose={onClose}
      actions={<><button type="button" className="btn" onClick={onClose}>Abbrechen</button><button type="button" id="instructions-save" className="btn primary" disabled={!data} onClick={save}>Speichern</button></>}>
      <p className="muted">ASK liest das bei jeder Anfrage mit, zum Beispiel: «Antworte kurz und auf Deutsch», «Ich lerne Informatik im 2. Lehrjahr», «Benutze in Python immer Typangaben».</p>
      {error ? <div className="btw-error">{error}</div> : null}
      {data ? (
        <div className="form-grid">
          <label className="wide">Für alle Projekte und Chats
            <textarea id="instructions-global" rows={6} maxLength={8000} value={data.global} onChange={(e) => setData({ ...data, global: e.target.value })} />
          </label>
          {data.project !== null ? (
            <label className="wide">Nur für dieses Projekt (liegt in .ask/anweisungen.md)
              <textarea id="instructions-project" rows={6} maxLength={8000} value={data.project} onChange={(e) => setData({ ...data, project: e.target.value })} />
            </label>
          ) : <p className="muted wide">Anweisungen für ein Projekt gibt es, wenn ein Projekt offen ist.</p>}
        </div>
      ) : <div className="muted">Lädt …</div>}
    </SubDialog>
  );
}
