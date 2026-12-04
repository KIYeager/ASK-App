import { useEffect, useState } from 'react';
import Icon from './Icon.jsx';
import { RenameField } from './Sidebar.jsx';
import { api } from '../api.js';
import { formatTime, shortTime } from '../lib/format.js';
import { mergeShared } from '../lib/sharedFolder.mjs';

// «Geteilt» in der linken Leiste (ENTSCHEIDE E118): Ordner, die in ASK mit einem geteilt sind, wie in der Seitenleiste
// von Open WebUI: Ordner mit Unterordnern, darin die Chats aller mit Bild (Anfangsbuchstaben) und Zeit. Die Chats eines
// Ordners lädt die App erst beim Aufklappen. Welche Ordner offen sind, merkt sich das Fenster. Mit Schreibrecht im Ordner
// (E119) gibt es «Neuer Ordner» (+) und «Umbenennen» (Stift); ohne Recht zeigt ein Auge, dass man nur lesen darf.
// Eigene Chats aus der App (E125) stehen im Ordner mit; ein Klick öffnet sie zum Weiterschreiben. Mit der neuen
// Seitenleiste (modern) öffnet der Name die Übersicht des Ordners und klappt ihn auf, der Pfeil klappt nur auf und zu.
// Dort hat jeder Ordner auch eine Farbe wie die Projekte (E126): oberste Ordner als Karte, Rechtsklick oder «…» wählt sie.
const OPEN_KEY = 'ask.geteiltOffen';
const readOpen = () => { try { return new Set(JSON.parse(localStorage.getItem(OPEN_KEY) || '[]')); } catch { return new Set(); } };
const saveOpen = (s) => { try { localStorage.setItem(OPEN_KEY, JSON.stringify([...s])); } catch { /* ohne Speicher: nur für jetzt */ } };

export const initials = (name) => String(name || '?').trim().split(/\s+/).slice(0, 2).map((w) => w[0] || '').join('').toUpperCase() || '?';
// Gleiche Person, gleiche Farbe
export const hue = (name) => [...String(name || '')].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 360, 7);

export function Avatar({ name, size = 18 }) {
  return <span className="avatar" style={{ width: size, height: size, background: `hsl(${hue(name)} 45% 55%)` }} title={name} aria-hidden="true">{initials(name)}</span>;
}

export default function SharedSection({ folders = [], activeChat = null, query = '', onOpen, onChanged, notice,
  modern = false, local = [], me = '', chatId = '', chatActive = true, activeFolder = null, onOpenFolder, onOpenLocal }) {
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
  // Der Ordner in der Übersicht und der Ordner des offenen eigenen Chats sind aufgeklappt, samt ihren Elternordnern
  const currentLocal = local.find((g) => g.current)?.shared || null;
  useEffect(() => {
    const chain = new Set();
    for (const id of [activeFolder, currentLocal].filter(Boolean)) {
      for (let f = folders.find((x) => x.id === id), n = 0; f && n < 20; f = folders.find((x) => x.id === f.parent), n += 1) chain.add(f.id);
    }
    const missing = [...chain].filter((id) => !open.has(id));
    if (!missing.length) return;
    setOpen((s) => { const n = new Set(s); missing.forEach((id) => n.add(id)); saveOpen(n); return n; });
    missing.forEach((id) => load(id));
  }, [activeFolder, currentLocal, folders]);
  // Name angeklickt (neue Seitenleiste): Übersicht zeigen und aufklappen, ein offener Ordner bleibt offen
  const pick = (f) => {
    if (!open.has(f.id)) { openFolder(f.id); load(f.id); }
    onOpenFolder?.(f);
  };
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
  const menu = (e, f) => { e.preventDefault(); api().sharedMenu?.(f.id); };
  const q = query.trim().toLowerCase();
  const children = (parent) => folders.filter((f) => (f.parent || '') === parent);

  const folderTree = (f, depth) => {
    const isOpen = open.has(f.id) || !!q;
    const list = chats[f.id];
    const lg = local.find((g) => g.shared === f.id) || null;
    const rows = mergeShared(Array.isArray(list) ? list : [], lg, me, chatId);
    const shown = q ? rows.filter((c) => !c.placeholder && c.title.toLowerCase().includes(q)) : rows;
    const kids = children(f.id);
    if (q && !shown.length && !kids.length && !f.name.toLowerCase().includes(q)) return null;
    return (
      <li key={f.id} className={`shared-folder${modern && !depth ? ' card' : ''}`} data-shared={f.id}
        style={modern ? { '--pc': f.color || 'var(--dim)' } : undefined}>
        <div className={`shared-row${f.write ? ' can-write' : ''}${modern && activeFolder === f.id ? ' active' : ''}`}
          onContextMenu={modern ? (e) => menu(e, f) : undefined}>
          {modern ? (
            <button type="button" className="icon-btn shared-chev" style={{ marginLeft: depth * 14 }} aria-expanded={isOpen}
              aria-label={`${f.name} ${isOpen ? 'zuklappen' : 'aufklappen'}`} onClick={() => toggle(f.id)}><Icon name={isOpen ? 'chevDown' : 'chevRight'} size={12} /></button>
          ) : null}
          {editing?.kind === 'name' && editing.id === f.id ? (
            <span className="shared-head editing" style={{ paddingLeft: 8 + depth * 14 }}>
              <Icon name="folder" size={14} />
              <RenameField name={f.name} className="chat-rename" onDone={(v) => rename(f, v)} />
            </span>
          ) : (
            <button type="button" className="shared-head" style={{ paddingLeft: modern ? 4 : 8 + depth * 14 }} aria-expanded={modern ? undefined : isOpen}
              aria-current={modern && activeFolder === f.id ? 'page' : undefined} onClick={() => (modern ? pick(f) : toggle(f.id))}
              title={`${f.name}\n${f.mine ? 'Dein Ordner' : `Geteilt von ${f.ownerName || 'jemandem'}`} · ${f.write ? 'du darfst hier schreiben' : 'du darfst hier nur lesen'}`}>
              <Icon name={isOpen ? 'folderOpen' : 'folder'} size={14} />
              <span className="ctitle">{f.name}</span>
            </button>
          )}
          {!f.write && modern ? <Icon name="eye" size={12} className="shared-readonly" title="Nur lesen: Schreibrechte vergibt, wem der Ordner gehört" /> : null}
          {f.write || modern ? (
            <span className="shared-actions">
              {f.write ? (
                <>
                  <button type="button" className="icon-btn shared-new" title="Neuer Ordner hier drin" aria-label={`Neuer Ordner in ${f.name}`}
                    onClick={() => { openFolder(f.id); setEditing({ kind: 'neu', id: f.id }); }}><Icon name="plus" size={13} /></button>
                  <button type="button" className="icon-btn shared-rename" title="Umbenennen" aria-label={`${f.name} umbenennen`}
                    onClick={() => setEditing({ kind: 'name', id: f.id })}><Icon name="pen" size={12} /></button>
                </>
              ) : null}
              {modern ? (
                <button type="button" className="icon-btn shared-more" title="Farbe" aria-label={`Farbe für ${f.name}`}
                  onClick={(e) => menu(e, f)}><Icon name="more" size={13} /></button>
              ) : null}
            </span>
          ) : null}
          {!f.write && !modern ? <Icon name="eye" size={12} className="shared-readonly" title="Nur lesen: Schreibrechte vergibt, wem der Ordner gehört" /> : null}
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
            {shown.map((c) => {
              // Eigener Chat aus der App (E125): weiterschreiben; sonst lesen
              const active = c.local ? chatActive && !!lg?.current && c.id === chatId : activeChat === c.id;
              return (
                <li key={`${c.local ? 'l' : 'r'}-${c.id}`} className={`chat-item shared-chat${c.local ? ' own' : ''}${c.placeholder ? ' placeholder' : ''}${active ? ' active' : ''}`}
                  style={{ paddingLeft: 24 + depth * 14 }} data-chat={c.id} aria-current={active ? 'true' : undefined}
                  title={c.local ? `${c.title}\nDein Chat: in der App weiterschreiben` : `${c.title}\nVon ${c.ownerName || 'jemandem'} · ${formatTime(c.updated)}`}
                  onClick={() => { if (active) return; if (c.local) onOpenLocal?.(lg.folder, c.id); else onOpen?.(c, f); }}>
                  <Avatar name={c.ownerName} />
                  <span className="ctitle">{c.title}</span>
                  {c.placeholder ? null : <span className="ctime">{shortTime(c.updated)}</span>}
                </li>
              );
            })}
            {Array.isArray(list) && !rows.length && !kids.length ? <li className="chat-empty" style={{ paddingLeft: 26 + depth * 14 }}>Keine Chats</li> : null}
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
