// Chats eines geteilten Ordners (ENTSCHEIDE E125): die Liste aus ASK und die eigenen Chats aus der App zusammen.
// Ein eigener Chat, den ASK schon kennt (remote), steht nur einmal da, als Chat der App zum Weiterschreiben. Der offene,
// noch leere Chat steht als «Neuer Chat» dabei, bis er die erste Nachricht hat. Neueste zuerst.
export function mergeShared(remote = [], local = null, me = '', chatId = '') {
  const own = (local?.chats || []).filter((c) => !c.archived || (local.current && c.id === chatId));
  const mine = local?.current && chatId && !own.some((c) => c.id === chatId)
    ? [{ id: chatId, title: 'Neuer Chat', updated: Date.now(), placeholder: true }, ...own] : own;
  const known = new Set(mine.map((c) => c.remote).filter(Boolean));
  const rows = [
    ...mine.map((c) => ({ id: c.id, title: c.title || 'Neuer Chat', updated: c.updated || 0, ownerName: me, local: true, placeholder: !!c.placeholder })),
    ...remote.filter((c) => !known.has(c.id)).map((c) => ({ ...c, local: false })),
  ];
  return rows.sort((a, b) => (b.updated || 0) - (a.updated || 0));
}
