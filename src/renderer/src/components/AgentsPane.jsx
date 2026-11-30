import { useEffect, useRef, useState } from 'react';
import Icon from './Icon.jsx';
import { dauer, roleOf, workflowOf } from '../lib/chatModel.mjs';
import { MAP_NODE, agentMap } from '../lib/agentmap.mjs';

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
        {a.kontext ? <span className={`agent-ctx${a.kontext >= 70 ? ' tight' : ''}`} title="So viel des Kontextfensters belegt dieser Subagent">Kontext {a.kontext} %</span> : null}
        {a.komprimiert ? <span className="agent-ctx" title="Ältere Ergebnisse gekürzt, um Platz zu sparen">komprimiert</span> : null}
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

// Mindmap (E108): Orchestrator in der Mitte, Worker als Äste, Prüfer als Zweige; laufende Verbindungen animiert.
// Darüber «Jetzt» (wer gerade mit wem), darunter der Verlauf.
function useWidth(ref) {
  const [w, setW] = useState(360);
  useEffect(() => {
    if (!ref.current || typeof ResizeObserver === 'undefined') return undefined;
    const ro = new ResizeObserver(([e]) => setW(Math.round(e.contentRect.width)));
    ro.observe(ref.current);
    return () => ro.disconnect();
  }, [ref]);
  return w;
}

function MapNode({ n, onPick }) {
  const { h } = MAP_NODE;
  const w = n.w || MAP_NODE.w;
  const status = STATUS[n.status]?.text || n.status || '';
  const pick = () => n.agent && onPick(n.agent);
  return (
    <g className={`am-node k-${n.kind} st-${n.status}`} transform={`translate(${n.x - w / 2} ${n.y - h / 2})`} onClick={pick}
      onKeyDown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); pick(); } }} role={n.agent ? 'button' : undefined} tabIndex={n.agent ? 0 : undefined}
      data-agent-id={n.agent || undefined}>
      <title>{`${n.role} · ${n.titel}${n.kind === 'root' ? '' : ` · ${status}`}${n.link ? `\n${n.link}` : ''}`}</title>
      <rect width={w} height={h} rx={n.kind === 'root' ? h / 2 : 9} />
      <clipPath id={`amc-${n.id.replace(/[^a-z0-9]/gi, '_')}`}><rect x={4} width={w - 8} height={h} /></clipPath>
      <g clipPath={`url(#amc-${n.id.replace(/[^a-z0-9]/gi, '_')})`}>
      <text x={n.kind === 'root' ? w / 2 : 10} y={16} className="am-role" textAnchor={n.kind === 'root' ? 'middle' : 'start'}>
        {n.role}{n.korrekturen ? ` · ↺${n.korrekturen}` : ''}
        {n.badge ? <tspan className={`am-badge s-${n.badgeState}`}>{` · ${n.badge}`}</tspan> : n.kind !== 'root' && status ? ` · ${status}` : ''}
      </text>
      <text x={n.kind === 'root' ? w / 2 : 10} y={32} className="am-title" textAnchor={n.kind === 'root' ? 'middle' : 'start'}>{n.short}</text>
      </g>
    </g>
  );
}

function AgentMap({ wf, onPick }) {
  const ref = useRef(null);
  const width = useWidth(ref);
  const map = agentMap(wf, { twoSided: width >= 600 });
  // Lesbar bleiben: höchstens auf 80 % verkleinern, sonst seitlich scrollen
  const scale = Math.max(0.8, Math.min(1, width / map.box.w));
  return (
    <div ref={ref} className="am-wrap">
      <svg className="agent-map" viewBox={`${map.box.x} ${map.box.y} ${map.box.w} ${map.box.h}`} width={map.box.w * scale} height={map.box.h * scale} role="img" aria-label="Mindmap der Agents">
        {map.edges.map((e) => <path key={e.id} className={`am-edge s-${e.state}`} d={e.d}><title>{e.title || ''}</title></path>)}
        {map.nodes.map((n) => <MapNode key={n.id} n={n} onPick={onPick} />)}
      </svg>
    </div>
  );
}

// Workflow (E105, als Mindmap E108)
function Workflow({ data, onPick }) {
  const wf = workflowOf(data);
  if (!wf.lanes.length) return null;
  const now = wf.lanes.flatMap((l) => l.checks.filter((c) => c.link.state === 'live').map((c) => c.link.text));
  return (
    <section className="workflow" aria-label="Workflow">
      <ul className="wf-now">
        <li className={wf.orchestrator.live ? 's-live' : ''}><strong>Orchestrator</strong> {wf.orchestrator.text}</li>
        {now.map((t) => <li key={t} className="s-live"><span className="wf-arrow" aria-hidden="true">⇄</span> {t}</li>)}
      </ul>
      <AgentMap wf={wf} onPick={onPick} />
      {wf.log.length ? (
        <details className="wf-log">
          <summary>Verlauf ({wf.log.length})</summary>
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
