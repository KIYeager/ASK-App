import { useEffect, useState } from 'react';
import Icon from './Icon.jsx';
import { api } from '../api.js';
import ServerBar from './Servers.jsx';
import { COMMIT_PROMPT, HOOKS_PROMPT, fixPrompt } from '../lib/chatModel.mjs';

// Reiter von ASK Code (ENTSCHEIDE E102): «Änderungen» (alle Dateien, die sich in dieser Sitzung geändert haben, mit Diff
// und Zurücksetzen pro Datei) und «Terminal» (Befehle von ASK mit Ausgabe, dazu die Server). Eine eigene Eingabe hat
// das Terminal nicht: Eine interaktive Shell gibt es seit E39 nicht mehr.

const LABEL = { neu: 'neu', geändert: 'geändert', gelöscht: 'gelöscht', zurückgesetzt: 'zurückgesetzt' };

export function ChangesPane({ data, notice, onAsk, onReview, onChanged, running }) {
  const [open, setOpen] = useState(null); // { path, diff }
  const [reverted, setReverted] = useState(() => new Set());
  // Ein neuer Auftrag kann dieselben Dateien wieder ändern: «zurückgesetzt» von vorhin gilt dann nicht mehr
  useEffect(() => { if (running) { setReverted(new Set()); setOpen(null); } }, [running]);
  const { snapshot, files } = data || { snapshot: null, files: [] };
  if (!files.length) {
    return <div className="code-pane empty"><p className="muted">Noch keine Änderungen in dieser Sitzung. Was ASK an Dateien schreibt, ändert oder löscht, steht hier mit Vergleich.</p></div>;
  }
  const show = async (f) => {
    if (open?.path === f.path) { setOpen(null); return; }
    const r = await api().chatFileDiff(snapshot, f.path);
    setOpen({ path: f.path, diff: r?.ok ? r.diff || '(keine Unterschiede)' : r?.reason || 'Vergleich nicht möglich.' });
  };
  const revert = async (f) => {
    const r = await api().chatRevertFile(snapshot, f.path);
    if (r?.ok) {
      setReverted((s) => new Set([...s, f.path]));
      notice?.(`${f.path} ist auf dem Stand vor der Sitzung.`);
      setOpen(null);
      onChanged?.(); // Verlauf neu laden: Dort steht jetzt, dass die Datei zurückgesetzt ist
    } else if (r && !r.cancelled) notice?.(r.reason || 'Zurücksetzen nicht möglich.');
  };
  return (
    <div className="code-pane changes-pane">
      <div className="code-pane-head">
        <span className="muted">{files.length} {files.length === 1 ? 'Datei' : 'Dateien'} seit Beginn der Sitzung</span>
        {/* Knöpfe (E106): unabhängig prüfen lassen (/review) und hochladen mit Commit-Nachricht von ASK */}
        <span className="code-pane-actions">
          <button type="button" id="changes-review" className="btn small" disabled={running} onClick={() => onReview?.()} title="Ein Prüfer ohne den Verlauf schaut sich die Änderungen an (/review)"><Icon name="eye" size={13} /> Änderungen prüfen</button>
          <button type="button" id="changes-commit" className="btn small" onClick={() => onAsk?.(COMMIT_PROMPT)} title="ASK schreibt die Commit-Nachricht und lädt hoch; du bestätigst im Dialog"><Icon name="github" size={13} /> Commit …</button>
        </span>
      </div>
      <ul className="change-list">
        {files.map((f) => {
          const st = reverted.has(f.path) ? 'zurückgesetzt' : f.status;
          return (
            <li key={f.path} className={`change st-${st}`}>
              <div className="change-row">
                <button type="button" className="change-file" onClick={() => show(f)} aria-expanded={open?.path === f.path} title="Änderung ansehen">
                  <Icon name={open?.path === f.path ? 'chevDown' : 'chevRight'} size={12} /> <span className="path">{f.path}</span>
                </button>
                <span className={`change-st s-${st}`}>{LABEL[st] || st}</span>
                {st !== 'zurückgesetzt' && snapshot ? (
                  <button type="button" className="btn small change-revert" onClick={() => revert(f)} title="Nur diese Datei auf den Stand vor der Sitzung setzen">Zurücksetzen</button>
                ) : null}
              </div>
              {open?.path === f.path ? (
                <pre className="change-diff">{open.diff.split('\n').map((l, i) => <span key={i} className={l.startsWith('+') ? 'add' : l.startsWith('-') ? 'del' : ''}>{l}{'\n'}</span>)}</pre>
              ) : null}
            </li>
          );
        })}
      </ul>
    </div>
  );
}

export function TerminalPane({ commands, servers, notice, onAsk, onCompose }) {
  const [open, setOpen] = useState(null);
  return (
    <div className="code-pane terminal-pane">
      {/* Server im Browser von ASK öffnen (E115), wie im normalen ASK */}
      <ServerBar servers={servers || []} notice={notice} onOpen={(u) => { api().browserGo(u); window.dispatchEvent(new CustomEvent('ask:show-browser')); }} />
      <div className="code-pane-head">
        <span className="muted">Befehle dieser Sitzung</span>
        <button type="button" id="hooks-setup" className="btn small" onClick={() => onCompose?.(HOOKS_PROMPT)} title="ASK schlägt .ask/hooks.json für dieses Projekt vor: Lint, Formatieren, Tests (/hooks)"><Icon name="bolt" size={13} /> Hooks einrichten</button>
      </div>
      {!commands.length ? <p className="muted">Hier stehen die Befehle, die ASK in dieser Sitzung ausführt, mit ihrer Ausgabe.</p> : null}
      <ul className="cmd-list">
        {commands.map((c) => (
          <li key={c.key} className={`cmd${c.ok === false ? ' bad' : c.ok === null ? ' live' : ''}`}>
            <button type="button" className="cmd-head" onClick={() => setOpen(open === c.key ? null : c.key)} aria-expanded={open === c.key}>
              <span className="dot">●</span> <code>{c.detail}</code>
              <span className="muted cmd-sum">{c.ok === null ? 'läuft …' : c.summary}</span>
            </button>
            {open === c.key || c.ok === null ? <pre className="cmd-out">{c.output || c.progress || '(keine Ausgabe)'}</pre> : null}
            {c.ok === false ? (
              <button type="button" className="btn small cmd-fix" onClick={() => onAsk?.(fixPrompt(c))} title="ASK sucht die Ursache, behebt sie und führt den Befehl nochmals aus"><Icon name="target" size={13} /> Behebe das</button>
            ) : null}
          </li>
        ))}
      </ul>
    </div>
  );
}
