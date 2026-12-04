import { useEffect, useState } from 'react';
import Icon from './Icon.jsx';
import { Avatar } from './SharedSection.jsx';
import { api } from '../api.js';
import { formatTime } from '../lib/format.js';
import { mergeShared } from '../lib/sharedFolder.mjs';

// Übersicht eines geteilten Ordners (ENTSCHEIDE E125), wie die Ordnerseite in Open WebUI: oben «Neuer Chat», darunter
// die Unterordner und die Chats aller. Eigene Chats aus der App öffnen sich zum Weiterschreiben, die der anderen zum
// Lesen. Nur mit der neuen Seitenleiste (E124).
export default function SharedFolderView({ folder, folders = [], local = null, me = '', chatId = '', chatSync = true, onNewChat, onOpenChat, onOpenLocal, onOpenFolder, onSettings }) {
  const [list, setList] = useState(null); // null = lädt, { error }
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  useEffect(() => {
    let alive = true;
    setList(null);
    api().sharedChats(folder.id).then((r) => {
      if (alive) setList(r?.ok ? r.chats || [] : { error: r?.reason || 'Die Chats lassen sich gerade nicht laden.' });
    }).catch((e) => { if (alive) setList({ error: e?.message || String(e) }); });
    return () => { alive = false; };
  }, [folder.id]);
  const kids = folders.filter((f) => f.parent === folder.id);
  const rows = mergeShared(Array.isArray(list) ? list : [], local, me, chatId);
  const start = async () => {
    setBusy(true);
    setError('');
    try { setError((await onNewChat?.(folder)) || ''); } finally { setBusy(false); }
  };
  const who = folder.mine ? 'Dein Ordner' : `Geteilt von ${folder.ownerName || 'jemandem'}`;

  return (
    <div className="shared-view shared-folder-view" data-shared-folder={folder.id}>
      <header className="team-head">
        <div className="team-title">
          <span className="sf-icon" style={{ color: folder.color || undefined }}><Icon name="folderOpen" size={16} /></span>
          <h1>{folder.name}</h1>
        </div>
        <div className="team-actions">
          <span className="muted shared-where">{who} · {folder.write ? 'du darfst hier schreiben' : 'nur lesen'}</span>
        </div>
      </header>
      <div className="shared-messages sf-body">
        <section className="sf-start">
          {folder.write && chatSync ? (
            <>
              <button type="button" id="shared-new-chat" className="btn primary" onClick={start} disabled={busy}>
                <Icon name="pen" size={15} /> Neuer Chat in diesem Ordner
              </button>
              <p className="muted">Alle, mit denen der Ordner geteilt ist, lesen den Chat in ASK mit. ASK antwortet, sucht im Web und erstellt Bilder, ändert aber keine Dateien.</p>
              {error ? <p className="error" role="alert" id="shared-new-error">{error}</p> : null}
            </>
          ) : folder.write ? (
            <p className="muted" id="shared-new-off">Für neue Chats hier muss «Chats in ASK speichern» an sein, sonst kämen sie nie im Ordner an.{' '}
              <button type="button" className="link" onClick={() => onSettings?.('chat')}>Einstellungen öffnen</button></p>
          ) : (
            <p className="muted" id="shared-new-off"><Icon name="eye" size={13} /> Hier darfst du nur lesen. Neue Chats legt an, wer schreiben darf; Schreibrechte vergibt, wem der Ordner gehört.</p>
          )}
        </section>
        {kids.length ? (
          <section>
            <h2 className="sf-head">Ordner</h2>
            <ul className="sf-list">
              {kids.map((k) => (
                <li key={k.id}>
                  <button type="button" className="sf-row" onClick={() => onOpenFolder?.(k)}>
                    <Icon name="folder" size={15} />
                    <span className="sf-title">{k.name}</span>
                    {!k.write ? <Icon name="eye" size={12} className="muted" title="Nur lesen" /> : null}
                  </button>
                </li>
              ))}
            </ul>
          </section>
        ) : null}
        <section>
          <h2 className="sf-head">Chats{Array.isArray(list) ? <span className="sf-count">{rows.length}</span> : null}</h2>
          {list === null ? <p className="muted">Lädt …</p> : null}
          {list?.error ? <p className="error">{list.error}</p> : null}
          {Array.isArray(list) && !rows.length ? <p className="muted">Noch keine Chats in diesem Ordner.</p> : null}
          <ul className="sf-list">
            {rows.map((c) => (
              <li key={`${c.local ? 'l' : 'r'}-${c.id}`}>
                <button type="button" className="sf-row" data-chat={c.id}
                  onClick={() => (c.local ? onOpenLocal?.(local.folder, c.id) : onOpenChat?.(c, folder))}
                  title={c.local ? 'Dein Chat: in der App weiterschreiben' : `Von ${c.ownerName || 'jemandem'}: hier lesen`}>
                  <Avatar name={c.ownerName} />
                  <span className="sf-title">{c.title}</span>
                  <span className="sf-owner muted">{c.local ? 'Du' : c.ownerName || ''}</span>
                  <span className="sf-time muted">{formatTime(c.updated)}</span>
                </button>
              </li>
            ))}
          </ul>
        </section>
      </div>
    </div>
  );
}
