import { useEffect, useState } from 'react';
import Icon from './Icon.jsx';
import { dauer, roleOf, workflowOf } from '../lib/chatModel.mjs';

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
    <div className={`agent-card st-${a.status}${open ? ' open' : ''}`} data-agent={a.nr} data-id={a.id}>
      <button type="button" className="agent-head" onClick={onToggle} aria-expanded={open}>
        <span className="agent-name">Agent {a.nr} · {a.titel}{a.korrektur ? <span className="agent-fix" title="Teilaufgabe zur Korrektur zurückgegeben">↺ Korrektur {a.korrektur}</span> : null}</span>
        <span className="agent-typ">{roleOf(a.typ)}</span>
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
      {a.prueft ? <div className="agent-link muted">prüft «{a.prueft}»{a.ergebnis ? ` · ${a.ergebnis === 'ok' ? 'ok' : a.ergebnis === 'befunde' ? 'Befunde' : 'Fehler'}` : ''}</div> : null}
      {a.von ? <div className="agent-link muted">Korrektur nach Befunden von «{a.von}»</div> : null}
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

const ROLE_ICON = { Orchestrator: 'target', Explorer: 'search', Worker: 'pen', Security: 'shield', Reviewer: 'eye', Tester: 'check', Doku: 'book' };

function Node({ a, role, onPick, checker }) {
  return (
    <button type="button" className={`wf-node st-${a.status || 'wartet'}${checker ? ' checker' : ''}`} onClick={() => a.id && onPick(a.id)} title={`${role} · ${a.titel}: ${STATUS[a.status]?.text || a.status || ''}`}>
      <span className="wf-role"><Icon name={ROLE_ICON[role] || 'hilfsagent'} size={12} /> {role}</span>
      <span className="wf-title">{a.titel}</span>
      <span className="wf-state">{STATUS[a.status]?.text || a.status}{a.korrekturen ? ` · ↺ ${a.korrekturen}` : ''}</span>
    </button>
  );
}

// Workflow (E105): Orchestrator oben, pro Worker eine Bahn mit Prüfern und der Absprache, darunter der Verlauf
function Workflow({ data, onPick }) {
  const wf = workflowOf(data);
  if (!wf.lanes.length) return null;
  return (
    <section className="workflow" aria-label="Workflow">
      <div className={`wf-orch${wf.orchestrator.live ? ' live' : ''}`}>
        <span className="wf-role"><Icon name="target" size={13} /> Orchestrator</span>
        <span className="wf-orch-text">{wf.orchestrator.text}</span>
      </div>
      <div className="wf-lanes">
        {wf.lanes.map((l) => (
          <div key={l.key} className="wf-lane">
            <Node a={l.worker} role={l.worker.role} onPick={onPick} />
            {l.checks.map((c) => (
              <div key={c.id} className="wf-check">
                <div className={`wf-link s-${c.link.state}`}><span className="wf-arrow" aria-hidden="true">⇄</span> {c.link.text}</div>
                <Node a={c} role={c.role} onPick={onPick} checker />
              </div>
            ))}
          </div>
        ))}
      </div>
      {wf.log.length ? (
        <details className="wf-log" open>
          <summary>Verlauf</summary>
          <ol>
            {wf.log.map((x, i) => (
              <li key={i} className={`s-${x.state}`}><span className="wf-from">{x.from}</span> → <span className="wf-to">{x.to}</span>: {x.text}</li>
            ))}
          </ol>
        </details>
      ) : null}
    </section>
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
      <Workflow data={data} onPick={(id) => { setOpen(id); setTimeout(() => document.querySelector(`.agent-card[data-id="${CSS.escape(id)}"]`)?.scrollIntoView({ block: 'nearest' }), 0); }} />
      <div className="agents-list">
        {agents.map((a) => <AgentCard key={a.id} a={a} now={now} open={open === a.id} onToggle={() => setOpen(open === a.id ? null : a.id)} />)}
      </div>
    </div>
  );
}
