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
