// Neue Seitenleiste (ENTSCHEIDE E124): Chats nach Tagen gruppieren und rechts eine kurze Zeit zeigen.
// Gerechnet wird in der Ortszeit des Laptops; «Diese Woche» beginnt am Montag.

export const DAY_GROUPS = ['Heute', 'Gestern', 'Diese Woche', 'Älter'];
const WEEKDAYS = ['So', 'Mo', 'Di', 'Mi', 'Do', 'Fr', 'Sa'];
const pad = (n) => String(n).padStart(2, '0');

function startOfDay(ms, minusDays = 0) {
  const d = new Date(ms);
  d.setHours(0, 0, 0, 0);
  // setDate statt minus 24 h: Bei der Umstellung auf Sommer- oder Winterzeit hat ein Tag 23 oder 25 Stunden
  d.setDate(d.getDate() - minusDays);
  return d.getTime();
}

export function dayGroup(ms, now = Date.now()) {
  if (ms >= startOfDay(now)) return 'Heute'; // auch Zeiten in der Zukunft (Uhr eines anderen Geräts)
  if (ms >= startOfDay(now, 1)) return 'Gestern';
  const sinceMonday = (new Date(now).getDay() + 6) % 7;
  if (ms >= startOfDay(now, sinceMonday)) return 'Diese Woche';
  return 'Älter';
}

// Heute und gestern die Uhrzeit, diese Woche der Wochentag, sonst das Datum (mit Jahr, wenn es nicht dieses ist)
export function sideTime(ms, now = Date.now()) {
  if (!Number.isFinite(ms)) return '';
  const d = new Date(ms);
  const group = dayGroup(ms, now);
  if (group === 'Heute' || group === 'Gestern') return `${pad(d.getHours())}:${pad(d.getMinutes())}`;
  if (group === 'Diese Woche') return WEEKDAYS[d.getDay()];
  const year = d.getFullYear() === new Date(now).getFullYear() ? '' : String(d.getFullYear()).slice(2);
  return `${pad(d.getDate())}.${pad(d.getMonth() + 1)}.${year}`;
}

// Chats in die Gruppen Heute, Gestern, Diese Woche, Älter; innerhalb einer Gruppe bleibt die Reihenfolge. Leere Gruppen fehlen.
export function dayGroups(chats, now = Date.now()) {
  const by = new Map(DAY_GROUPS.map((g) => [g, []]));
  for (const c of chats) by.get(dayGroup(c.updated, now)).push(c);
  return DAY_GROUPS.filter((g) => by.get(g).length).map((label) => ({ label, chats: by.get(label) }));
}
