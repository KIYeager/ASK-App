// Mindmap der Agents (ENTSCHEIDE E108): der Orchestrator in der Mitte, die Worker als Äste, ihre Prüfer als Zweige
// daran. Reine Funktion über workflowOf (chatModel.mjs), damit sie sich ohne Oberfläche prüfen lässt.
// Breite Ansicht: Äste nach links und rechts verteilt; schmale: alle nach rechts.

export const MAP_NODE = { w: 112, h: 42, root: 96 };
const COL = 126; // Abstand der Ebenen
const ROW = 52; // Abstand der Knoten untereinander
const LANE_GAP = 14;

const short = (t, n) => { const s = String(t || ''); return s.length > n ? `${s.slice(0, n - 1)}…` : s; };

// Kurze Beschriftung am Zweig Worker → Prüfer
export function edgeLabel(link) {
  if (!link) return '';
  if (link.state === 'live') return /bessert nach/.test(link.text) ? 'behebt' : /Runde (\d+)/.test(link.text) ? `prüft R${link.text.match(/Runde (\d+)/)[1]}` : 'prüft';
  if (link.state === 'ok') return /(\d+) Runden/.test(link.text) ? `✓ ${link.text.match(/(\d+) Runden/)[1]} R.` : '✓ ok';
  if (link.state === 'befunde') return /fehlgeschlagen/.test(link.text) ? 'Fehler' : 'Befunde';
  return 'wartet';
}

function curve(x1, y1, x2, y2) {
  const mx = (x1 + x2) / 2;
  return `M ${x1} ${y1} C ${mx} ${y1}, ${mx} ${y2}, ${x2} ${y2}`;
}

export function agentMap(wf, { twoSided = false } = {}) {
  const lanes = wf?.lanes || [];
  const height = (l) => Math.max(1, l.checks.length) * ROW;
  // Seiten: abwechselnd so, dass beide etwa gleich hoch werden
  const sides = { 1: [], [-1]: [] };
  const used = { 1: 0, [-1]: 0 };
  for (const l of lanes) {
    const side = !twoSided || used[1] <= used[-1] ? 1 : -1;
    sides[side].push(l);
    used[side] += height(l) + LANE_GAP;
  }
  const nodes = [{ id: 'orchestrator', kind: 'root', x: 0, y: 0, w: MAP_NODE.root, role: 'Orchestrator', titel: wf?.orchestrator?.text || '', status: wf?.orchestrator?.live ? 'arbeitet' : 'fertig' }];
  const edges = [];
  const hw = MAP_NODE.w / 2;
  for (const side of [1, -1]) {
    const list = sides[side];
    const total = list.reduce((s, l) => s + height(l), 0) + Math.max(0, list.length - 1) * LANE_GAP;
    let y = -total / 2;
    for (const l of list) {
      const h = height(l);
      const wy = y + h / 2;
      const wx = side * COL;
      const w = l.worker;
      const wid = `w:${l.key}`;
      nodes.push({ id: wid, agent: w.id, kind: 'worker', side, x: wx, y: wy, role: w.role, titel: w.titel, status: w.status || 'wartet', korrekturen: w.korrekturen || 0 });
      edges.push({ id: `e:${wid}`, from: 'orchestrator', to: wid, state: w.status === 'arbeitet' || w.status === 'prüft' ? 'live' : w.status === 'fehler' ? 'bad' : w.status === 'fertig' ? 'done' : 'wartet',
        d: curve(side * MAP_NODE.root / 2, 0, wx - side * hw, wy) });
      l.checks.forEach((c, k) => {
        const cy = y + k * ROW + ROW / 2;
        const cx = side * 2 * COL;
        const cid = `c:${l.key}:${k}`;
        // Stand der Absprache steht im Knoten des Prüfers (auf den kurzen Zweigen fände er keinen Platz)
        nodes.push({ id: cid, agent: c.id, kind: 'check', side, x: cx, y: cy, role: c.role, titel: c.titel, status: c.status || 'wartet', runden: c.runden, ergebnis: c.ergebnis || '',
          badge: edgeLabel(c.link), badgeState: c.link.state === 'befunde' ? 'bad' : c.link.state, link: c.link.text });
        edges.push({ id: `e:${cid}`, from: wid, to: cid, state: c.link.state === 'befunde' ? 'bad' : c.link.state, title: c.link.text, d: curve(wx + side * hw, wy, cx - side * hw, cy) });
      });
      y += h + LANE_GAP;
    }
  }
  const half = (n) => (n.w || MAP_NODE.w) / 2;
  const ys = nodes.map((n) => n.y);
  const pad = 10;
  const box = { x: Math.min(...nodes.map((n) => n.x - half(n))) - pad, y: Math.min(...ys) - MAP_NODE.h / 2 - pad, w: 0, h: 0 };
  box.w = Math.max(...nodes.map((n) => n.x + half(n))) + pad - box.x;
  box.h = Math.max(...ys) + MAP_NODE.h / 2 + pad - box.y;
  return { nodes: nodes.map((n) => ({ ...n, short: short(n.titel, n.kind === 'root' ? 14 : 15) })), edges, box };
}
