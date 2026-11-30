import { useEffect, useState } from 'react';
import Icon from './Icon.jsx';
import { dauer } from '../lib/chatModel.mjs';

// Ansicht «Agents» (ENTSCHEIDE E100): oben die Aufgabenliste des Haupt-Agenten mit dem zuständigen Subagent und die
// Phase, darunter pro Subagent eine Karte mit Typ, Status, aktuellem Schritt («● Lesen(…)»), Laufzeit und Schritten.
// Ein Klick auf eine Karte zeigt alle Schritte und den Bericht. Daten: agentsOf (chatModel.mjs).

const STATUS = {
  wartet: { text: 'wartet', icon: 'history' },
  arbeitet: { text: 'arbeitet', icon: 'reload' },
  prüft: { text: 'prüft', icon: 'eye' },
  zurückgewiesen: { text: 'zurückgewiesen', icon: 'undo' },
  fertig: { text: 'fertig', icon: 'check' },
  fehler: { text: 'Fehler', icon: 'alert' },
};

const PHASE = { abarbeiten: 'Teilaufgaben laufen', zusammenführen: 'Zusammenführen', fertig: 'Fertig', gestoppt: 'Gestoppt' };

function stepText(s) {
  if (!s) return '';
  return `${s.label}(${s.detail || ''})`;
}

function useNow(active) {
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    if (!active) return undefined;
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, [active]);
  return now;
}

function AgentCard({ a, open, onToggle, now }) {
  const st = STATUS[a.status] || STATUS.wartet;
  const ms = a.status === 'arbeitet' && a.start ? now - a.start : a.ms;
  const done = a.steps.filter((s) => s.ok !== undefined).length;
  return (
    <div className={`agent-card st-${a.status}${open ? ' open' : ''}`} data-agent={a.nr}>
      <button type="button" className="agent-head" onClick={onToggle} aria-expanded={open}>
        <span className="agent-name">Agent {a.nr} · {a.titel}{a.korrektur ? <span className="agent-fix" title="Teilaufgabe zur Korrektur zurückgegeben">↺ Korrektur {a.korrektur}</span> : null}</span>
        <span className="agent-typ">{a.typ}</span>
      </button>
      <div className="agent-meta">
        <span className={`agent-status s-${a.status}`}><Icon name={st.icon} size={12} /> {st.text}{a.status === 'wartet' && a.wartetAuf ? ` auf ${a.wartetAuf}` : ''}</span>
        {ms > 0 ? <span>{dauer(ms)}</span> : null}
        <span>{done} {done === 1 ? 'Schritt' : 'Schritte'}</span>
      </div>
      {a.current && a.status !== 'fertig' ? (
        <div className="agent-step" title={stepText(a.current)}>
          <span className={`dot${a.current.ok === false ? ' bad' : ''}`}>●</span> {stepText(a.current)}
        </div>
      ) : null}
      {open ? (
        <div className="agent-detail">
          {a.dateien.length ? <p className="agent-files muted">Dateien: {a.dateien.join(', ')}</p> : null}
          {a.steps.length ? (
            <ul className="agent-steps">
              {a.steps.map((s) => (
                <li key={s.i} className={s.ok === false ? 'bad' : s.ok === undefined ? 'live' : ''}>
                  <span className="dot">●</span> {stepText(s)}{s.summary ? <span className="muted"> – {s.summary}</span> : null}
                </li>
              ))}
            </ul>
          ) : <p className="muted">Noch keine Schritte.</p>}
          {a.bericht ? <pre className="agent-report">{a.bericht}</pre> : null}
        </div>
      ) : null}
    </div>
  );
}

export default function AgentsPane({ data, running }) {
  const [open, setOpen] = useState(null);
  const now = useNow(running);
  const { phase, tasks, agents } = data || { phase: null, tasks: [], agents: [] };
  if (!agents.length) {
    return (
      <div className="agents-pane empty">
        <p className="muted">Hier erscheinen die Subagents, sobald ASK einen grossen Auftrag aufteilt. Jeder arbeitet einen Teil ab und gibt einen Bericht zurück.</p>
      </div>
    );
  }
  return (
    <div className="agents-pane">
      <div className="agents-phase">
        <span>Phase</span>
        <strong className={`phase p-${phase}`}>{PHASE[phase] || phase}</strong>
      </div>
      {tasks.length ? (
        <div className="agents-tasks">
          <div className="agents-label">Aufgaben</div>
          <ul>
            {tasks.map((t, i) => (
              <li key={i} className={t.done ? 'done' : t.status === 'in_arbeit' ? 'busy' : ''}>
                <span className="box">{t.done ? '☑' : t.status === 'in_arbeit' ? <span className="busy-ring" aria-label="in Arbeit" /> : '☐'}</span>
                <span className="text">{t.text}</span>
                <span className="who">{t.agent ? `Agent ${t.agent}` : 'Haupt-Agent'}</span>
              </li>
            ))}
          </ul>
        </div>
      ) : null}
      <div className="agents-list">
        {agents.map((a) => <AgentCard key={a.id} a={a} now={now} open={open === a.id} onToggle={() => setOpen(open === a.id ? null : a.id)} />)}
      </div>
    </div>
  );
}
