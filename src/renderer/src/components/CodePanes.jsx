import { useState } from 'react';
import Icon from './Icon.jsx';
import { api } from '../api.js';
import ServerBar from './Servers.jsx';

// Reiter von ASK Code (ENTSCHEIDE E102): «Änderungen» (alle Dateien, die sich in dieser Sitzung geändert haben, mit Diff
// und Zurücksetzen pro Datei) und «Terminal» (Befehle von ASK mit Ausgabe, dazu die Server). Eine eigene Eingabe hat
// das Terminal nicht: Eine interaktive Shell gibt es seit E39 nicht mehr.

const LABEL = { neu: 'neu', geändert: 'geändert', gelöscht: 'gelöscht', zurückgesetzt: 'zurückgesetzt' };

export function ChangesPane({ data, notice }) {
  const [open, setOpen] = useState(null); // { path, diff }
  const [reverted, setReverted] = useState(() => new Set());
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
    if (r?.ok) { setReverted((s) => new Set([...s, f.path])); notice?.(`${f.path} ist auf dem Stand vor der Sitzung.`); setOpen(null); } else if (r && !r.cancelled) notice?.(r.reason || 'Zurücksetzen nicht möglich.');
  };
  return (
    <div className="code-pane changes-pane">
      <div className="code-pane-head muted">{files.length} {files.length === 1 ? 'Datei' : 'Dateien'} seit Beginn der Sitzung</div>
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

export function TerminalPane({ commands, servers, notice }) {
  const [open, setOpen] = useState(null);
  return (
    <div className="code-pane terminal-pane">
      <ServerBar servers={servers || []} notice={notice} onOpen={(u) => api().openLink(u)} />
      {!commands.length ? <p className="muted">Hier stehen die Befehle, die ASK in dieser Sitzung ausführt, mit ihrer Ausgabe.</p> : null}
      <ul className="cmd-list">
        {commands.map((c) => (
          <li key={c.key} className={`cmd${c.ok === false ? ' bad' : c.ok === null ? ' live' : ''}`}>
            <button type="button" className="cmd-head" onClick={() => setOpen(open === c.key ? null : c.key)} aria-expanded={open === c.key}>
              <span className="dot">●</span> <code>{c.detail}</code>
              <span className="muted cmd-sum">{c.ok === null ? 'läuft …' : c.summary}</span>
            </button>
            {open === c.key || c.ok === null ? <pre className="cmd-out">{c.output || c.progress || '(keine Ausgabe)'}</pre> : null}
          </li>
        ))}
      </ul>
    </div>
  );
}
