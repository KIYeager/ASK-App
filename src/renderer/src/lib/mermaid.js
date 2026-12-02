// Mermaid-Diagramme in Antworten (ENTSCHEIDE E117), wie Open WebUI: ```mermaid wird als Diagramm gezeichnet.
// Mermaid ist gross und wird erst geladen, wenn ein Diagramm vorkommt. securityLevel «strict»: keine Klick-Aktionen
// und kein HTML in Beschriftungen, Mermaid bereinigt das SVG selbst (DOMPurify).
let loading = null;
let seq = 0;
const cache = new Map(); // Hell/Dunkel + Code → { svg } oder { error }
const CACHE_MAX = 60;

const dark = () => typeof window !== 'undefined' && window.matchMedia?.('(prefers-color-scheme: dark)').matches;

function load() {
  loading ||= import('mermaid').then(({ default: mermaid }) => mermaid).catch((e) => { loading = null; throw e; });
  return loading;
}

// SVG des Diagramms oder { error } mit der Meldung von Mermaid
export async function renderMermaid(code) {
  const theme = dark() ? 'dark' : 'default';
  const key = `${theme}\n${code}`;
  if (cache.has(key)) return cache.get(key);
  let result;
  try {
    const mermaid = await load();
    mermaid.initialize({ startOnLoad: false, securityLevel: 'strict', theme, fontFamily: 'inherit', suppressErrorRendering: true });
    const { svg } = await mermaid.render(`ask-mermaid-${++seq}`, code);
    result = { svg };
  } catch (e) {
    result = { error: String(e?.message || e).split('\n').slice(0, 3).join(' ') };
    // Mermaid lässt bei Fehlern manchmal sein Hilfselement («d» + id) im Dokument zurück
    document.getElementById(`dask-mermaid-${seq}`)?.remove();
  }
  if (cache.size >= CACHE_MAX) cache.delete(cache.keys().next().value);
  cache.set(key, result);
  return result;
}

export function cachedMermaid(code) {
  return cache.get(`${dark() ? 'dark' : 'default'}\n${code}`) || null;
}

// Alle fertigen Mermaid-Blöcke unter root zeichnen. Bekannte Diagramme kommen sofort aus dem Speicher, damit sie beim
// Streamen des restlichen Texts nicht flackern.
export function drawMermaid(root) {
  root.querySelectorAll('.mermaid-block[data-mermaid="1"]:not([data-drawn])').forEach((block) => {
    block.setAttribute('data-drawn', '1');
    const code = block.querySelector('pre code')?.textContent || '';
    const show = (r) => {
      if (!block.isConnected) return;
      const view = block.querySelector('.mermaid-view');
      const toggle = block.querySelector('.mermaid-toggle');
      if (r.svg) {
        view.innerHTML = r.svg;
        view.hidden = false;
        block.querySelector('pre').hidden = true;
        toggle.hidden = false;
        block.classList.add('drawn');
      } else {
        view.textContent = `Diagramm lässt sich nicht zeichnen: ${r.error}`;
        view.classList.add('mermaid-error');
        view.hidden = false;
      }
    };
    const known = cachedMermaid(code);
    if (known) show(known);
    else renderMermaid(code).then(show, () => {});
  });
}

// «Code» / «Diagramm» im Kopf des Blocks
export function toggleMermaid(button) {
  const block = button.closest('.mermaid-block');
  const pre = block?.querySelector('pre');
  const view = block?.querySelector('.mermaid-view');
  if (!pre || !view) return;
  const showCode = pre.hidden;
  pre.hidden = !showCode;
  view.hidden = showCode;
  button.textContent = showCode ? 'Diagramm' : 'Code';
}
