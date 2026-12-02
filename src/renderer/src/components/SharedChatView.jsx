import { useEffect, useState } from 'react';
import Icon from './Icon.jsx';
import Markdown from './Markdown.jsx';
import { Avatar } from './SharedSection.jsx';
import { api } from '../api.js';
import { formatTime } from '../lib/format.js';

// Chat aus einem geteilten Ordner von ASK (ENTSCHEIDE E118), nur zum Lesen. Weiterschreiben geht im Browser bei ASK,
// wo die Rechte des Ordners gelten.
export default function SharedChatView({ item, onCopy }) {
  const [chat, setChat] = useState(null);
  const [error, setError] = useState('');
  useEffect(() => {
    let alive = true;
    setChat(null);
    setError('');
    api().sharedChat(item.id).then((r) => {
      if (!alive) return;
      if (r?.ok) setChat(r.chat); else setError(r?.reason || 'Der Chat lässt sich gerade nicht laden.');
    }).catch((e) => { if (alive) setError(e?.message || String(e)); });
    return () => { alive = false; };
  }, [item.id]);
  const openInAsk = () => { if (chat?.url) api().openLink(chat.url); };

  return (
    <div className="shared-view" data-shared-chat={item.id}>
      <header className="team-head">
        <div className="team-title">
          <Icon name="folder" size={16} />
          <h1>{chat?.title || item.title}</h1>
        </div>
        <div className="team-actions">
          <span className="muted shared-where">{item.folderName} · {item.ownerName ? `von ${item.ownerName}` : 'geteilt'}</span>
          <button type="button" id="shared-open-ask" className="btn small" onClick={openInAsk} disabled={!chat?.url}
            title={chat?.write ? 'Im Browser bei ASK öffnen und dort weiterschreiben' : 'Im Browser bei ASK öffnen'}>
            <Icon name="globe" size={14} /> {chat?.write ? 'Im Browser weiterschreiben' : 'Im Browser öffnen'}
          </button>
        </div>
      </header>
      <p className="shared-note muted" role="note">Geteilter Chat aus ASK, hier nur zum Lesen.</p>
      <div className="shared-messages">
        {!chat && !error ? <p className="muted">Lädt …</p> : null}
        {error ? <p className="error">{error}</p> : null}
        {chat && !chat.messages.length ? <p className="muted">Dieser Chat ist noch leer.</p> : null}
        {(chat?.messages || []).map((m) => (
          <div key={m.id} className={`shared-msg ${m.role}`}>
            <div className="shared-who">
              {m.role === 'user' ? <Avatar name={m.name || item.ownerName} size={16} /> : <Icon name="spark" size={14} />}
              <span>{m.role === 'user' ? m.name || item.ownerName || 'Person' : m.name || 'ASK'}</span>
              {m.time ? <span className="muted">{formatTime(m.time)}</span> : null}
            </div>
            <div className="shared-text">
              <Markdown text={m.text} onLink={(u) => api().openLink(u)} onCopy={onCopy} />
              {m.files ? <p className="muted">{m.files === 1 ? '1 Anhang' : `${m.files} Anhänge`} (im Browser sichtbar)</p> : null}
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}
