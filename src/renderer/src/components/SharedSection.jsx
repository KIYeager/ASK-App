import { useEffect, useState } from 'react';
import Icon from './Icon.jsx';
import { RenameField } from './Sidebar.jsx';
import { api } from '../api.js';
import { formatTime, shortTime } from '../lib/format.js';

// «Geteilt» in der linken Leiste (ENTSCHEIDE E118): Ordner, die in ASK mit einem geteilt sind, wie in der Seitenleiste
// von Open WebUI: Ordner mit Unterordnern, darin die Chats aller mit Bild (Anfangsbuchstaben) und Zeit. Die Chats eines
// Ordners lädt die App erst beim Aufklappen. Welche Ordner offen sind, merkt sich das Fenster. Mit Schreibrecht im Ordner
// (E119) gibt es «Neuer Ordner» (+) und «Umbenennen» (Stift); ohne Recht zeigt ein Auge, dass man nur lesen darf.
const OPEN_KEY = 'ask.geteiltOffen';
const readOpen = () => { try { return new Set(JSON.parse(localStorage.getItem(OPEN_KEY) || '[]')); } catch { return new Set(); } };
const saveOpen = (s) => { try { localStorage.setItem(OPEN_KEY, JSON.stringify([...s])); } catch { /* ohne Speicher: nur für jetzt */ } };

export const initials = (name) => String(name || '?').trim().split(/\s+/).slice(0, 2).map((w) => w[0] || '').join('').toUpperCase() || '?';
// Gleiche Person, gleiche Farbe
export const hue = (name) => [...String(name || '')].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 360, 7);

export function Avatar({ name, size = 18 }) {
  return <span className="avatar" style={{ width: size, height: size, background: `hsl(${hue(name)} 45% 55%)` }} title={name} aria-hidden="true">{initials(name)}</span>;
}

export default function SharedSection({ folders = [], activeChat = null, query = '', onOpen, onChanged, notice }) {
  const [open, setOpen] = useState(readOpen);
  const [editing, setEditing] = useState(null); // { kind: 'neu' | 'name', id }
  const [chats, setChats] = useState({}); // Ordner → Liste, null = lädt, { error }
  const load = async (id) => {
    setChats((c) => ({ ...c, [id]: c[id] && Array.isArray(c[id]) ? c[id] : null }));
    let r;
    try { r = await api().sharedChats(id); } catch (e) { r = { ok: false, reason: e?.message || String(e) }; }
    setChats((c) => ({ ...c, [id]: r?.ok ? r.chats || [] : { error: r?.reason || 'Lässt sich gerade nicht laden.' } }));
  };
  // Offene Ordner beim Start und wenn die Liste neu kommt (alle paar Minuten) frisch laden
  useEffect(() => { folders.filter((f) => open.has(f.id)).forEach((f) => load(f.id)); }, [folders]);
  const toggle = (id) => setOpen((s) => {
    const n = new Set(s);
    if (n.has(id)) n.delete(id); else { n.add(id); load(id); }
    saveOpen(n);
    return n;
  });
  const openFolder = (id) => setOpen((s) => { const n = new Set(s); n.add(id); saveOpen(n); return n; });
  const createIn = async (parent, name) => {
    setEditing(null);
    if (!name.trim()) return;
    const r = await api().sharedFolderCreate(parent, name.trim());
    if (!r?.ok) { notice?.(r?.reason || 'Der Ordner liess sich nicht anlegen.'); return; }
    openFolder(parent);
    await onChanged?.();
  };
  const rename = async (f, name) => {
    setEditing(null);
    if (!name.trim() || name.trim() === f.name) return;
    const r = await api().sharedFolderRename(f.id, name.trim());
    if (!r?.ok) { notice?.(r?.reason || 'Der Ordner liess sich nicht umbenennen.'); return; }
    await onChanged?.();
  };
  const q = query.trim().toLowerCase();
  const children = (parent) => folders.filter((f) => (f.parent || '') === parent);

  const folderTree = (f, depth) => {
    const isOpen = open.has(f.id) || !!q;
    const list = chats[f.id];
    const shown = Array.isArray(list) ? (q ? list.filter((c) => c.title.toLowerCase().includes(q)) : list) : [];
    const kids = children(f.id);
    if (q && !shown.length && !kids.length && !f.name.toLowerCase().includes(q)) return null;
    return (
      <li key={f.id} className="shared-folder" data-shared={f.id}>
        <div className={`shared-row${f.write ? ' can-write' : ''}`}>
          {editing?.kind === 'name' && editing.id === f.id ? (
            <span className="shared-head editing" style={{ paddingLeft: 8 + depth * 14 }}>
              <Icon name="folder" size={14} />
              <RenameField name={f.name} className="chat-rename" onDone={(v) => rename(f, v)} />
            </span>
          ) : (
            <button type="button" className="shared-head" style={{ paddingLeft: 8 + depth * 14 }} aria-expanded={isOpen} onClick={() => toggle(f.id)}
              title={`${f.name}\n${f.mine ? 'Dein Ordner' : `Geteilt von ${f.ownerName || 'jemandem'}`} · ${f.write ? 'du darfst hier schreiben' : 'du darfst hier nur lesen'}`}>
              <Icon name={isOpen ? 'folderOpen' : 'folder'} size={14} />
              <span className="ctitle">{f.name}</span>
            </button>
          )}
          {f.write ? (
            <span className="shared-actions">
              <button type="button" className="icon-btn shared-new" title="Neuer Ordner hier drin" aria-label={`Neuer Ordner in ${f.name}`}
                onClick={() => { openFolder(f.id); setEditing({ kind: 'neu', id: f.id }); }}><Icon name="plus" size={13} /></button>
              <button type="button" className="icon-btn shared-rename" title="Umbenennen" aria-label={`${f.name} umbenennen`}
                onClick={() => setEditing({ kind: 'name', id: f.id })}><Icon name="pen" size={12} /></button>
            </span>
          ) : <Icon name="eye" size={12} className="shared-readonly" title="Nur lesen: Schreibrechte vergibt, wem der Ordner gehört" />}
        </div>
        {isOpen ? (
          <ul className="chat-items">
            {editing?.kind === 'neu' && editing.id === f.id ? (
              <li className="shared-folder"><span className="shared-head editing" style={{ paddingLeft: 22 + depth * 14 }}>
                <Icon name="folder" size={14} />
                <RenameField name="" className="chat-rename" onDone={(v) => createIn(f.id, v)} />
              </span></li>
            ) : null}
            {kids.map((k) => folderTree(k, depth + 1))}
            {list === null ? <li className="chat-empty" style={{ paddingLeft: 26 + depth * 14 }}>Lädt …</li> : null}
            {list?.error ? <li className="chat-empty error" style={{ paddingLeft: 26 + depth * 14 }}>{list.error}</li> : null}
            {shown.map((c) => (
              <li key={c.id} className={`chat-item shared-chat${activeChat === c.id ? ' active' : ''}`} style={{ paddingLeft: 24 + depth * 14 }} data-chat={c.id}
                aria-current={activeChat === c.id ? 'true' : undefined} title={`${c.title}\nVon ${c.ownerName || 'jemandem'} · ${formatTime(c.updated)}`}
                onClick={() => onOpen?.(c, f)}>
                <Avatar name={c.ownerName} />
                <span className="ctitle">{c.title}</span>
                <span className="ctime">{shortTime(c.updated)}</span>
              </li>
            ))}
            {Array.isArray(list) && !list.length && !kids.length ? <li className="chat-empty" style={{ paddingLeft: 26 + depth * 14 }}>Keine Chats</li> : null}
          </ul>
        ) : null}
      </li>
    );
  };

  if (!folders.length) return null;
  return (
    <section className="chat-group shared" aria-label="Geteilt">
      <div className="side-label"><span>Geteilt</span></div>
      <ul className="chat-items shared-tree">{children('').map((f) => folderTree(f, 0))}</ul>
    </section>
  );
}
