import { useEffect, useState } from 'react';
import Icon from './Icon.jsx';
import { api } from '../api.js';
import { formatTime, shortTime } from '../lib/format.js';

// «Geteilt» in der linken Leiste (ENTSCHEIDE E118): Ordner, die in ASK mit einem geteilt sind, wie in der Seitenleiste
// von Open WebUI: Ordner mit Unterordnern, darin die Chats aller mit Bild (Anfangsbuchstaben) und Zeit. Die Chats eines
// Ordners lädt die App erst beim Aufklappen. Welche Ordner offen sind, merkt sich das Fenster.
const OPEN_KEY = 'ask.geteiltOffen';
const readOpen = () => { try { return new Set(JSON.parse(localStorage.getItem(OPEN_KEY) || '[]')); } catch { return new Set(); } };
const saveOpen = (s) => { try { localStorage.setItem(OPEN_KEY, JSON.stringify([...s])); } catch { /* ohne Speicher: nur für jetzt */ } };

export const initials = (name) => String(name || '?').trim().split(/\s+/).slice(0, 2).map((w) => w[0] || '').join('').toUpperCase() || '?';
// Gleiche Person, gleiche Farbe
export const hue = (name) => [...String(name || '')].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 360, 7);

export function Avatar({ name, size = 18 }) {
  return <span className="avatar" style={{ width: size, height: size, background: `hsl(${hue(name)} 45% 55%)` }} title={name} aria-hidden="true">{initials(name)}</span>;
}

export default function SharedSection({ folders = [], activeChat = null, query = '', onOpen }) {
  const [open, setOpen] = useState(readOpen);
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
        <button type="button" className="shared-head" style={{ paddingLeft: 8 + depth * 14 }} aria-expanded={isOpen} onClick={() => toggle(f.id)}
          title={`${f.name}\n${f.mine ? 'Von dir geteilt' : `Geteilt von ${f.ownerName || 'jemandem'}`} · ${f.write ? 'du darfst schreiben (im Browser)' : 'nur lesen'}`}>
          <Icon name={isOpen ? 'folderOpen' : 'folder'} size={14} />
          <span className="ctitle">{f.name}</span>
        </button>
        {isOpen ? (
          <ul className="chat-items">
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
