import { useEffect, useRef, useState } from 'react';
import Icon from './Icon.jsx';
import Markdown from './Markdown.jsx';
import { api } from '../api.js';

// Kanal (ENTSCHEIDE E109, E128): Nachrichten eines Kanals von ASK, alle 3 Sekunden neu geholt. «@ASK» holt den Agenten
// dieser App dazu; er arbeitet im Ordner des Kanals (auch im gemeinsamen Dokument rechts) und antwortet allen. Wer den
// Kanal erstellt hat, kann ihn hier löschen.
const POLL_MS = 3000;
const dayTime = (t) => {
  const d = new Date(t);
  const today = new Date();
  const time = d.toLocaleTimeString('de-CH', { hour: '2-digit', minute: '2-digit' });
  return d.toDateString() === today.toDateString() ? time : `${d.toLocaleDateString('de-CH', { day: 'numeric', month: 'numeric' })} ${time}`;
};

export default function GroupView({ group, models = [], onModel, onDoc, onMembers, onAskChat, onAsked, onSeen, onDelete, notice }) {
  const [messages, setMessages] = useState(null);
  const [me, setMe] = useState('');
  const [text, setText] = useState('');
  const [sending, setSending] = useState(false);
  const [asking, setAsking] = useState(false);
  const [error, setError] = useState('');
  const list = useRef(null);
  const atEnd = useRef(true);

  const load = async () => {
    const r = await api().groupsMessages(group.id);
    if (!r?.ok) { setError(r?.reason || 'Die Nachrichten lassen sich gerade nicht laden.'); return; }
    setError('');
    setMe(r.me || '');
    // Was hier steht, ist gelesen (für die Zahl in der Seitenleiste)
    const newest = Math.max(0, ...(r.messages || []).map((m) => Number(m.time) || 0));
    if (newest) onSeen?.(newest);
    setMessages((old) => {
      const next = r.messages || [];
      // Antwort von ASK angekommen: «ASK arbeitet» weg
      if (old && next.some((m) => m.ask && !old.some((o) => o.id === m.id))) setAsking(false);
      return old && old.length === next.length && old.at(-1)?.id === next.at(-1)?.id ? old : next;
    });
  };
  useEffect(() => {
    setMessages(null);
    load();
    const t = setInterval(load, POLL_MS);
    const off = api().onTeamsChanged?.((d) => { if (!d?.deleted && (!d?.id || d.id === group.id)) load(); });
    return () => { clearInterval(t); if (typeof off === 'function') off(); };
  }, [group.id]);
  useEffect(() => {
    const el = list.current;
    if (el && atEnd.current) el.scrollTop = el.scrollHeight;
  }, [messages, asking]);

  const send = async () => {
    const t = text.trim();
    if (!t || sending) return;
    setSending(true);
    const r = await api().groupsSend(group.id, t);
    setSending(false);
    if (!r?.ok) { notice?.(r?.reason || 'Senden ging nicht.'); return; }
    setText('');
    atEnd.current = true;
    if (r.ask) { setAsking(true); onAsked?.(r.chat || ''); }
    if (r.warnung) notice?.(r.warnung);
    load();
  };

  return (
    <div className="group-view" data-group={group.id}>
      <header className="team-head">
        <div className="team-title">
          <Icon name="user" size={16} />
          <h1>{group.name}</h1>
        </div>
        <div className="team-actions">
          {/* Modell, mit dem ASK in diesem Kanal antwortet (E111) */}
          <label className="team-model" title="Mit diesem Modell antwortet ASK, wenn jemand @ASK schreibt">
            <span className="muted">ASK:</span>
            <select id="group-model" value={group.model || ''} onChange={(e) => onModel?.(e.target.value)} aria-label="Modell für ASK in diesem Kanal">
              <option value="">Wie in der App</option>
              {models.map((m) => <option key={m.id} value={m.id}>{m.name}</option>)}
            </select>
          </label>
          {group.doc ? <button type="button" id="group-doc" className="btn small" onClick={onDoc} title="Gemeinsames Dokument rechts öffnen"><Icon name="doc" size={14} /> Dokument</button> : null}
          <button type="button" id="group-members" className="btn small" onClick={onMembers}><Icon name="user" size={14} /> Mitglieder</button>
          {onAskChat ? <button type="button" id="group-ask-chat" className="btn small" onClick={onAskChat} title="Was ASK für den Kanal gemacht hat, Schritt für Schritt"><Icon name="spark" size={14} /> Arbeit von ASK</button> : null}
          {onDelete ? <button type="button" id="group-delete" className="icon-btn" onClick={onDelete} title="Kanal löschen (für alle)" aria-label="Kanal löschen"><Icon name="trash" size={15} /></button> : null}
        </div>
      </header>
      {group.warnung ? <p className="group-warning" role="status">{group.warnung}</p> : null}
      <div className="group-messages" ref={list} onScroll={(e) => { const el = e.currentTarget; atEnd.current = el.scrollHeight - el.scrollTop - el.clientHeight < 40; }}>
        {messages === null ? <p className="muted">Lädt …</p> : null}
        {messages && !messages.length ? <p className="muted group-empty">Noch keine Nachrichten. Schreib in den Kanal, oder hol mit <strong>@ASK</strong> ASK dazu.</p> : null}
        {(messages || []).map((m) => {
          const mine = m.user === me && !m.ask;
          return (
            <div key={m.id} className={`group-msg${mine ? ' mine' : ''}${m.ask ? ' ask' : ''}${m.doc ? ' doc' : ''}`}>
              {!mine ? <div className="group-who">{m.ask ? 'ASK' : m.name}</div> : null}
              <div className="group-bubble">
                {m.doc ? (
                  <button type="button" className="link" onClick={onDoc}><Icon name="doc" size={14} /> {m.text.replace(/^📄\s*/, '')}</button>
                ) : (
                  <Markdown text={m.ask ? m.text.replace(/^🤖\s*ASK:\s*/, '') : m.text} onLink={(u) => api().openLink(u)} />
                )}
              </div>
              <div className="group-time">{dayTime(m.time)}{m.replies ? ` · ${m.replies} Antworten im Browser` : ''}</div>
            </div>
          );
        })}
        {asking ? <div className="group-msg ask pending"><div className="group-who">ASK</div><div className="group-bubble"><span className="spin small" aria-hidden="true" /> ASK arbeitet …</div></div> : null}
      </div>
      {error ? <p className="error group-error">{error}</p> : null}
      <form className="group-composer" onSubmit={(e) => { e.preventDefault(); send(); }}>
        <textarea id="group-input" value={text} rows={2} placeholder="Nachricht an den Kanal · @ASK holt ASK dazu" aria-label="Nachricht an den Kanal"
          onChange={(e) => setText(e.target.value)} onKeyDown={(e) => { if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) { e.preventDefault(); send(); } }} />
        <button id="group-send" type="submit" className="btn primary" disabled={!text.trim() || sending} aria-label="Senden"><Icon name="send" size={15} /></button>
      </form>
    </div>
  );
}
