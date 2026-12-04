// Ctrl+K (aus der Fork): unscharfe Suche über Chats und Projekte. Rein, damit sie Tests hat.

const norm = (s) => String(s || '').toLowerCase().normalize('NFD').replace(/[̀-ͯ]/g, '').replace(/ß/g, 'ss');

// Punkte für einen Treffer: alle Zeichen der Suche der Reihe nach im Text. Höher: zusammenhängend, am Wortanfang,
// früh im Text. -1: kein Treffer.
export function fuzzyScore(query, text) {
  const q = norm(query).replace(/\s+/g, '');
  const t = norm(text);
  if (!q) return 0;
  const direct = t.indexOf(q);
  if (direct >= 0) return 1000 - direct + (direct === 0 || /\W/.test(t[direct - 1]) ? 200 : 0);
  let score = 0;
  let at = -1;
  let run = 0;
  for (const c of q) {
    const i = t.indexOf(c, at + 1);
    if (i < 0) return -1;
    run = i === at + 1 ? run + 1 : 0;
    score += 10 + run * 5 + (i === 0 || /\W/.test(t[i - 1]) ? 15 : 0) - Math.min(i - at - 1, 10);
    at = i;
  }
  return score;
}

// Einträge aus den Gruppen der Seitenleiste: Projekte und Chats (auch archivierte, die stehen hinten)
export function switcherItems(groups, query, limit = 30) {
  const items = [];
  for (const g of groups || []) {
    if (!g.free && !g.shared && !g.missing) items.push({ kind: 'project', folder: g.folder, title: g.name, sub: 'Projekt', color: g.color });
    for (const c of g.chats || []) {
      items.push({ kind: 'chat', folder: g.folder, id: c.id, title: c.title, sub: g.shared ? `Geteilt · ${g.name}` : g.free ? 'Chats' : g.name, archived: !!c.archived, updated: c.updated || 0 });
    }
  }
  if (!String(query || '').trim()) {
    return items.filter((i) => i.kind === 'chat' && !i.archived).sort((a, b) => b.updated - a.updated).slice(0, limit);
  }
  return items
    .map((i) => ({ i, s: Math.max(fuzzyScore(query, i.title), fuzzyScore(query, `${i.sub} ${i.title}`) - 50) - (i.archived ? 100 : 0) }))
    .filter((x) => x.s >= 0)
    .sort((a, b) => b.s - a.s || (b.i.updated || 0) - (a.i.updated || 0))
    .slice(0, limit)
    .map((x) => x.i);
}
