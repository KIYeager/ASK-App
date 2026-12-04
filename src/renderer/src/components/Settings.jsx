// Einstellungen als grosses Fenster mit Bereichen links (ENTSCHEIDE E73), dazu Skills und Kataloge (E70, E71).
// Suchen filtert alle Zeilen der Bereiche. Untere Dialoge (Skill bearbeiten, Katalog) kehren beim Schliessen in
// denselben Bereich zurück (dialog.back). Mods gibt es nicht mehr (E121).
import { useEffect, useRef, useState } from 'react';
import Icon from './Icon.jsx';
import { api } from '../api.js';
import { Segmented, UPDATE_TEXT, UsageView } from './Dialogs.jsx';

export const PANES = [
  [
    { id: 'konto', label: 'Konto', icon: 'user' },
    { id: 'nutzung', label: 'Nutzung', icon: 'chart' },
  ],
  [
    { id: 'darstellung', label: 'Darstellung', icon: 'palette' },
    { id: 'chat', label: 'Chat', icon: 'chat' },
    { id: 'modelle', label: 'Modelle', icon: 'spark' },
    { id: 'gedaechtnis', label: 'Gedächtnis', icon: 'pin' },
    { id: 'benachrichtigungen', label: 'Benachrichtigungen', icon: 'bell' },
  ],
  [
    { id: 'skills', label: 'Skills', icon: 'bolt' },
    { id: 'github', label: 'Git-Konten', icon: 'git' },
  ],
  [
    { id: 'ueber', label: 'Über ASK', icon: 'info' },
  ],
];
const ALL = PANES.flat();

export function Toggle({ checked, onChange, label, id, disabled }) {
  return (
    <button type="button" id={id} role="switch" aria-checked={!!checked} aria-label={label} disabled={disabled}
      className={`toggle${checked ? ' on' : ''}`} onClick={() => onChange(!checked)}><span className="knob" /></button>
  );
}

function Row({ title, text, badge, children, id }) {
  return (
    <div className="s-row" id={id}>
      <div className="s-row-text">
        <div className="s-title">{title}{badge ? <span className="s-badge">{badge}</span> : null}</div>
        {text ? <div className="s-text">{text}</div> : null}
      </div>
      {children ? <div className="s-row-ctl">{children}</div> : null}
    </div>
  );
}

function ModelSelect({ id, value, models, onChange, label }) {
  return (
    <label className="s-select">
      <select id={id} value={value || ''} onChange={(e) => onChange(e.target.value)} aria-label={label}>
        <option value="">Wie im Chat</option>
        {(models || []).map((m) => <option key={m.id} value={m.id}>{m.name}</option>)}
      </select>
      <Icon name="chevDown" size={13} />
    </label>
  );
}

// Zahl mit Einheit (Token): übernimmt beim Verlassen des Felds oder mit Enter; der Hauptprozess holt sie in den erlaubten Bereich
function NumberField({ id, label, value, min, max, step = 1000, unit = 'Token', onChange }) {
  const [text, setText] = useState(String(value ?? ''));
  useEffect(() => { setText(String(value ?? '')); }, [value]);
  const commit = () => {
    const n = Math.round(Number(String(text).replace(/[’'\s]/g, '')));
    if (!Number.isFinite(n) || n <= 0) { setText(String(value ?? '')); return; }
    const v = Math.min(max, Math.max(min, n));
    setText(String(v));
    if (v !== value) onChange(v);
  };
  return (
    <label className="s-number">
      <input id={id} type="number" inputMode="numeric" min={min} max={max} step={step} value={text} aria-label={label}
        onChange={(e) => setText(e.target.value)} onBlur={commit} onKeyDown={(e) => { if (e.key === 'Enter') { e.preventDefault(); e.target.blur(); } }} />
      <span>{unit}</span>
    </label>
  );
}

// Zeilen der einfachen Bereiche als Daten, damit die Suche sie findet
function rowsOf(state, go, onVerbose, close) {
  const u = state.update || {};
  const loggedIn = state.ask?.state === 'angemeldet';
  return [
    { pane: 'konto', title: 'ASK-Konto', text: loggedIn ? `Angemeldet als ${state.ask.user || '(unbekannt)'}` : 'Nicht angemeldet. «Anmelden» öffnet die Anmeldung von ASK in einem eigenen Fenster.',
      control: loggedIn
        ? <button type="button" className="btn" onClick={async () => { close(); await api().logout(); }}><Icon name="logout" size={15} /> Abmelden</button>
        : <><button type="button" id="settings-login" className="btn" onClick={() => api().askLoginWindow()}>Anmelden</button>
          <button type="button" id="settings-login-browser" className="btn small" onClick={() => go('ask-token')}>Im Browser …</button></> },
    { pane: 'konto', title: 'Adresse von ASK', text: state.askUrl || '–', keywords: 'url server schule' },
    { pane: 'darstellung', title: 'Farbschema', text: 'Hell, Dunkel oder wie in Windows eingestellt.', keywords: 'theme hell dunkel',
      control: <Segmented name="Farbschema" value={state.theme || 'system'} onChange={(theme) => api().setSettings({ theme })} options={[['system', 'System'], ['hell', 'Hell'], ['dunkel', 'Dunkel']]} /> },
    { pane: 'darstellung', title: 'Grösse', text: 'Ctrl + und Ctrl − vergrössern und verkleinern, Ctrl 0 setzt zurück.', keywords: 'zoom schrift' },
    { pane: 'darstellung', title: 'Schrift im Chat', text: 'Grösse der Schrift in den Nachrichten und im Eingabefeld.', keywords: 'schriftgrösse font klein gross lesen',
      control: <Segmented name="Schrift im Chat" value={state.prefs?.fontSize || 'normal'} onChange={(fontSize) => api().setPrefs({ fontSize })} options={[['klein', 'Klein'], ['normal', 'Normal'], ['gross', 'Gross']]} /> },
    { pane: 'darstellung', title: 'Breite des Chats', text: 'Breit nutzt grosse Bildschirme besser, etwa für Tabellen und Code.', keywords: 'breit schmal spalte',
      control: <Segmented name="Breite des Chats" value={state.prefs?.chatWidth || 'normal'} onChange={(chatWidth) => api().setPrefs({ chatWidth })} options={[['normal', 'Normal'], ['breit', 'Breit']]} /> },
    { pane: 'darstellung', title: 'Neue Seitenleiste', text: 'Angeheftete Chats oben, Chats nach Heute, Gestern und Diese Woche mit Zeit, Projekte als farbige Karten (nur das aktuelle offen) und klarere Trennung der Bereiche.',
      keywords: 'seitenleiste sidebar links layout projekte karten angeheftet datum',
      control: <Toggle id="pref-sidebar-new" label="Neue Seitenleiste" checked={!!state.prefs?.sidebarNew} onChange={(v) => api().setPrefs({ sidebarNew: v })} /> },
    { pane: 'darstellung', title: 'Tabs zeigen', text: 'Die Leiste mit den offenen Chats oben. Aus: Du wechselst Chats in der Seitenleiste; Ctrl+Tab, Ctrl+1 bis 9 und Ctrl+W gehen weiter.',
      keywords: 'tabs reiter leiste oben ausblenden',
      control: <Toggle id="pref-tabs" label="Tabs zeigen" checked={state.prefs?.tabs !== false} onChange={(v) => api().setPrefs({ tabs: v })} /> },
    { pane: 'darstellung', title: 'Akzentfarbe', text: 'Farbe von Knöpfen, Markierungen und deinen Nachrichten.', keywords: 'farbe akzent violett blau grün orange pink',
      control: <Segmented name="Akzentfarbe" value={state.prefs?.accent || ''} onChange={(accent) => api().setPrefs({ accent })} options={[['', 'TF Blau'], ['violett', 'Violett'], ['blau', 'Blau'], ['gruen', 'Grün'], ['orange', 'Orange'], ['pink', 'Pink']]} /> },
    { pane: 'chat', title: 'Details zeigen', text: 'Gedanken und alle Arbeitsschritte zeigen (Ctrl+O).', keywords: 'ansicht ausführlich verbose',
      control: <Toggle id="pref-verbose" label="Details zeigen" checked={!!state.prefs?.verbose} onChange={onVerbose} /> },
    { pane: 'chat', title: 'Senden mit', text: 'Enter sendet, Shift+Enter macht eine neue Zeile. Mit Ctrl+Enter macht Enter eine neue Zeile, gesendet wird mit Ctrl+Enter.', keywords: 'enter senden taste neue zeile',
      control: <Segmented name="Senden mit" value={state.prefs?.sendKey || 'enter'} onChange={(sendKey) => api().setPrefs({ sendKey })} options={[['enter', 'Enter'], ['ctrl', 'Ctrl+Enter']]} /> },
    { pane: 'chat', title: 'Schritte offen zeigen', text: 'Die Arbeitsschritte eines fertigen Auftrags aufgeklappt lassen (sonst ab vier Schritten eingeklappt).', keywords: 'schritte aufgeklappt details',
      control: <Toggle id="pref-steps-open" label="Schritte offen zeigen" checked={!!state.prefs?.stepsOpen} onChange={(v) => api().setPrefs({ stepsOpen: v })} /> },
    { pane: 'chat', title: 'Sicherungen behalten', text: 'So lange lassen sich Aufträge mit «Rückgängig» zurücksetzen. Länger braucht mehr Platz auf dem Laptop.', keywords: 'rückgängig sicherung backup tage aufbewahren',
      control: <Segmented name="Sicherungen behalten" value={String(state.prefs?.backupDays || 14)} onChange={(v) => api().setPrefs({ backupDays: Number(v) })} options={[['7', '7 Tage'], ['14', '14 Tage'], ['30', '30 Tage']]} /> },
    { pane: 'chat', title: 'Eigene Anweisungen', text: 'Was ASK immer beachten soll (z. B. «Antworte kurz», «Ich bin in der 3. Lehrjahr Informatik»), für alle Projekte und für dieses Projekt (/anweisungen).',
      keywords: 'anweisungen instructions systemprompt immer beachten vorgaben',
      control: <button type="button" id="settings-instructions" className="btn" onClick={() => go('instructions')}>Bearbeiten …</button> },
    { pane: 'chat', title: 'Aufgabenliste einklappen', text: 'Die Liste über dem Eingabefeld nach dem Auftrag einklappen.',
      control: <Toggle id="pref-todo" label="Aufgabenliste einklappen" checked={state.prefs?.todoCollapsed ?? true} onChange={(v) => api().setPrefs({ todoCollapsed: v })} /> },
    { pane: 'chat', title: 'Frühere Chats', text: 'ASK darf frühere Chats im selben Projekt durchsuchen und lesen (/chats).', keywords: 'verlauf',
      control: <Toggle label="Frühere Chats" checked={!!state.chatMemory} onChange={(v) => api().setChatMemory(v)} /> },
    { pane: 'chat', title: 'Interaktive Antworten', text: 'ASK darf Antworten mit Diagrammen, Quiz, Rechnern, Auswahlknöpfen und kleinen Programmen ohne Internet zeigen. Aus: nur Text.',
      keywords: 'intelligent ui interaktiv diagramm quiz rechner widget bausteine html',
      control: <Toggle id="pref-interactive" label="Interaktive Antworten" checked={!!state.interactiveUi} onChange={(v) => api().setInteractiveUi(v)} /> },
    { pane: 'chat', title: 'Lernmodus', text: 'Mit /lernen gibt ASK in einem Chat Hinweise und Leitfragen statt fertiger Lösungen und ändert keine Dateien. Aus: /lernen gibt es nicht.',
      keywords: 'lernen schule hinweise tutor lösung',
      control: <Toggle id="pref-learn" label="Lernmodus erlauben" checked={state.learnMode !== false} onChange={(v) => api().setSettings({ learnMode: v })} /> },
    { pane: 'chat', title: 'Vor jeder Dateiänderung fragen', text: 'ASK zeigt vor jedem Schreiben oder Ändern einer Datei, was sich ändert (+ und −). Du erlaubst, erlaubst alle in diesem Auftrag oder lehnst mit einem Hinweis ab. Gilt auch im Modus «Auto».',
      keywords: 'diff vorschau rückfrage datei ändern erlauben',
      control: <Toggle id="pref-approve-files" label="Vor jeder Dateiänderung fragen" checked={!!state.approveFiles} onChange={(v) => api().setSettings({ approveFiles: v })} /> },
    { pane: 'chat', title: 'Ziel prüfen lassen', text: 'Meldet ASK bei /goal das Ziel als erreicht, prüft ein unabhängiger Prüfer, ob das stimmt (höchstens zweimal «noch nicht» pro Ziel).',
      keywords: 'goal ziel prüfer kontrolle',
      control: <Toggle id="pref-goal-judge" label="Ziel prüfen lassen" checked={state.goalJudge !== false} onChange={(v) => api().setSettings({ goalJudge: v })} /> },
    { pane: 'chat', title: 'Chats in ASK speichern',
      text: `Deine Chats liegen auch in ASK, damit du sie im Browser, am Handy und auf anderen Laptops weiterführen kannst. Chats eines Projekts kommen dort in einen Ordner mit dem Namen des Projekts; die Dateien des Projekts bleiben auf dem Laptop, aber was ASK daraus gelesen hat, steht im Chat.${state.chatSyncError ? ` Letzter Abgleich ging nicht: ${state.chatSyncError}` : ''}`,
      keywords: 'sync abgleich synchronisieren handy browser geräte open webui verlauf',
      control: <span className="row-ctrl"><Toggle id="pref-chatsync" label="Chats in ASK speichern" checked={state.chatSync !== false} onChange={(v) => api().setChatSync(v)} />
        <button type="button" className="btn small" onClick={() => api().syncChatsNow()}>Jetzt abgleichen</button></span> },
    { pane: 'chat', title: 'Werkzeuge aus ASK',
      text: (state.askToolList || []).length
        ? `Dieselben Werkzeuge wie auf der Webseite von ASK: ${state.askToolList.map((t) => t.name).join(', ')}. Sie laufen auf dem Server von ASK und sehen keine Dateien des Projekts. Die Vorgaben des Modells sind von selbst an; weitere schaltest du im Eingabefeld unter «Werkzeuge» pro Chat ein.`
        : 'ASK bietet deinem Konto keine Werkzeuge an (oder du bist nicht angemeldet). Bilder mit Flux stehen unter «Bilder erstellen».',
      keywords: 'tools werkzeuge open webui server mcp netbox funktionen',
      control: <span className="row-ctrl"><Toggle id="pref-asktools" label="Werkzeuge aus ASK" checked={state.askTools !== false} onChange={(v) => api().setAskTools(v)} />
        <button type="button" className="btn small" onClick={() => api().refreshAskTools()}>Neu laden</button></span> },
    { pane: 'modelle', title: 'Prüfung im Modus «Auto»', text: 'Ein Modell in ASK prüft jeden Befehl und fragt nur bei Gefährlichem. Ein schnelles Modell genügt.',
      control: <ModelSelect id="review-model" label="Modell für die Prüfung" value={state.reviewModel} models={state.models} onChange={(v) => api().setSettings({ reviewModel: v })} /> },
    { pane: 'modelle', title: 'Subagents', text: 'ASK kann Teile grosser Aufträge an Subagents abgeben, die selbständig arbeiten und einen Bericht zurückgeben (früher «Hilfsagenten»). Ein schnelles Modell spart Zeit.',
      keywords: 'hilfsagenten teilaufgabe agents parallel',
      control: <ModelSelect id="helper-model" label="Modell für Subagents" value={state.helperModel} models={state.models} onChange={(v) => api().setSettings({ helperModel: v })} /> },
    { pane: 'modelle', title: 'Subagents gleichzeitig', text: 'So viele Subagents arbeiten in einem Chat gleichzeitig. Weniger schont die gemeinsamen Server von ASK.',
      keywords: 'parallel hilfsagenten teilaufgabe last',
      control: <label className="s-select"><select id="subagents-parallel" aria-label="Subagents gleichzeitig" value={String(state.subagents || 3)}
        onChange={(e) => api().setSettings({ subagents: Number(e.target.value) })}>
        {[1, 2, 3].map((n) => <option key={n} value={n}>{n}</option>)}</select><Icon name="chevDown" size={13} /></label> },
    { pane: 'modelle', title: 'Aufteilen in ASK Code', text: 'In ASK Code arbeitet ASK als Orchestrator: Es verteilt die Arbeit an Subagents mit Rollen (Worker, Security, Reviewer, Tester, Doku), Prüfer sprechen sich direkt mit dem Worker ab. «Nur bei grossen Aufträgen» teilt seltener auf und schont die Server.',
      keywords: 'orchestrator subagents rollen security reviewer tester doku aufteilen workflow',
      control: <label className="s-select"><select id="code-subagents" aria-label="Aufteilen in ASK Code" value={state.codeSubagents === 'gross' ? 'gross' : 'oft'}
        onChange={(e) => api().setSettings({ codeSubagents: e.target.value })}>
        <option value="oft">So oft wie möglich</option><option value="gross">Nur bei grossen Aufträgen</option></select><Icon name="chevDown" size={13} /></label> },
    { pane: 'modelle', title: 'Kontextgrösse', text: 'So viel Verlauf geht höchstens an das Modell. Meldet ASK für ein Modell ein kleineres Fenster, gilt das kleinere. Der Ring im Eingabefeld zeigt, wie voll es ist.', keywords: 'kontext token fenster context verlauf',
      control: <NumberField id="context-size" label="Kontextgrösse in Token" value={state.contextSize ?? 250000} min={8000} max={2000000} onChange={(v) => api().setSettings({ contextSize: v })} /> },
    { pane: 'modelle', title: 'Reserve zum Zusammenfassen', text: 'Ist der Verlauf bis auf diese Reserve voll, fasst ASK die älteren Aufträge zusammen und arbeitet weiter; du siehst weiterhin den ganzen Chat. /zusammenfassen tut es sofort.', keywords: 'kontext komprimieren puffer buffer zusammenfassen kompakt',
      control: <NumberField id="context-reserve" label="Reserve in Token" value={state.contextReserve ?? 30000} min={2000} max={500000} onChange={(v) => api().setSettings({ contextReserve: v })} /> },
    { pane: 'gedaechtnis', title: 'Gedächtnis', text: 'ASK merkt sich Vorlieben, Kenntnisse und Projektwissen für alle Chats (/gedaechtnis).', badge: 'Nur lokal',
      control: <Toggle label="Gedächtnis" checked={state.memory !== false} onChange={(v) => api().setMemoryEnabled(v)} /> },
    { pane: 'gedaechtnis', title: 'Gespeicherte Einträge', text: 'Ansehen, ändern, löschen oder selbst etwas eintragen.',
      control: <button type="button" id="settings-memory" className="btn" onClick={() => go('memory')}>Ansehen …</button> },
    { pane: 'benachrichtigungen', title: 'Meldungen von Windows', text: 'Wenn ASK fertig ist oder etwas fragt und du in einem anderen Fenster bist.', keywords: 'benachrichtigung',
      control: <Toggle label="Benachrichtigungen" checked={state.prefs?.notify !== false} onChange={(v) => api().setPrefs({ notify: v })} /> },
    { pane: 'benachrichtigungen', title: 'Im Hintergrund weiterlaufen', text: 'Das Kreuz schliesst nur das Fenster: ASK bleibt unten rechts im Infobereich, laufende Chats und geplante Aufgaben arbeiten weiter. «ASK beenden» im Menü des Symbols beendet ASK.',
      keywords: 'tray infobereich hintergrund schliessen minimieren geplant',
      control: <Toggle id="pref-tray" label="Im Hintergrund weiterlaufen" checked={!!state.tray} onChange={(v) => api().setSettings({ tray: v })} /> },
    { pane: 'benachrichtigungen', title: 'Mit Windows starten', text: 'ASK startet beim Anmelden an Windows, mit «Im Hintergrund weiterlaufen» unsichtbar im Infobereich. Nützlich für geplante Aufgaben.',
      keywords: 'autostart windows start anmelden geplant',
      control: <Toggle id="pref-autostart" label="Mit Windows starten" checked={!!state.autostart} onChange={(v) => api().setSettings({ autostart: v })} /> },
    { pane: 'benachrichtigungen', title: 'Geplante Aufgaben', text: 'Aufträge zu festen Zeiten oder in einem Takt, jeder Lauf in einem neuen Chat (/geplant).',
      keywords: 'geplant zeitplan cron wiederholen täglich wöchentlich',
      control: <button type="button" id="settings-schedule" className="btn" onClick={() => go('schedule')}>Öffnen …</button> },
    { pane: 'skills', title: 'Skills von ASK kurz halten', text: 'Skills, die ASK für dich anlegt («Mit ASK erstellen»), haben höchstens 3000 Zeichen, damit du die ganze Anleitung vor dem Speichern lesen kannst. Aus: auch längere Anleitungen; die Rückfrage zeigt sie trotzdem ganz.',
      keywords: 'länge lang zeichen grenze limit 3000 anleitung skill erstellen',
      control: <Toggle id="pref-skill-limit" label="Skills von ASK kurz halten" checked={state.skillLimit !== false} onChange={(v) => api().setSettings({ skillLimit: v })} /> },
    { pane: 'github', title: 'Git-Konten', text: 'GitHub, GitLab (auch das der Schule) und andere Git-Server: Projekte holen und hochladen, Branches, Pull und Merge Requests.', keywords: 'github gitlab git token repository',
      control: <button type="button" className="btn" onClick={() => go('github')}><Icon name="git" size={15} /> Git-Konten …</button> },
    { pane: 'ueber', title: `Version ${state.version}`, text: UPDATE_TEXT[u.state] || (u.enabled ? 'ASK sucht regelmässig nach neuen Versionen.' : 'Updates gibt es nur in der installierten App.'), keywords: 'update',
      control: u.enabled ? <button type="button" id="settings-update" className="btn" onClick={() => api().updateAction()}>Nach Updates suchen</button> : null },
    { pane: 'ueber', title: 'Automatisch nach Updates suchen', text: 'Kurz nach dem Start und danach alle 6 Stunden. Aus: nur mit «Nach Updates suchen».', keywords: 'update automatisch prüfen',
      control: <Toggle id="pref-auto-update" label="Automatisch nach Updates suchen" checked={state.prefs?.autoUpdate !== false} onChange={(v) => api().setPrefs({ autoUpdate: v })} /> },
    { pane: 'ueber', title: 'Beta-Versionen erhalten', text: 'Neue Funktionen früher ausprobieren. Beta-Versionen können Fehler haben.',
      control: <Toggle id="pref-beta" label="Beta-Versionen erhalten" checked={!!u.beta} onChange={(v) => api().setBetaUpdates(v, false)} /> },
    { pane: 'ueber', title: 'Einführung', text: 'Die kurze Tour durch ASK nochmals ansehen.', keywords: 'tour hilfe',
      control: <button type="button" id="settings-tour" className="btn" onClick={() => go('tour')}>Zeigen</button> },
    { pane: 'ueber', title: 'Tastenkombinationen', text: 'Alle Tastenkürzel auf einen Blick.', keywords: 'shortcuts tastatur',
      control: <button type="button" className="btn" onClick={() => go('shortcuts')}>Anzeigen</button> },
    { pane: 'ueber', title: 'Terminal', text: 'Meldungen des Terminals, in dem ASK Befehle ausführt.',
      control: <button type="button" className="btn" onClick={() => go('terminal')}>Terminal …</button> },
    { pane: 'ueber', title: 'Anmeldungen im Browser der App', text: 'Cookies und Anmeldungen im eingebauten Browser löschen.',
      control: <button type="button" className="btn" onClick={() => api().browserClear()}>Löschen …</button> },
  ];
}

export default function SettingsDialog({ state, pane: initialPane, go, onClose, onVerbose, onCompose, onPane }) {
  const [pane, setPaneState] = useState(ALL.some((p) => p.id === initialPane) ? initialPane : 'konto');
  const [query, setQuery] = useState('');
  // Bereich merken, damit untere Dialoge (Vorschau, Katalog …) dorthin zurückkehren
  const setPane = (id) => { setPaneState(id); onPane?.(id); };
  // Ein Knopf im Fenster selbst wechselt den Bereich über den Dialog: übernehmen.
  // Ohne das blieb der Bereich stehen, weil er nur beim Öffnen gelesen wurde, und der Knopf tat nichts.
  useEffect(() => {
    if (ALL.some((p) => p.id === initialPane)) { setPaneState(initialPane); setQuery(''); }
  }, [initialPane]);
  const search = useRef(null);
  useEffect(() => { search.current?.focus(); }, []);
  const rows = rowsOf(state, go, onVerbose, onClose);
  const q = query.trim().toLowerCase();
  const hits = q ? rows.filter((r) => `${r.title} ${r.text || ''} ${r.keywords || ''} ${ALL.find((p) => p.id === r.pane)?.label}`.toLowerCase().includes(q)) : [];
  const paneHits = q ? ALL.filter((p) => p.label.toLowerCase().includes(q) || (p.id === 'skills' && /skill|katalog|anleitung/.test(q))) : [];
  const current = ALL.find((p) => p.id === pane);
  const showRow = (r, i) => <Row key={`${r.pane}${i}`} title={r.title} text={r.text} badge={r.badge}>{r.control}</Row>;
  return (
    <div id="dlg-settings" className="dialog settings-dialog" role="dialog" aria-modal="true" aria-labelledby="dlg-settings-title">
      <div className="dialog-head">
        <h1 id="dlg-settings-title">Einstellungen</h1>
        <button type="button" className="icon-btn" aria-label="Schliessen" onClick={onClose}><Icon name="close" size={16} /></button>
      </div>
      <div className="settings-body">
        <nav className="settings-nav" aria-label="Bereiche">
          <label className="settings-search">
            <Icon name="search" size={15} />
            <input ref={search} type="search" placeholder="Suchen" value={query} onChange={(e) => setQuery(e.target.value)} aria-label="Einstellungen durchsuchen"
              onKeyDown={(e) => { if (e.key === 'Escape' && query) { e.stopPropagation(); setQuery(''); } }} />
          </label>
          {PANES.map((group, gi) => (
            <div key={gi} className="settings-group">
              {group.map((p) => (
                <button key={p.id} type="button" className={!q && pane === p.id ? 'on' : ''} aria-current={!q && pane === p.id ? 'page' : undefined}
                  onClick={() => { setQuery(''); setPane(p.id); }}>
                  <Icon name={p.icon} size={16} /> {p.label}
                </button>
              ))}
            </div>
          ))}
          <span className="spacer" />
          <button type="button" className="settings-foot" onClick={() => go('shortcuts')}>Tastenkombinationen <Icon name="arrowRight" size={13} /></button>
        </nav>
        <section className="settings-pane" aria-live="polite">
          {q ? (
            <>
              <h2>Suche</h2>
              {paneHits.map((p) => (
                <Row key={p.id} title={p.label} text="Bereich öffnen"><button type="button" className="btn small" onClick={() => { setQuery(''); setPane(p.id); }}>Öffnen</button></Row>
              ))}
              {hits.map(showRow)}
              {!hits.length && !paneHits.length ? <p className="muted">Nichts gefunden.</p> : null}
            </>
          ) : (
            <>
              <h2>{current.label}</h2>
              {pane === 'nutzung' ? <UsageView /> : null}
              {/* Skills setzt seine Zeilen selbst an die passende Stelle (unter «Eigene Skills»), nicht ans Ende hinter die Kataloge */}
              {pane === 'skills'
                ? <SkillsPane state={state} go={go} onCompose={onCompose} rows={rows.filter((r) => r.pane === pane).map(showRow)} />
                : rows.filter((r) => r.pane === pane).map(showRow)}
            </>
          )}
        </section>
      </div>
    </div>
  );
}

// ---------- Skills ----------

function useSkills() {
  const [list, setList] = useState(null);
  useEffect(() => {
    const load = () => api().skillsList().then((l) => setList(Array.isArray(l) ? l : [])).catch(() => setList([]));
    load();
    const off = api().onMemoryChanged?.(load);
    return () => { if (typeof off === 'function') off(); };
  }, []);
  return list;
}

function Message({ msg }) {
  if (!msg) return null;
  return <p className={`s-msg${msg.bad ? ' bad' : ''}`} role={msg.bad ? 'alert' : 'status'}>{msg.text}</p>;
}

function installedText(res) {
  if (res?.kind === 'skill') return `Skill «/${res.skill?.slug || ''}» hinzugefügt.`;
  return 'Hinzugefügt.';
}

function CatalogSection({ state, go }) {
  const [repo, setRepo] = useState('');
  const [link, setLink] = useState('');
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState(null);
  const [choose, setChoose] = useState(null);
  const catalogs = state.catalogs || [];
  const addCatalog = async () => {
    const r = await api().catalogSources([...catalogs.filter((c) => c.eigen).map((c) => c.repo), repo.trim()]);
    if (r?.ok === false) setMsg({ bad: true, text: r.reason });
    else { setRepo(''); setMsg(null); }
  };
  const removeCatalog = (name) => api().catalogSources(catalogs.filter((c) => c.eigen && c.repo !== name).map((c) => c.repo));
  const fromLink = async () => {
    setBusy(true); setMsg(null); setChoose(null);
    const r = await api().catalogLink(link.trim()).catch((e) => ({ ok: false, reason: String(e?.message || e) }));
    setBusy(false);
    if (!r?.ok) { if (!r?.canceled) setMsg({ bad: true, text: r?.reason || 'Nicht hinzugefügt.' }); return; }
    if (r.choose) { setChoose({ repo: r.repo, items: r.choose }); return; }
    setLink(''); setMsg({ text: installedText(r) });
  };
  const pick = async (it) => {
    const r = await api().catalogInstall(choose.repo, it.kind, it.path);
    setMsg(r?.ok ? { text: installedText(r) } : { bad: !r?.canceled, text: r?.reason || 'Abgebrochen.' });
  };
  return (
    <>
      <h3>Kataloge</h3>
      <p className="s-text">Skills aus öffentlichen GitHub-Repositories, z. B. von Anthropic (Englisch; ASK antwortet trotzdem auf Deutsch).</p>
      {catalogs.map((c) => (
        <Row key={c.repo} title={c.repo} text={c.eigen ? 'Von dir hinzugefügt' : 'Mitgeliefert'}>
          <button type="button" className="btn small" onClick={() => go('catalog', { repo: c.repo })}>Durchsuchen …</button>
          {c.eigen ? <button type="button" className="icon-btn" title="Katalog entfernen" aria-label={`Katalog ${c.repo} entfernen`} onClick={() => removeCatalog(c.repo)}><Icon name="close" size={14} /></button> : null}
        </Row>
      ))}
      <div className="s-inline">
        <input className="input" placeholder="Weiterer Katalog: besitzer/repository" value={repo} onChange={(e) => setRepo(e.target.value)} aria-label="Katalog hinzufügen"
          onKeyDown={(e) => { if (e.key === 'Enter' && repo.trim()) addCatalog(); }} />
        <button type="button" className="btn" disabled={!repo.trim()} onClick={addCatalog}>Katalog hinzufügen</button>
      </div>
      <h3>Von Link hinzufügen</h3>
      <p className="s-text">Link auf einen Ordner mit SKILL.md auf GitHub.</p>
      <div className="s-inline">
        <input className="input" placeholder="https://github.com/anthropics/skills/tree/main/skills/frontend-design" value={link} onChange={(e) => setLink(e.target.value)} aria-label="Link"
          onKeyDown={(e) => { if (e.key === 'Enter' && link.trim() && !busy) fromLink(); }} />
        <button type="button" className="btn" disabled={!link.trim() || busy} onClick={fromLink}>{busy ? 'Lädt …' : 'Hinzufügen'}</button>
      </div>
      {choose ? (
        <div className="s-list">
          <p className="s-text">Unter dem Link liegen mehrere Einträge. Wähle aus:</p>
          {choose.items.map((it) => (
            <Row key={it.path} title={it.path || choose.repo}>
              <button type="button" className="btn small" onClick={() => pick(it)}>Hinzufügen</button>
            </Row>
          ))}
        </div>
      ) : null}
      <Message msg={msg} />
    </>
  );
}

function SkillsPane({ state, go, onCompose, rows }) {
  const list = useSkills();
  const own = (list || []).filter((s) => s.source !== 'standard');
  const std = (list || []).filter((s) => s.source === 'standard');
  const [msg, setMsg] = useState(null);
  const importIt = async (folder = false) => {
    const r = await (folder ? api().skillsImportFolder() : api().skillsImport());
    if (r?.ok === false) setMsg({ bad: true, text: r.reason });
    else if (r?.skill) setMsg({ text: `Skill «/${r.skill.slug}» importiert${r.files ? ` mit ${r.files} Zusatzdateien` : ''}.` });
  };
  return (
    <div className="s-section">
      <p className="s-text lead">Skills sind Anleitungen für wiederkehrende Aufträge. ASK liest einen passenden Skill selbst; mit /name rufst du ihn direkt auf.</p>
      <div className="s-actions">
        <button type="button" className="btn primary" id="skills-new" onClick={() => go('skills', { slug: '' })}><Icon name="plus" size={14} /> Neuer Skill</button>
        <button type="button" className="btn" onClick={() => onCompose('/skill-erstellen ')}><Icon name="spark" size={14} /> Mit ASK erstellen</button>
        <button type="button" className="btn" id="skills-import" onClick={() => importIt(false)}>Importieren …</button>
        <button type="button" className="btn" id="skills-import-folder" title="Ordner mit SKILL.md und Zusatzdateien (Vorlagen, Skripte), wie bei Claude" onClick={() => importIt(true)}>Ordner importieren …</button>
      </div>
      <Message msg={msg} />
      <h3>Eigene Skills</h3>
      {list === null ? <p className="muted">Lädt …</p> : !own.length ? <p className="muted small">Noch keine eigenen Skills.</p> : own.map((s) => (
        <Row key={`e-${s.slug}`} title={`/${s.slug}`} text={s.description}>
          <button type="button" className="btn small" onClick={() => go('skills', { slug: s.slug })}>Bearbeiten</button>
        </Row>
      ))}
      {rows}
      <h3>Mitgeliefert</h3>
      {std.map((s) => (
        <Row key={`s-${s.slug}`} title={`/${s.slug}`} text={s.description} badge={s.replaced ? 'durch eigenen ersetzt' : null}>
          <button type="button" className="btn small" onClick={() => go('skill-view', { slug: s.slug })}>Ansehen</button>
          <Toggle label={`Skill ${s.slug}`} checked={s.enabled} disabled={s.replaced} onChange={(v) => api().skillsEnable(s.slug, v)} />
        </Row>
      ))}
      <CatalogSection state={state} go={go} />
    </div>
  );
}

// ---------- Untere Dialoge ----------

export function SubDialog({ id, title, onClose, children, actions, wide = true }) {
  return (
    <div id={id} className={`dialog${wide ? ' wide' : ''}`} role="dialog" aria-modal="true" aria-labelledby={`${id}-title`}>
      <div className="dialog-head">
        <h1 id={`${id}-title`}>{title}</h1>
        <button type="button" className="icon-btn" aria-label="Schliessen" onClick={onClose}><Icon name="close" size={16} /></button>
      </div>
      <div className="dialog-body">{children}</div>
      {actions ? <div className="actions">{actions}</div> : null}
    </div>
  );
}

function CatalogEntry({ e, repo, state, onAdd }) {
  return (
    <div className="s-row cat-row kind-skill">
      <span className="cat-icon" aria-hidden="true"><Icon name="bolt" size={16} /></span>
      <div className="s-row-text">
        <div className="s-title">/{e.name}</div>
        {e.description ? <div className="s-text">{e.description}</div> : null}
      </div>
      <div className="s-row-ctl">
        <button type="button" className="btn small ghost" onClick={() => api().openLink(`https://github.com/${repo}/tree/HEAD/${e.path}`)}>Ansehen</button>
        {e.installiert || state === 'ok' ? <span className="muted small cat-done"><Icon name="check" size={13} /> Hinzugefügt</span>
          : <button type="button" className="btn small" disabled={state === 'lädt'} onClick={() => onAdd(e)}>{state === 'lädt' ? 'Lädt …' : 'Hinzufügen'}</button>}
      </div>
    </div>
  );
}

export function CatalogDialog({ repo, onClose }) {
  const [res, setRes] = useState(null);
  const [done, setDone] = useState({});
  const [msg, setMsg] = useState(null);
  const [filter, setFilter] = useState('');
  useEffect(() => { api().catalogList(repo).then(setRes).catch((e) => setRes({ ok: false, reason: String(e?.message || e) })); }, [repo]);
  const add = async (e) => {
    setDone((d) => ({ ...d, [e.path]: 'lädt' }));
    const r = await api().catalogInstall(repo, e.kind, e.path).catch((err) => ({ ok: false, reason: String(err?.message || err) }));
    setDone((d) => ({ ...d, [e.path]: r?.ok ? 'ok' : '' }));
    setMsg(r?.ok ? { text: installedText(r) } : r?.canceled ? null : { bad: true, text: r?.reason || 'Nicht hinzugefügt.' });
  };
  // Nur Skills (Mods gibt es nicht mehr, E121)
  const all = (res?.entries || []).filter((e) => e.kind === 'skill');
  const q = filter.trim().toLowerCase();
  const matching = all.filter((e) => `${e.name} ${e.description}`.toLowerCase().includes(q));
  return (
    <SubDialog id="dlg-catalog" title={`Katalog ${repo}`} onClose={onClose} actions={<button type="button" className="btn primary" onClick={onClose}>Fertig</button>}>
      <p className="s-text">Einträge aus <button type="button" className="linkish" onClick={() => api().openLink(`https://github.com/${repo}`)}>github.com/{repo}</button>. Sieh dir einen Eintrag an, bevor du ihn hinzufügst.</p>
      {!res ? <p className="muted">Lädt …</p> : res.ok === false ? <p className="s-msg bad" role="alert">{res.reason}</p> : (
        <>
          <div className="cat-tools">
            <input className="input" type="search" placeholder="Filtern" value={filter} onChange={(e) => setFilter(e.target.value)} aria-label="Einträge filtern" />
          </div>
          <section className="cat-section kind-skill">
            <h3><Icon name="bolt" size={14} /> Skills <span className="cat-count">{matching.length}</span></h3>
            <p className="s-text cat-lead">Anleitungen, die ASK bei passenden Aufträgen liest. Direkt aufrufen mit /name im Eingabefeld.</p>
            <div className="s-list">
              {!matching.length ? <p className="muted small">{q ? 'Nichts gefunden.' : 'Keine Skills in diesem Katalog.'}</p>
                : matching.map((e) => <CatalogEntry key={e.path} e={e} repo={repo} state={done[e.path]} onAdd={add} />)}
            </div>
          </section>
        </>
      )}
      <Message msg={msg} />
    </SubDialog>
  );
}

export function SkillViewDialog({ slug, onClose, onCopy }) {
  const [s, setS] = useState(null);
  useEffect(() => { api().skillsGet(slug, 'standard').then((x) => setS(x || false)); }, [slug]);
  return (
    <SubDialog id="dlg-skill-view" title={`/${slug}`} onClose={onClose} actions={(
      <>
        <span className="muted small">Mitgeliefert. Für eine eigene Fassung: kopieren und als neuen Skill speichern.</span>
        <span className="spacer" />
        {s ? <button type="button" className="btn" onClick={() => onCopy(s)}>Als eigenen Skill kopieren</button> : null}
        <button type="button" className="btn primary" onClick={onClose}>Schliessen</button>
      </>
    )}>
      {s === null ? <p className="muted">Lädt …</p> : !s ? <p className="muted">Nicht gefunden.</p> : (
        <>
          <p className="s-text">{s.description}</p>
          <pre className="skill-code skill-body">{s.body}</pre>
        </>
      )}
    </SubDialog>
  );
}

export const SHORTCUTS = [
  ['Chats', [['Ctrl+K', 'Zu einem Chat oder Projekt springen'], ['Ctrl+N', 'Neuer Chat'], ['Ctrl+W', 'Tab schliessen'], ['Ctrl+Tab', 'Nächster Tab'], ['Ctrl+Shift+Tab', 'Vorheriger Tab'], ['Ctrl+1 … 9', 'Zu Tab springen'], ['Ctrl+Shift+T', 'Geschlossenen Tab wieder öffnen']]],
  ['Suchen', [['Ctrl+F', 'Im Chat suchen'], ['Enter', 'Nächster Treffer'], ['Shift+Enter', 'Vorheriger Treffer']]],
  ['Eingabe', [['Enter', 'Senden (während eines Auftrags: ASK beim nächsten Schritt Bescheid geben)'], ['Alt+Enter', 'Während eines Auftrags: nach dem Auftrag senden'], ['Shift+Enter', 'Neue Zeile'], ['/', 'Befehle und Skills'], ['@', 'Datei erwähnen'], ['Esc', 'Auftrag stoppen']]],
  ['Ansicht', [['F1', 'Hilfe'], ['Ctrl+,', 'Einstellungen'], ['Ctrl+O', 'Details zeigen'], ['Ctrl+T', 'Aufgabenliste ein- und ausklappen'], ['Ctrl +', 'Grösser'], ['Ctrl −', 'Kleiner'], ['Ctrl+0', 'Normale Grösse']]],
  ['Fehler', [['Ctrl+R', 'ASK-Seite neu laden'], ['Ctrl+Shift+J', 'Entwicklertools der Oberfläche']]],
];

export function ShortcutsDialog({ onClose }) {
  return (
    <SubDialog id="dlg-shortcuts" title="Tastenkombinationen" onClose={onClose} actions={<button type="button" className="btn primary" onClick={onClose}>Fertig</button>}>
      <div className="shortcuts">
        {SHORTCUTS.map(([group, list]) => (
          <section key={group}>
            <h3>{group}</h3>
            <dl>{list.map(([k, t]) => <div key={k} className="sc-row"><dt>{k.split(/\+(?=.)/).map((p, i) => <kbd key={i}>{p.trim()}</kbd>)}</dt><dd>{t}</dd></div>)}</dl>
          </section>
        ))}
      </div>
    </SubDialog>
  );
}
