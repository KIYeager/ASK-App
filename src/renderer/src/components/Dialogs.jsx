import { useEffect, useState } from 'react';
import { errorDetails, errorHelp } from '../lib/errorHelp.mjs';
import Icon from './Icon.jsx';
import { api } from '../api.js';
import { baseName, formatCount, formatDuration } from '../lib/format.js';
import { PreviewBody } from './RightPanel.jsx';
import Tour from './Tour.jsx';
import HelpDialog from './Help.jsx';
import { MemoryDialog, SkillsDialog } from './Knowledge.jsx';
import SettingsDialog, { CatalogDialog, ShortcutsDialog, SkillViewDialog } from './Settings.jsx';
import { InstructionsDialog, ScheduleDialog, TrashDialog } from './Extras.jsx';

function Dialog({ id, title, wide, full, children, actions, onClose }) {
  return (
    <div id={id} className={`dialog${wide ? ' wide' : ''}${full ? ' full' : ''}`} role="dialog" aria-modal="true" aria-labelledby={`${id}-title`}>
      <div className="dialog-head">
        <h1 id={`${id}-title`}>{title}</h1>
        {onClose ? <button type="button" className="icon-btn" aria-label="Schliessen" onClick={onClose}><Icon name="close" size={16} /></button> : null}
      </div>
      <div className="dialog-body">{children}</div>
      {actions ? <div className="actions">{actions}</div> : null}
    </div>
  );
}

// Personen aus ASK suchen und auswählen (Gruppen, E109)
const NOBODY = [];
function PeoplePicker({ picked, setPicked, exclude = NOBODY }) {
  const [q, setQ] = useState('');
  const [hits, setHits] = useState(NOBODY);
  // Als Text in den Abhängigkeiten: eine neue, gleiche Liste darf den Effekt nicht neu auslösen (sonst Endlosschleife)
  const skip = [...exclude, ...picked.map((p) => p.id)].join(',');
  useEffect(() => {
    if (q.trim().length < 2) { setHits(NOBODY); return undefined; }
    const t = setTimeout(async () => {
      const r = await api().groupsUsers(q.trim());
      const no = new Set(skip.split(','));
      setHits(r?.ok ? (r.users || []).filter((u) => !no.has(u.id)) : NOBODY);
    }, 250);
    return () => clearTimeout(t);
  }, [q, skip]);
  return (
    <div className="people-picker">
      {picked.length ? (
        <div className="people-chips">
          {picked.map((p) => <button key={p.id} type="button" className="chip on" title="Entfernen" onClick={() => setPicked(picked.filter((x) => x.id !== p.id))}>{p.name} ×</button>)}
        </div>
      ) : null}
      <input id="people-search" type="search" value={q} onChange={(e) => setQ(e.target.value)} placeholder="Name suchen (mindestens 2 Buchstaben)" aria-label="Person suchen" spellCheck={false} />
      {hits.length ? (
        <ul className="people-hits" role="listbox">
          {hits.map((u) => <li key={u.id}><button type="button" className="link" onClick={() => { setPicked([...picked, u]); setQ(''); }}><Icon name="plus" size={13} /> {u.name}</button></li>)}
        </ul>
      ) : null}
    </div>
  );
}

function GroupNewDialog({ dialog, onClose }) {
  const [name, setName] = useState('');
  const [picked, setPicked] = useState([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const create = async () => {
    setBusy(true); setError('');
    const r = await api().groupsCreate(name, picked.map((p) => p.id));
    setBusy(false);
    if (!r?.ok) { setError(r?.reason || 'Der Kanal liess sich nicht erstellen.'); return; }
    dialog?.onDone?.(r);
    onClose();
  };
  return (
    <Dialog id="dlg-group" title="Kanal erstellen" onClose={onClose}
      actions={<><button type="button" className="btn" onClick={onClose}>Abbrechen</button><button id="group-create" type="button" className="btn primary" disabled={busy || !name.trim()} onClick={create}>{busy ? 'Erstellt …' : 'Kanal erstellen'}</button></>}>
      <p>Ein Kanal ist ein Gruppenchat in ASK mit einem gemeinsamen Dokument. Alle sehen ihn auch im Browser und auf dem Handy. Schreibt jemand <strong>@ASK</strong>, hilft ASK mit, auch im Dokument.</p>
      <input id="group-name" value={name} onChange={(e) => setName(e.target.value)} placeholder="Name, z. B. Projektgruppe 293" aria-label="Name des Kanals" maxLength={80} autoFocus />
      <h2>Mitglieder</h2>
      <PeoplePicker picked={picked} setPicked={setPicked} />
      {error ? <p className="error">{error}</p> : null}
    </Dialog>
  );
}

function GroupMembersDialog({ dialog, onClose }) {
  const [members, setMembers] = useState(null);
  const [picked, setPicked] = useState([]);
  const [error, setError] = useState('');
  const load = () => api().groupsMembers(dialog.id).then((r) => setMembers(r?.ok ? r.members || [] : []));
  useEffect(() => { load(); }, [dialog.id]);
  const add = async () => {
    setError('');
    const r = await api().groupsAdd(dialog.id, picked.map((p) => p.id));
    if (!r?.ok) { setError(r?.reason || 'Hinzufügen ging nicht. Nur wer den Kanal erstellt hat, kann Leute einladen.'); return; }
    setPicked([]);
    load();
  };
  return (
    <Dialog id="dlg-group-members" title={`Mitglieder · ${dialog.titel || ''}`} onClose={onClose}
      actions={<button id="group-add" type="button" className="btn primary" disabled={!picked.length} onClick={add}>Einladen</button>}>
      <ul className="group-members">
        {(members || []).map((m) => <li key={m.id}><span className={`dot${m.aktiv ? ' on' : ''}`} aria-hidden="true" /> {m.name}</li>)}
        {members && !members.length ? <li className="muted">Keine Mitglieder gefunden.</li> : null}
      </ul>
      <h2>Einladen</h2>
      <PeoplePicker picked={picked} setPicked={setPicked} exclude={(members || []).map((m) => m.id)} />
      {error ? <p className="error">{error}</p> : null}
    </Dialog>
  );
}

// «Neu in ASK» nach einem Update (ENTSCHEIDE E65): Text aus dem Release, Zeilen als Absätze
function WhatsNewDialog({ info, onClose }) {
  const lines = String(info?.text || '').split(/\n+/).map((l) => l.trim()).filter(Boolean);
  return (
    <Dialog id="dlg-whatsnew" title={`Neu in ASK ${info?.version || ''}`} onClose={onClose}
      actions={<button id="whatsnew-ok" type="button" className="btn primary" autoFocus onClick={onClose}>Alles klar</button>}>
      {lines.map((l, i) => <p key={i}>{l.replace(/^[-*•]\s*/, '')}</p>)}
    </Dialog>
  );
}

function WarningDialog() {
  const [ok, setOk] = useState(false);
  return (
    <Dialog id="dlg-warning" title="Bevor es losgeht"
      actions={<button id="warning-ok" type="button" className="btn primary" disabled={!ok} onClick={() => api().acceptWarning()}>Weiter</button>}>
      <p>Mit ASK arbeitet das Sprachmodell selbständig in einem Ordner auf deinem Laptop. Es kann dort Dateien lesen, neue Dateien schreiben, Programme ausführen und Dateien <strong>ändern oder löschen</strong>. Vor dem Löschen und Überschreiben fragt es dich.</p>
      <p>Arbeite deshalb nur mit <strong>Kopien</strong>. Lege für jedes Projekt einen eigenen Ordner an und kopiere nur die Dateien hinein, die das Modell braucht. Wichtige Originale bleiben an ihrem Ort.</p>
      <p>Ordner in OneDrive oder SharePoint lassen sich nicht wählen, weil Änderungen dort sofort in die Cloud übertragen würden. Ausserhalb des gewählten Ordners kann das Modell nichts schreiben, lesen kann es aber auch andere Dateien auf dem Laptop.</p>
      <p>Was das Modell aus deinen Dateien liest, wird an ASK geschickt. Lege keine vertraulichen oder persönlichen Daten in den Ordner.</p>
      <p>Prüfe die Ergebnisse, bevor du sie abgibst oder weitergibst.</p>
      <label className="check"><input type="checkbox" id="warning-check" checked={ok} onChange={(e) => setOk(e.target.checked)} /> Ich habe das verstanden.</label>
    </Dialog>
  );
}

function UrlDialog({ state }) {
  const [url, setUrl] = useState(state.askUrl || '');
  const [error, setError] = useState('');
  const save = async () => {
    const res = await api().setAskUrl(url);
    setError(res.ok ? '' : res.reason || '');
  };
  return (
    <Dialog id="dlg-url" title="Adresse von ASK" actions={<button id="url-ok" type="button" className="btn primary" onClick={save}>Speichern</button>}>
      <p>Gib die Adresse ein, unter der du ASK im Browser öffnest.</p>
      <input id="url-input" type="url" placeholder="https://…" spellCheck={false} value={url} onChange={(e) => setUrl(e.target.value)} onKeyDown={(e) => { if (e.key === 'Enter') save(); }} />
      {error ? <p id="url-error" className="error">{error}</p> : null}
    </Dialog>
  );
}

// Neues Projekt: Name, daraus der Ordner unter ASK-Projekte. Oder einen vorhandenen Ordner als Projekt öffnen.
function ProjectDialog({ state, first, error: startError, onResult, onClose }) {
  const [name, setName] = useState('');
  const [error, setError] = useState('');
  const run = async (action) => {
    setError('');
    const res = await action();
    if (res && !res.ok && !res.canceled) setError(res.reason || 'Das ging nicht.');
    else if (res?.ok) onResult?.();
  };
  const err = error || startError || (first && state.terminal?.state === 'fehler' ? state.terminal.error : '');
  const recent = (state.recent || []).filter((f) => f !== state.folder);
  return (
    <Dialog id={first ? 'dlg-start' : 'dlg-project'} title={first ? 'Dein erstes Projekt' : 'Neues Projekt'} onClose={first ? null : onClose}>
      <p>{first ? 'ASK arbeitet in einem Projektordner auf deinem Laptop. Gib dem Projekt einen Namen; der Ordner entsteht unter ' : 'Der Ordner entsteht unter '}<code>ASK-Projekte</code> in deinem Benutzerordner.</p>
      <form className="row-form" onSubmit={(e) => { e.preventDefault(); run(() => api().newFolder(name)); }}>
        <input id="project-name" value={name} onChange={(e) => setName(e.target.value)} placeholder="z. B. Modul 293 Webauftritt" autoFocus aria-label="Name des Projekts" maxLength={80} />
        <button id="start-new" type="submit" className="btn primary">Projekt anlegen</button>
      </form>
      <div className="or"><span>oder</span></div>
      <button id="start-choose" type="button" className="btn" onClick={() => run(() => api().chooseFolder())}><Icon name="folderOpen" size={15} /> Vorhandenen Ordner als Projekt öffnen …</button>
      {err ? <p id="start-error" className="error">{err}</p> : null}
      {first && recent.length ? (
        <>
          <h2 id="recent-title">Zuletzt verwendet</h2>
          <ul id="recent-list" className="recent">
            {recent.map((f) => (
              <li key={f}>
                <button type="button" className="link" title={f} onClick={() => run(() => api().openFolder(f))}>{f}</button>
                <button type="button" className="btn small" title="Aus der Liste entfernen" onClick={() => api().forgetFolder(f)}>Entfernen</button>
              </li>
            ))}
          </ul>
        </>
      ) : null}
    </Dialog>
  );
}

// Was zu tun ist, und «Details kopieren» für die Lehrperson (ENTSCHEIDE E69)
function HelpSteps({ text, state, extra = '' }) {
  const help = errorHelp(text);
  const [copied, setCopied] = useState(false);
  return (
    <div className="help-steps">
      {help ? (
        <>
          <strong>{help.title}</strong>
          <ol>{help.steps.map((s) => <li key={s}>{s}</li>)}</ol>
        </>
      ) : null}
      <button type="button" className="btn small" onClick={() => { api().copy(`${errorDetails(text, state)}${extra ? `\n\nMeldungen:\n${extra}` : ''}`); setCopied(true); setTimeout(() => setCopied(false), 1500); }}>
        {copied ? 'Kopiert' : 'Details kopieren'}
      </button>
    </div>
  );
}

function AskDialog({ state, onClose, onToken }) {
  const a = state.ask || {};
  return (
    <Dialog id="dlg-ask" title="ASK" onClose={onClose} actions={(
      <>
        {a.state === 'angemeldet' || a.state === 'fehler' ? <button id="ask-logout" type="button" className="btn" onClick={async () => { onClose(); await api().logout(); }}><Icon name="logout" size={15} /> {a.state === 'fehler' ? 'Neu anmelden' : 'Abmelden'}</button> : null}
        <button id="ask-retry" type="button" className="btn" onClick={async () => { await api().connectAsk(); await api().models(); }}>Erneut prüfen</button>
        <button id="ask-close" type="button" className="btn primary" onClick={onClose}>Schliessen</button>
      </>
    )}>
      <p>Adresse: {state.askUrl}</p>
      {a.state === 'angemeldet' ? (
        <>
          <p>Angemeldet als {a.user || '(unbekannt)'}. {state.models.length} Modell(e) verfügbar.</p>
          <p>Die App schickt deine Aufträge direkt an das gewählte Modell. Befehle und Dateizugriffe führt sie selbst auf diesem Laptop aus, nur im Arbeitsordner.</p>
        </>
      ) : a.state === 'fehler' ? (
        <>
          <p>ASK meldet einen Fehler: {a.message || 'unbekannt'}</p>
          <HelpSteps text={a.message || 'Verbindung'} state={state} />
        </>
      ) : (
        <>
          <p>Nicht angemeldet. Die Anmeldeseite von ASK erscheint im Hauptfenster. Erscheint sie nicht, melde dich in einem eigenen Fenster oder im Browser an.</p>
          <div className="checks">
            <button type="button" id="ask-login-window" className="btn small" onClick={() => api().askLoginWindow()}>In eigenem Fenster anmelden</button>
            <button type="button" id="ask-login-browser" className="btn small" onClick={onToken}>Im Browser anmelden …</button>
          </div>
        </>
      )}
    </Dialog>
  );
}

// Anmelden über den normalen Browser (ENTSCHEIDE E57): ASK dort öffnen, das Token kopieren und hier einfügen.
// Für den Fall, dass die ASK-Seite in der App nicht lädt, im Browser aber schon.
function TokenDialog({ state, onClose }) {
  const [token, setToken] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const done = state.ask?.state === 'angemeldet';
  const submit = async () => {
    if (busy) return;
    setBusy(true);
    setError('');
    const res = await api().askUseToken(token);
    setBusy(false);
    if (res?.ok) { setToken(''); onClose(); } else setError(res?.reason || 'Anmelden hat nicht geklappt.');
  };
  return (
    <Dialog id="dlg-ask-token" title="Im Browser anmelden" onClose={onClose} actions={(
      <>
        <button type="button" className="btn" onClick={onClose}>{done ? 'Schliessen' : 'Abbrechen'}</button>
        <button id="token-ok" type="button" className="btn primary" disabled={busy || !token.trim()} onClick={submit}>{busy ? 'Prüfe …' : 'Anmelden'}</button>
      </>
    )}>
      <ol className="steps">
        <li>ASK im Browser öffnen und dort anmelden.{' '}
          <button id="token-open" type="button" className="link" onClick={() => api().askOpenBrowser()}>ASK im Browser öffnen</button></li>
        <li>In ASK unten links auf deinen Namen klicken, dann <strong>Einstellungen</strong> → <strong>Konto</strong>.
          Bei <strong>API-Schlüssel</strong> auf «Anzeigen» klicken und das <strong>JWT-Token</strong> kopieren (oder einen API-Schlüssel, falls du einen hast).</li>
        <li>Hier einfügen und «Anmelden» drücken.</li>
      </ol>
      <input id="token-input" type="password" placeholder="Token einfügen" autoComplete="off" spellCheck={false} value={token} autoFocus
        onChange={(e) => setToken(e.target.value)} onKeyDown={(e) => { if (e.key === 'Enter') submit(); }} aria-label="Token von ASK" />
      {error ? <p id="token-error" className="error">{error}</p> : null}
      <p className="muted small">Das Token ist wie ein Passwort: nicht weitergeben. Die App speichert es verschlüsselt auf diesem Laptop.
        Läuft es ab, meldet die App dich ab, und du fügst ein neues ein. «Abmelden» löscht es.</p>
    </Dialog>
  );
}

function TerminalDialog({ state, text, onClose }) {
  const [logs, setLogs] = useState('');
  const t = state.terminal || {};
  useEffect(() => { api().terminalLogs().then((l) => setLogs(l || '(keine Meldungen)')); }, [t.state]);
  return (
    <Dialog id="dlg-terminal" title={text ? 'Hinweis' : 'Terminal'} wide onClose={onClose} actions={(
      <>
        {!text ? <button id="terminal-restart" type="button" className="btn" onClick={() => { api().restartTerminal(); onClose(); }}>Neu starten</button> : null}
        <button id="terminal-close" type="button" className="btn primary" onClick={onClose}>Schliessen</button>
      </>
    )}>
      <p id="terminal-detail">{text || (t.state === 'läuft'
        ? `Das Terminal läuft im Ordner ${t.folder}. ${t.lowIntegrity ? 'Ausserhalb des Ordners kann es nichts schreiben oder löschen.' : ''}`
        : (t.error || `Status: ${t.state}`))}</p>
      {!text && t.state === 'fehler' ? <HelpSteps text={`Terminal: ${t.error || ''}`} state={state} extra={logs} /> : null}
      {!text ? <pre id="terminal-logs" className="logs">{logs}</pre> : null}
    </Dialog>
  );
}

// Git-Konten (ENTSCHEIDE E122): GitHub, GitLab (auch selbst gehostet) und andere Git-Server, mehrere gleichzeitig.
// Tokens gehen nur an den Hauptprozess (verschlüsselt gespeichert), nie an das Modell oder das Terminal.
const GIT_ARTEN = [['github', 'GitHub'], ['gitlab', 'GitLab'], ['git', 'Anderer Git-Server']];

function tokenHelp(art, server) {
  if (art === 'github') return { url: 'https://github.com/settings/tokens/new?scopes=repo&description=ASK%20Desktop', text: 'Token auf github.com erstellen', hint: 'Persönliches Token mit dem Recht «repo».', placeholder: 'ghp_… oder github_pat_…' };
  if (art === 'gitlab') {
    const base = (server || 'https://gitlab.com').replace(/\/+$/, '');
    return { url: `${/^https?:\/\//.test(base) ? base : `https://${base}`}/-/user_settings/personal_access_tokens?name=ASK%20Desktop&scopes=api,write_repository`, text: 'Token auf GitLab erstellen',
      hint: 'Personal Access Token mit den Rechten «api» und «write_repository».', placeholder: 'glpat-…' };
  }
  return { url: '', text: '', hint: 'Token oder Passwort für HTTPS, wie beim Klonen mit Git.', placeholder: 'Token' };
}

function GithubDialog({ onClose, free }) {
  const [s, setS] = useState(null);
  const [form, setForm] = useState(null); // { art, server, benutzer, token, probe }
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const load = () => api().githubStatus().then(setS);
  useEffect(() => { load(); }, []);
  const accounts = s?.accounts || [];
  const add = async () => {
    setBusy(true);
    const res = await api().gitAddAccount(form).catch((e) => ({ ok: false, message: String(e?.message || e) }));
    setBusy(false);
    if (!res?.ok) { setError(res?.message || 'Nicht verbunden.'); return; }
    setForm(null); setError(''); load();
  };
  const help = form ? tokenHelp(form.art, form.server) : null;
  // Konto des Projekts entfernt (E127): Verbindung trennen, danach ein anderes Konto oder Repository wählen
  const unlink = async () => {
    setBusy(true);
    const res = await api().githubUnlink().catch((e) => ({ ok: false, message: String(e?.message || e) }));
    setBusy(false);
    if (!res?.ok && !res?.canceled) setError(res?.message || 'Nicht getrennt.');
    load();
  };
  return (
    <Dialog id="dlg-github" title="Git-Konten" onClose={onClose} actions={(
      <>
        {form ? <button id="github-ok" type="button" className="btn primary" disabled={busy || !form.token.trim()} onClick={add}>{busy ? 'Prüft …' : 'Verbinden'}</button> : null}
        <button id="github-close" type="button" className="btn" onClick={onClose}>Schliessen</button>
      </>
    )}>
      <div id="github-body">
        {!s ? <p className="muted">Lädt …</p> : (
          <>
            {accounts.length ? (
              <ul className="git-accounts">
                {accounts.map((a) => (
                  <li key={a.id} className="git-account">
                    <Icon name={a.art === 'gitlab' ? 'gitlab' : a.art === 'github' ? 'github' : 'git'} size={16} />
                    <span className="ell"><b>{a.name}</b> <span className="muted small">{a.benutzer ? `· ${a.benutzer}` : ''} · {a.host}</span></span>
                    <span className="spacer" />
                    <button type="button" className="link" onClick={async () => { await (a.id === 'github' ? api().githubDisconnect() : api().gitRemoveAccount(a.id)); load(); }}>Trennen</button>
                  </li>
                ))}
              </ul>
            ) : <p>Noch kein Git-Konto verbunden. ASK holt damit Projekte und lädt Änderungen hoch: von GitHub, GitLab (auch dem GitLab der Schule) oder einem anderen Git-Server.</p>}
            {s.missing ? (
              <div className="git-missing">
                <p className="error">{s.message}</p>
                <button id="git-unlink" type="button" className="btn small" disabled={busy} onClick={unlink}>Verbindung trennen</button>
                <p className="muted small">Die Dateien bleiben. Danach wählst du rechts im Reiter «Git» ein anderes Konto oder Repository.</p>
              </div>
            ) : s.linked ? (
              <p>Dieses Projekt gehört zu <a href={s.url} onClick={(e) => { e.preventDefault(); api().openLink(s.url); }}>{s.repo}</a> auf {s.kontoName || 'GitHub'}.
                {' '}Hier geändert: {s.changed.length + s.added.length + s.deleted.length} Dateien{s.remoteNewer ? '; auf dem Server gibt es Neueres' : ''}.</p>
            ) : accounts.length ? (free ? <p className="muted small">Ein Chat ohne Projekt hat kein Repository. Öffne ein Projekt, um es zu verbinden.</p>
              : <p className="muted small">Dieses Projekt ist mit keinem Repository verbunden. Verbinde es rechts im Reiter «Git» oder sag ASK zum Beispiel «Hol das Repository gruppe/projekt» oder «Leg das Projekt auf GitLab an».</p>) : null}
            {s.ok === false && s.message ? <p className="error">{s.message}</p> : null}
            {!form && error ? <p id="github-error" className="error">{error}</p> : null}
            {s.trusted?.length ? (
              <>
                <p>Hochladen ohne Rückfrage:</p>
                <ul className="trusted">{s.trusted.map((repo) => <li key={repo}>{repo} <button type="button" className="link" onClick={async () => { await api().githubUntrust(repo); load(); }}>wieder fragen</button></li>)}</ul>
              </>
            ) : null}
            {!form ? <button id="git-add" type="button" className="btn" onClick={() => { setError(''); setForm({ art: accounts.some((a) => a.id === 'github') ? 'gitlab' : 'github', server: '', benutzer: '', token: '', probe: '' }); }}><Icon name="plus" size={14} /> Konto hinzufügen</button> : null}
          </>
        )}
      </div>
      {form ? (
        <div id="github-connect" className="git-form">
          <Segmented name="Art des Kontos" value={form.art} onChange={(art) => setForm({ ...form, art })} options={GIT_ARTEN} />
          {form.art !== 'github' ? (
            <label className="git-field">Adresse des Servers
              <input id="git-server" className="input" placeholder={form.art === 'gitlab' ? 'https://gitlab.example.org' : 'https://git.example.org'} spellCheck={false} value={form.server} onChange={(e) => setForm({ ...form, server: e.target.value })} />
            </label>
          ) : null}
          {form.art === 'git' ? (
            <>
              <label className="git-field">Benutzername
                <input id="git-user" className="input" spellCheck={false} autoComplete="off" value={form.benutzer} onChange={(e) => setForm({ ...form, benutzer: e.target.value })} />
              </label>
              <label className="git-field">Repository zum Prüfen (optional)
                <input id="git-probe" className="input" placeholder="https://git.example.org/gruppe/projekt.git" spellCheck={false} value={form.probe} onChange={(e) => setForm({ ...form, probe: e.target.value })} />
              </label>
            </>
          ) : null}
          <p>{help.hint}{help.url ? <>{' '}<button id="github-token-link" type="button" className="link" onClick={() => api().openLink(help.url)}>{help.text}</button></> : null}</p>
          <input id="github-token" type="password" placeholder={help.placeholder} spellCheck={false} autoComplete="off" value={form.token}
            onChange={(e) => setForm({ ...form, token: e.target.value })} onKeyDown={(e) => { if (e.key === 'Enter' && form.token.trim()) add(); }} />
          <p className="muted small">Das Token wird mit deinem Windows-Konto verschlüsselt gespeichert und geht nur an diesen Server. Das Modell und das Terminal sehen es nie. Anlegen und Hochladen bestätigst du jedes Mal.</p>
          {error ? <p id="github-error" className="error">{error}</p> : null}
          <button type="button" className="link" onClick={() => { setForm(null); setError(''); }}>Abbrechen</button>
        </div>
      ) : null}
    </Dialog>
  );
}

export const UPDATE_TEXT = {
  sucht: 'Sucht nach Updates …',
  aktuell: 'Du hast die neueste Version.',
  verfügbar: 'Eine neue Version ist da.',
  lädt: 'Das Update wird geladen …',
  geladen: 'Das Update ist geladen.',
  neustart: 'ASK startet gleich neu.',
  fehler: 'Prüfen nicht möglich.',
};

export function Segmented({ value, options, onChange, name }) {
  return (
    <div className="segmented" role="radiogroup" aria-label={name}>
      {options.map(([v, label]) => (
        <button key={v} type="button" role="radio" aria-checked={value === v} className={value === v ? 'on' : ''} onClick={() => onChange(v)}>{label}</button>
      ))}
    </div>
  );
}

// Nutzung (ENTSCHEIDE E49): Zahlen aus den Chats aller Projekte, Balken der letzten 30 Tage, Tabelle pro Projekt.
// Der Abschnitt ASK erscheint nur, wenn ASK etwas liefert (nicht mit dem echten ASK geprüft).
const dayLabel = (date, long) => new Date(`${date}T12:00:00`).toLocaleDateString('de-CH', long ? { weekday: 'short', day: '2-digit', month: '2-digit' } : { day: '2-digit', month: '2-digit' });

function UsageChart({ days, measure }) {
  const [hover, setHover] = useState(-1);
  const values = days.map((d) => d[measure] || 0);
  const max = Math.max(...values, 1);
  const unit = measure === 'tasks' ? (v) => `${formatCount(v)} ${v === 1 ? 'Auftrag' : 'Aufträge'}` : (v) => `${formatCount(v)} Token`;
  const sum = values.reduce((a, b) => a + b, 0);
  const h = days[hover];
  return (
    <div className="u-chart">
      <div className="u-plot" role="img" aria-label={`Letzte 30 Tage: ${unit(sum)}, höchstens ${unit(max)} an einem Tag`} onMouseLeave={() => setHover(-1)}>
        <span className="u-max">{formatCount(max)}</span>
        {days.map((d, i) => (
          <div key={d.date} className={`u-col${i === hover ? ' on' : ''}`} onMouseEnter={() => setHover(i)}>
            {values[i] ? <span className="u-bar" style={{ height: `${Math.max(2, (values[i] / max) * 100)}%` }} /> : null}
          </div>
        ))}
        {h ? (
          <div className="u-tip" style={{ left: `${((hover + 0.5) / days.length) * 100}%` }}>
            <strong>{dayLabel(h.date, true)}</strong> {unit(h[measure])}
            {measure === 'tasks' && h.tokens ? <span className="muted"> · {formatCount(h.tokens)} Token</span> : null}
          </div>
        ) : null}
      </div>
      <div className="u-axis"><span>{dayLabel(days[0].date)}</span><span>{dayLabel(days[Math.floor(days.length / 2)].date)}</span><span>Heute</span></div>
    </div>
  );
}

function UsageDialog({ onClose }) {
  return (
    <Dialog id="dlg-usage" title="Nutzung" wide onClose={onClose} actions={<button type="button" className="btn primary" onClick={onClose}>Schliessen</button>}>
      <UsageView />
    </Dialog>
  );
}

// Inhalt der Nutzung, auch im Bereich «Nutzung» der Einstellungen
export function UsageView() {
  const [u, setU] = useState(null);
  const [measure, setMeasure] = useState('tasks');
  useEffect(() => {
    let alive = true;
    // zuerst nur lokal (schnell), dann mit der Anfrage an ASK
    api().usageGet(false).then((r) => { if (alive) setU((old) => old || r); }).catch(() => {});
    api().usageGet(true).then((r) => { if (alive && r) setU(r); }).catch(() => {});
    return () => { alive = false; };
  }, []);
  const t = u?.total;
  const approx = (p) => (p.estimatedTokens > 0 ? '≈ ' : '');
  const files = (p) => p.files.added + p.files.changed;
  const a = u?.ask;
  return (
    <div className="usage-view">
      {!u ? <p className="muted">Lädt …</p> : (
        <>
          <div className="u-tiles">
            <div className="u-tile"><div className="u-label">Aufträge</div><div className="u-num">{formatCount(t.tasks)}</div><div className="u-sub">in {formatCount(t.chats)} {t.chats === 1 ? 'Chat' : 'Chats'}</div></div>
            <div className="u-tile"><div className="u-label">Token</div><div className="u-num">{approx(t)}{formatCount(t.tokens)}</div><div className="u-sub">{formatCount(t.steps)} Arbeitsschritte</div></div>
            <div className="u-tile"><div className="u-label">Dateien</div><div className="u-num">{formatCount(files(t))}</div><div className="u-sub">{formatCount(t.files.added)} neu, {formatCount(t.files.changed)} geändert</div></div>
            <div className="u-tile"><div className="u-label">Zeit</div><div className="u-num">{formatDuration(t.modelMs)}</div><div className="u-sub">Modell</div></div>
          </div>
          <div className="u-head">
            <h2>Letzte 30 Tage</h2>
            <Segmented name="Wert" value={measure} onChange={setMeasure} options={[['tasks', 'Aufträge'], ['tokens', 'Token']]} />
          </div>
          {u.days.some((d) => d.tasks || d.tokens) ? <UsageChart days={u.days} measure={measure} /> : <p className="muted small">In den letzten 30 Tagen noch kein Auftrag.</p>}
          <h2>Projekte</h2>
          {u.projects.length ? (
            <table className="u-table">
              <thead><tr><th>Projekt</th><th>Chats</th><th>Aufträge</th><th>Schritte</th><th>Token</th><th>Dateien</th><th>Zeit</th></tr></thead>
              <tbody>
                {u.projects.map((p) => (
                  <tr key={p.folder} className={p.missing ? 'missing' : ''}>
                    <td title={p.folder}><span className="u-proj"><span className="swatch" style={{ background: p.color || 'var(--dim)' }} /><span className="ell">{p.name}</span>{p.missing ? <span className="small">Ordner fehlt</span> : null}</span></td>
                    <td>{formatCount(p.chats)}</td><td>{formatCount(p.tasks)}</td><td>{formatCount(p.steps)}</td>
                    <td>{approx(p)}{formatCount(p.tokens)}</td><td>{formatCount(files(p))}</td><td>{formatDuration(p.modelMs)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          ) : <p className="muted small">Noch keine Projekte.</p>}
          {a ? (
            <>
              <h2>ASK-Webseite</h2>
              <div className="u-ask">
                {a.webChats !== undefined ? <span><strong>{formatCount(a.webChats)}{a.more ? '+' : ''}</strong> Chats{a.webChats30 ? `, ${formatCount(a.webChats30)} in den letzten 30 Tagen` : ''}</span> : null}
                {a.messages !== undefined ? <span><strong>{formatCount(a.messages)}</strong> Nachrichten</span> : null}
                {a.tokens !== undefined ? <span><strong>{formatCount(a.tokens)}</strong> Token</span> : null}
                {a.tokens === undefined && (a.inputTokens !== undefined || a.outputTokens !== undefined)
                  ? <span><strong>{formatCount((a.inputTokens || 0) + (a.outputTokens || 0))}</strong> Token</span> : null}
              </div>
            </>
          ) : null}
          <p className="muted small">Gezählt aus den Chats in deinen Projektordnern, nur auf diesem Laptop.{t.estimatedTokens > 0 ? ' ≈ heisst teilweise geschätzt.' : ''}{a ? ' ASK-Webseite: Angaben von ASK.' : ''}</p>
        </>
      )}
    </div>
  );
}

function BigPreview({ entry, onClose }) {
  return (
    <Dialog id="dlg-preview" title={entry ? baseName(entry.path) : ''} full onClose={onClose}>
      <div id="big-body" className="preview-body big"><PreviewBody entry={entry} big /></div>
    </Dialog>
  );
}

// Welcher Dialog offen ist: erst die Pflichtschritte (Hinweis, Adresse, erstes Projekt), sonst der gewählte.
// Danach einmal die Einführung (E49), sobald die Anmeldung bei ASK durch ist.
const LOGIN_PENDING = ['nicht-angemeldet', 'unbekannt', 'pruefen'];
export function activeDialog(state, dialog) {
  if (!state) return null;
  if (!state.warningAccepted) return 'warning';
  if (!state.askUrl) return 'url';
  if (!state.folder) return 'start';
  if (dialog?.name) return dialog.name;
  if (state.prefs && state.prefs.tourDone === false && !LOGIN_PENDING.includes(state.ask?.state)) return 'tour';
  if (state.whatsNew) return 'whatsnew'; // nach jedem Update einmal (E65)
  return null;
}

export default function Dialogs({ state, dialog, setDialog, selected, startError, onVerbose, onCompose }) {
  const name = activeDialog(state, dialog);
  if (!name) return null;
  // Aus den Einstellungen geöffnete Dialoge kehren dorthin zurück (dialog.back)
  const close = () => setDialog(dialog?.back || null);
  const here = dialog?.name === 'settings' ? { name: 'settings', pane: dialog.pane } : dialog;
  const go = (next, extra = {}) => setDialog(next === 'settings' ? { name: 'settings', ...extra } : { name: next, ...extra, back: here });
  // Knöpfe in der Hilfe: die Einführung und ein neues Projekt schliessen sie, alles andere kehrt danach zur Hilfe zurück
  const openFromHelp = (target) => {
    if (target === 'tour' || target === 'project') { setDialog({ name: target }); return; }
    if (target.startsWith('settings:')) { setDialog({ name: 'settings', pane: target.slice(9) }); return; }
    go(target);
  };
  if (name === 'tour') return <Tour state={state} onDone={() => { api().setPrefs({ tourDone: true }); close(); }} />;
  if (name === 'whatsnew') {
    return (
      <div id="overlay" className="overlay">
        <WhatsNewDialog info={state.whatsNew} onClose={() => api().whatsNewSeen()} />
      </div>
    );
  }
  return (
    <div id="overlay" className="overlay" onMouseDown={(e) => { if (e.target === e.currentTarget && dialog && name === dialog.name) setDialog(null); }}>
      {name === 'warning' ? <WarningDialog /> : null}
      {name === 'url' ? <UrlDialog state={state} /> : null}
      {name === 'start' ? <ProjectDialog state={state} first error={startError} /> : null}
      {name === 'project' ? <ProjectDialog state={state} onResult={close} onClose={close} /> : null}
      {name === 'group-new' ? <GroupNewDialog dialog={dialog} onClose={close} /> : null}
      {name === 'group-members' ? <GroupMembersDialog dialog={dialog} onClose={close} /> : null}
      {name === 'ask' ? <AskDialog state={state} onClose={close} onToken={() => setDialog({ name: 'ask-token' })} /> : null}
      {name === 'terminal' ? <TerminalDialog state={state} text={dialog.text} onClose={close} /> : null}
      {name === 'github' ? <GithubDialog onClose={close} free={!!state.free} /> : null}
      {name === 'settings' ? <SettingsDialog key="settings" state={state} pane={dialog.pane} go={go} onClose={close} onVerbose={onVerbose}
        onPane={(pane) => setDialog({ name: 'settings', pane })}
        onCompose={(t) => { setDialog(null); onCompose(t); }} /> : null}
      {name === 'shortcuts' ? <ShortcutsDialog onClose={close} /> : null}
      {name === 'trash' ? <TrashDialog onClose={close} /> : null}
      {name === 'schedule' ? <ScheduleDialog state={state} onClose={close} /> : null}
      {name === 'instructions' ? <InstructionsDialog onClose={close} /> : null}
      {name === 'help' ? <HelpDialog pane={dialog.pane} releasesUrl={state.releasesUrl} onClose={close}
        onPane={(pane) => setDialog({ ...dialog, pane })}
        onOpen={(target) => openFromHelp(target)}
        onAsk={(t) => { setDialog(null); onCompose(t); }}
        onLink={(url) => api().openLink(url)} /> : null}
      {name === 'catalog' ? <CatalogDialog repo={dialog.repo} onClose={close} /> : null}
      {name === 'skill-view' ? <SkillViewDialog slug={dialog.slug} onClose={close}
        onCopy={(sk) => setDialog({ name: 'skills', copy: { name: sk.slug, description: sk.description, body: sk.body }, back: dialog.back })} /> : null}
      {name === 'ask-token' ? <TokenDialog state={state} onClose={close} /> : null}
      {name === 'usage' ? <UsageDialog onClose={close} /> : null}
      {name === 'memory' ? <MemoryDialog state={state} onClose={close} /> : null}
      {name === 'skills' ? <SkillsDialog onClose={close} initial={dialog.slug} copy={dialog.copy} /> : null}
      {name === 'preview' ? <BigPreview entry={selected} onClose={close} /> : null}
    </div>
  );
}
