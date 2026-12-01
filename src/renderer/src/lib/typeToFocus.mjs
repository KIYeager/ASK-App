// Lostippen (ENTSCHEIDE E115): Wer im Chat gescrollt oder etwas angeklickt hat, kann einfach weiterschreiben. Ein
// Buchstabe landet dann im Eingabefeld, und Tab springt dorthin, wenn gerade nichts gewählt ist. Reine Funktionen,
// damit sie sich mit node --test prüfen lassen; das Element wird nur über tagName, type und isContentEditable gelesen.

// input-Arten, die kein Text sind (dort tippen geht ins Eingabefeld)
const NOT_TEXT = new Set(['checkbox', 'radio', 'button', 'submit', 'reset', 'range', 'color', 'file', 'image']);

// Ist das Element ein Feld, in das man selbst schreibt (Suche, Doc, Formular, Eingabefeld)?
export function isTextField(el) {
  if (!el) return false;
  if (el.isContentEditable) return true;
  const tag = String(el.tagName || '').toUpperCase();
  if (tag === 'TEXTAREA' || tag === 'SELECT') return true;
  if (tag === 'INPUT') return !NOT_TEXT.has(String(el.type || 'text').toLowerCase());
  return false;
}

// Was mit einer Taste geschehen soll: 'type' (Zeichen ins Eingabefeld), 'tab' (Fokus ins Eingabefeld) oder null.
// blocked: Dialog, Menü, Einführung, Anmeldung oder Suche offen, oder es gibt kein Eingabefeld.
export function typeToFocus(e, active, body, blocked) {
  if (blocked || !e || e.defaultPrevented) return null;
  if (e.ctrlKey || e.metaKey || e.altKey) return null; // Tastenkürzel wie Ctrl+C bleiben, was sie sind
  if (e.key === 'Tab') return !e.shiftKey && (!active || active === body) ? 'tab' : null;
  if (typeof e.key !== 'string' || e.key.length !== 1 || e.key === ' ') return null; // Leertaste scrollt und drückt Knöpfe
  return isTextField(active) ? null : 'type';
}
