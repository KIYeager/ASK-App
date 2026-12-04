import { useCallback, useEffect, useRef, useState } from 'react';
import Icon from './Icon.jsx';
import PopMenu from './PopMenu.jsx';
import SharedSection from './SharedSection.jsx';
import { api } from '../api.js';
import { formatTime, shortTime } from '../lib/format.js';
import { dayGroups, sideTime } from '../lib/sidebar.mjs';

const FREE_SHOWN = 8; // Chats ohne Projekt: so viele, bis man «Alle zeigen» wählt
const toggled = (set, key) => { const n = new Set(set); if (n.has(key)) n.delete(key); else n.add(key); return n; };

// Linke Leiste: oben die Chats ohne Projekt (ENTSCHEIDE E78), darunter die Projekte (ein Projekt = ein Arbeitsordner) mit ihren Chats
export default function Sidebar({ groups, chatId, running, runningChats = [], query, setQuery, renaming, onRenameDone, onNewChat, onOpenChat, onDeleteChat,
  onNewProject, onProjectMenu, onNewInProject, state, onSettings, onStatus, onOpen, update, onUpdate, onRefresh, onChatMoved, codeView = false,
  teams = [], activeTeam = null, onOpenTeam, onNewTeam, onDeleteTeam, shared = [], activeShared = null, onOpenShared, onSharedChanged, notice,
  activeSharedFolder = null, onOpenSharedFolder }) {
  const [collapsed, setCollapsed] = useState(() => new Set());
  // Neue Seitenleiste (ENTSCHEIDE E124): nur das aktuelle Projekt ist offen, andere öffnet man von Hand (openProjects);
  // Angeheftet und Projekte lassen sich als Ganzes einklappen (shut)
  const modern = !!state.prefs?.sidebarNew;
  const [openProjects, setOpenProjects] = useState(() => new Set());
  const [shut, setShut] = useState(() => new Set());
  const [allFree, setAllFree] = useState(false);
  const [archiveOpen, setArchiveOpen] = useState(() => new Set()); // Gruppen, deren «Archiv» offen ist
  const [profile, setProfile] = useState(null); // Menü am Profil: { x, y }
  const [menu, setMenu] = useState(null); // { folder, chat, x, y }
  const [teamMenu, setTeamMenu] = useState(null); // Rechtsklick auf einen Kanal (E129): { team, x, y }
  const closeMenu = useCallback(() => setMenu(null), []);
  const [renamingChat, setRenamingChat] = useState(null); // { folder, id }
  const [hits, setHits] = useState({ query: '', list: [] });
  const q = query.trim().toLowerCase();
  // Suche auch im Inhalt der Chats (über alle Projekte), kurz nach dem Tippen
  useEffect(() => {
    const raw = query.trim();
    if (raw.length < 2) { setHits({ query: '', list: [] }); return undefined; }
    const t = setTimeout(async () => {
      let list = [];
      try { list = await api().chatSearch(raw); } catch { list = []; }
      setHits({ query: raw, list: Array.isArray(list) ? list : [] });
    }, 250);
    return () => clearTimeout(t);
  }, [query]);
  const openMenu = (e, folder, chat) => {
    e.preventDefault();
    e.stopPropagation();
    const r = e.currentTarget.getBoundingClientRect();
    setMenu({ folder, chat, x: e.type === 'contextmenu' ? e.clientX : r.left, y: e.type === 'contextmenu' ? e.clientY : r.bottom + 4 });
  };
  const toggle = (folder) => {
    const next = new Set(collapsed);
    if (next.has(folder)) next.delete(folder); else next.add(folder);
    setCollapsed(next);
  };
  const ask = state.ask || {};
  const term = state.terminal || {};
  const termOk = term.state === 'läuft';
  const askOk = ask.state === 'angemeldet';
  // Menü am Profil wie in Claude: Konto, Einstellungen, Abkürzungen, Hilfe, Version
  const profileItems = () => {
    const u = state.update || {};
    let host = state.askUrl || '';
    try { host = new URL(state.askUrl).host; } catch { /* keine Adresse */ }
    return [
      { heading: true, label: ask.user || 'ASK', sub: askOk ? host : 'Nicht angemeldet' },
      { icon: 'settings', label: 'Einstellungen', hint: 'Ctrl+,', run: () => onSettings() },
      { icon: 'chart', label: 'Nutzung', run: () => onOpen({ name: 'settings', pane: 'nutzung' }) },
      { separator: true },
      { icon: 'bolt', label: 'Skills', run: () => onOpen({ name: 'settings', pane: 'skills' }) },
      { icon: 'pin', label: 'Gedächtnis', run: () => onOpen({ name: 'memory' }) },
      { icon: 'trash', label: 'Papierkorb', run: () => onOpen({ name: 'trash' }) },
      { icon: 'git', label: 'Git-Konten', run: () => onOpen({ name: 'github' }) },
      { separator: true },
      { icon: 'help', label: 'Hilfe', hint: 'F1', run: () => onOpen({ name: 'help' }) },
      { icon: 'keyboard', label: 'Tastenkombinationen', run: () => onOpen({ name: 'shortcuts' }) },
      state.releasesUrl ? { icon: 'gift', label: 'Neu in ASK', run: () => api().openLink(state.releasesUrl) } : null,
      { separator: true },
      u.enabled ? { icon: 'reload', label: 'Nach Updates suchen', hint: `ASK ${state.version || ''}`, run: () => api().updateAction() }
        : { icon: 'info', label: `ASK ${state.version || ''}`, enabled: false },
      u.enabled ? { icon: 'spark', label: 'Beta-Versionen erhalten', hint: u.beta ? 'An' : 'Aus', run: () => api().setBetaUpdates(!u.beta, true) } : null,
      { separator: true },
      askOk ? { icon: 'logout', label: 'Abmelden', run: () => api().logout() } : { icon: 'logout', label: 'Anmelden …', run: () => onStatus('ask') },
    ];
  };
  const isBusy = (id) => runningChats.some((r) => r.id === id);
  // Nicht in einen geteilten Ordner (E125): Dort legt man Chats in der Übersicht des Ordners an
  const moveTargets = (from) => groups.filter((g) => !g.missing && !g.shared && g.folder.toLowerCase() !== String(from).toLowerCase());
  const moveChat = async (from, id, to) => {
    let res;
    try { res = await api().chatMove(from, id, to); } catch (err) { res = { ok: false, reason: err?.message || String(err) }; }
    if (res?.ok) onChatMoved?.(id, to);
    else if (res?.reason) onOpen({ name: 'terminal', text: res.reason });
    onRefresh?.();
  };
  const exportChat = async (folder, id) => {
    let res;
    try { res = await api().chatExport(folder, id); } catch (err) { res = { ok: false, reason: err?.message || String(err) }; }
    if (res && !res.ok && !res.canceled && res.reason) onOpen({ name: 'terminal', text: res.reason });
  };
  // ASK Code (E102): nur Code-Sitzungen und nur Projekte; im normalen ASK nur die übrigen Chats
  const ofView = (g) => ({ ...g, chats: (g.chats || []).filter((c) => !!c.code === codeView) });
  const freeGroup = codeView ? null : groups.map(ofView).find((g) => g.free);
  // Ordner von Gruppen (E109) stehen unter «Gruppen», nicht bei den Projekten
  const teamFolders = new Set((state.projects || []).filter((p) => p.gruppe).map((p) => String(p.folder).toLowerCase()));
  const projectGroups = groups.filter((g) => !g.free && !g.shared && !teamFolders.has(String(g.folder).toLowerCase())).map(ofView);
  const shownTeams = q ? teams.filter((t) => t.name.toLowerCase().includes(q)) : teams;
  const busyIn = (g) => runningChats.some((r) => r.folder && r.folder.toLowerCase() === g.folder.toLowerCase());
  // Chats einer Gruppe: der sichtbare, noch leere Chat steht als «Neuer Chat» zuoberst; die Suche filtert nach Titel
  // Archivierte Chats (aus der Fork) stehen nur unter «Archiv (n)»; die Suche findet sie trotzdem.
  // Der offene Chat bleibt sichtbar, auch wenn er archiviert ist.
  const chatsOf = (g) => {
    let chats = g.chats.filter((c) => q || !c.archived || (g.current && c.id === chatId));
    if (g.current && chatId && !g.chats.some((c) => c.id === chatId)) chats = [{ id: chatId, title: 'Neuer Chat', updated: Date.now(), count: 0, placeholder: true }, ...chats];
    return q ? chats.filter((c) => !c.placeholder && c.title.toLowerCase().includes(q)) : chats;
  };
  const archivedOf = (g) => (q ? [] : g.chats.filter((c) => c.archived && !(g.current && c.id === chatId)));
  const toggleArchive = (folder) => setArchiveOpen((s) => { const n = new Set(s); if (n.has(folder)) n.delete(folder); else n.add(folder); return n; });
  // Neue Seitenleiste: angeheftete Chats aller Projekte stehen oben unter «Angeheftet» und nicht noch einmal in ihrer Liste.
  // Bei einer Suche gilt die gewohnte Liste, damit Treffer bei ihrem Projekt stehen.
  const pinnedRows = modern && !q ? [freeGroup, ...projectGroups].filter(Boolean)
    .flatMap((g) => g.chats.filter((c) => c.pinned && !c.archived).map((c) => ({ g, c }))) : [];
  const pinnedIds = new Set(pinnedRows.map((r) => r.c.id));
  const listOf = (g) => (pinnedIds.size ? chatsOf(g).filter((c) => !pinnedIds.has(c.id)) : chatsOf(g));
  const projectCollapsed = (g) => (q ? false : modern && !g.current ? !openProjects.has(g.folder) : collapsed.has(g.folder));
  const toggleProject = (g) => { if (modern && !g.current) setOpenProjects((s) => toggled(s, g.folder)); else toggle(g.folder); };
  const chatRow = (g, c, { swatch = false } = {}) => {
    const active = !activeTeam && !activeShared && !activeSharedFolder && g.current && c.id === chatId; // offene Gruppe (E109), geteilter Chat (E118) oder Ordner (E125): kein Chat aktiv
    if (renamingChat && renamingChat.folder === g.folder && renamingChat.id === c.id) {
      return (
        <li key={c.id} className="chat-item renaming">
          <RenameField name={c.title} className="chat-rename" onDone={async (title) => {
            setRenamingChat(null);
            if (title.trim() && title.trim() !== c.title) await api().chatRename(g.folder, c.id, title.trim());
            onRefresh?.();
          }} />
        </li>
      );
    }
    const busy = (active && running) || runningChats.some((r) => r.id === c.id);
    return (
      <li key={c.id} className={`chat-item${active ? ' active' : ''}${c.placeholder ? ' placeholder' : ''}`} aria-current={active ? 'true' : undefined}
        title={c.placeholder ? 'Neuer Chat' : `${c.title}\n${c.count} ${c.count === 1 ? 'Auftrag' : 'Aufträge'} · ${formatTime(c.updated)} (${shortTime(c.updated)})\nRechtsklick: Menü`}
        onClick={() => { if (!active) onOpenChat(g.folder, c.id); }}
        onContextMenu={(e) => { if (!c.placeholder) openMenu(e, g.folder, c); else e.preventDefault(); }}>
        {busy ? <span className="spin small" title="Arbeitet" aria-hidden="true" /> : null}
        {swatch ? <span className="swatch" style={{ background: g.color }} title={g.name} /> : null}
        {c.pinned && !swatch ? <Icon name="pin" size={12} className="cpin" title="Angeheftet" /> : null}
        <span className="ctitle">{c.title}</span>
        {modern && !c.placeholder ? <span className="stime">{sideTime(c.updated)}</span> : null}
        {!c.placeholder ? (
          <button type="button" className="icon-btn cmenu-btn" aria-label={`Menü für ${c.title}`} aria-haspopup="menu" title={busy ? 'Stoppen, Umbenennen, Anheften, Löschen' : 'Umbenennen, Anheften, Löschen'}
            onClick={(e) => openMenu(e, g.folder, c)}><Icon name="more" size={14} /></button>
        ) : null}
      </li>
    );
  };
  // Die Bereiche der Leiste als Blöcke: Die neue Seitenleiste (E124) ordnet sie anders an als die gewohnte
  const pinnedShut = shut.has('pinned');
  const pinnedBlock = pinnedRows.length ? (
    <section key="pinned" className={`chat-group pinned${pinnedShut ? ' collapsed' : ''}`} aria-label="Angeheftet">
      <div className="side-label">
        <button type="button" className="label-toggle" onClick={() => setShut((s) => toggled(s, 'pinned'))} aria-expanded={!pinnedShut}>
          <span>Angeheftet</span>
          <span className="side-count">{pinnedRows.length}</span>
          <Icon name={pinnedShut ? 'chevRight' : 'chevDown'} size={13} className="chev" />
        </button>
      </div>
      {!pinnedShut ? <ul className="chat-items">{pinnedRows.map(({ g, c }) => chatRow(g, c, { swatch: !g.free }))}</ul> : null}
    </section>
  ) : null;
  const freeBlock = freeGroup ? (() => {
    const all = listOf(freeGroup);
    const isCollapsed = !q && collapsed.has(freeGroup.folder);
    if (q && !all.length) return null;
    // Der sichtbare Chat bleibt in der Liste, auch wenn er weiter unten stünde
    const shown = q || allFree ? all : all.filter((c, i) => i < FREE_SHOWN || c.id === chatId);
    // Neue Seitenleiste: unter Heute, Gestern, Diese Woche und Älter
    const rows = modern && !q
      ? dayGroups(shown).flatMap(({ label, chats }) => [<li key={`tag-${label}`} className="day-label">{label}</li>, ...chats.map((c) => chatRow(freeGroup, c))])
      : shown.map((c) => chatRow(freeGroup, c));
    return (
      <section key="free" className={`chat-group free${freeGroup.current ? ' current' : ''}${isCollapsed ? ' collapsed' : ''}`} data-folder={freeGroup.folder}>
        <div className="side-label">
          <button type="button" className="label-toggle" onClick={() => toggle(freeGroup.folder)} aria-expanded={!isCollapsed} title="Chats ohne Projekt: nur Gespräch, Web und Bilder">
            <span>Chats</span>
            {modern ? <span className="side-count">{all.filter((c) => !c.placeholder).length}</span> : null}
            {!freeGroup.current && busyIn(freeGroup) ? <span className="spin small" title="Arbeitet im Hintergrund" /> : null}
            <Icon name={isCollapsed ? 'chevRight' : 'chevDown'} size={13} className="chev" />
          </button>
          <button type="button" id="free-new" className="icon-btn" title="Neuer Chat ohne Projekt" aria-label="Neuer Chat ohne Projekt" onClick={() => onNewInProject(freeGroup.folder)}><Icon name="plus" size={15} /></button>
        </div>
        {!isCollapsed ? (
          <ul className="chat-items">
            {shown.length ? rows : <li className="chat-empty">Noch keine Chats ohne Projekt</li>}
            {!q && all.length > shown.length ? (
              <li className="chat-more"><button type="button" className="link" onClick={() => setAllFree(true)}>Alle {all.length} zeigen</button></li>
            ) : !q && allFree && all.length > FREE_SHOWN ? (
              <li className="chat-more"><button type="button" className="link" onClick={() => setAllFree(false)}>Weniger zeigen</button></li>
            ) : null}
          </ul>
        ) : null}
      </section>
    );
  })() : null;
  const teamsBlock = !codeView ? (
    <section key="teams" className="chat-group teams" aria-label="Kanäle">
      <div className="side-label">
        <span>Kanäle</span>
        <button type="button" id="team-new" className="icon-btn" title="Kanal erstellen: zusammen chatten und an einem Dokument arbeiten" aria-label="Kanal erstellen" onClick={onNewTeam}><Icon name="plus" size={15} /></button>
      </div>
      <ul className="chat-items">
        {shownTeams.map((t) => {
          // Chats im Ordner des Kanals (z. B. «Kanal: …» mit der Arbeit von ASK) unter dem offenen Kanal (E111)
          const g = t.folder ? groups.find((x) => !x.free && !x.shared && String(x.folder).toLowerCase() === String(t.folder).toLowerCase()) : null;
          const chats = g && (g.current || activeTeam === t.id) ? chatsOf(ofView(g)) : [];
          return [
            <li key={t.id} className={`chat-item team-item${activeTeam === t.id ? ' active' : ''}`} aria-current={activeTeam === t.id ? 'true' : undefined} data-team={t.id}
              title={`${t.name}\nKanal mit gemeinsamem Dokument · Rechtsklick: Menü`} onClick={() => onOpenTeam?.(t.id)}
              onContextMenu={(e) => { e.preventDefault(); setTeamMenu({ team: t, x: e.clientX, y: e.clientY }); }}>
              <Icon name="user" size={13} className="team-ic" />
              <span className="ctitle">{t.name}</span>
              {t.unread && activeTeam !== t.id ? <span className="team-unread" aria-label={`${t.unread} neu`}>{t.unread > 99 ? '99+' : t.unread}</span> : null}
            </li>,
            ...chats.filter((c) => !c.placeholder).map((c) => chatRow(g, c)),
          ];
        })}
        {/* Neue Seitenleiste: eine Zeile zum Anlegen statt eines Absatzes */}
        {!shownTeams.length && !q ? (modern
          ? <li className="side-add-row"><button type="button" id="team-new-row" className="side-add" onClick={onNewTeam}><Icon name="plus" size={14} /> Kanal erstellen</button></li>
          : <li className="chat-empty">Noch keine Kanäle. Mit + einen erstellen und Leute einladen.</li>) : null}
      </ul>
    </section>
  ) : null;
  // Geteilte Ordner von ASK (E118), nur im normalen ASK
  // Eigene Chats in geteilten Ordnern (E125) stehen dort, mit der neuen Seitenleiste öffnet der Name die Übersicht
  const sharedBlock = !codeView ? <SharedSection key="shared" folders={shared} activeChat={activeShared} query={query} onOpen={onOpenShared} onChanged={onSharedChanged} notice={notice}
    modern={modern} local={groups.filter((g) => g.shared)} me={state.ask?.user || ''} chatId={chatId} chatActive={!activeTeam && !activeShared && !activeSharedFolder}
    activeFolder={activeSharedFolder} onOpenFolder={onOpenSharedFolder} onOpenLocal={onOpenChat} /> : null;
  const projectsShut = modern && !q && shut.has('projects');
  const projectsBlock = (
    <div key="projects" className={`projects-block${projectsShut ? ' collapsed' : ''}`}>
      <div className="side-label">
        {modern ? (
          <button type="button" className="label-toggle" onClick={() => setShut((s) => toggled(s, 'projects'))} aria-expanded={!projectsShut}>
            <span>Projekte</span>
            <span className="side-count">{projectGroups.length}</span>
            <Icon name={projectsShut ? 'chevRight' : 'chevDown'} size={13} className="chev" />
          </button>
        ) : <span>Projekte</span>}
        <button type="button" className="icon-btn" title="Neues Projekt" aria-label="Neues Projekt" onClick={onNewProject}><Icon name="plus" size={15} /></button>
      </div>
      {!projectsShut ? <div className="projects-list">
        {projectGroups.map((g) => {
          const chats = listOf(g);
          if (q && !chats.length) return null;
          const isCollapsed = projectCollapsed(g);
          return (
            <section key={g.folder} className={`chat-group project${g.current ? ' current' : ''}${isCollapsed ? ' collapsed' : ''}${g.missing ? ' missing' : ''}`} data-folder={g.folder}
              style={modern ? { '--pc': g.color || 'var(--dim)' } : undefined}>
              <div className="group-head" title={g.missing ? `${g.folder} (nicht gefunden)` : g.folder}
                onContextMenu={(e) => { e.preventDefault(); onProjectMenu(g.folder); }}>
                <button type="button" className="group-toggle" onClick={() => toggleProject(g)} aria-expanded={!isCollapsed}>
                  <span className="swatch" style={{ background: g.color }} />
                  {renaming === g.folder ? null : <span className="gname">{g.name}</span>}
                  {modern && renaming !== g.folder ? <span className="pcount" title="Chats in diesem Projekt (ohne Archiv)">{g.chats.filter((c) => !c.archived).length}</span> : null}
                  {!g.current && busyIn(g) ? <span className="spin small" title="Arbeitet im Hintergrund" /> : null}
                  <Icon name={isCollapsed ? 'chevRight' : 'chevDown'} size={14} className="chev" />
                </button>
                {renaming === g.folder ? <RenameField name={g.name} onDone={(name) => onRenameDone(g.folder, name)} /> : null}
                <span className="group-actions">
                  {!g.missing ? (
                    <button type="button" className="icon-btn gnew" title={`Neuer Chat in ${g.name}`} aria-label={`Neuer Chat in ${g.name}`}
                      onClick={() => onNewInProject(g.folder)}><Icon name="plus" size={14} /></button>
                  ) : null}
                  <button type="button" className="icon-btn" title="Mehr" aria-label={`Menü für ${g.name}`} onClick={() => onProjectMenu(g.folder)}><Icon name="more" size={14} /></button>
                </span>
              </div>
              {!isCollapsed ? (
                <ul className="chat-items">
                  {g.missing ? <li className="chat-empty">Ordner nicht gefunden</li>
                    : chats.length ? chats.map((c) => chatRow(g, c)) : <li className="chat-empty">Noch keine Chats</li>}
                  {archivedOf(g).length ? (
                    <li className="chat-archive">
                      <button type="button" className="link archive-toggle" aria-expanded={archiveOpen.has(g.folder)} onClick={() => toggleArchive(g.folder)}>
                        <Icon name={archiveOpen.has(g.folder) ? 'chevDown' : 'chevRight'} size={12} /> Archiv ({archivedOf(g).length})
                      </button>
                      {archiveOpen.has(g.folder) ? <ul className="chat-items archived">{archivedOf(g).map((c) => chatRow(g, c))}</ul> : null}
                    </li>
                  ) : null}
                </ul>
              ) : null}
            </section>
          );
        })}
      </div> : null}
      {!projectGroups.length && !q ? (
        <div className="chat-empty projects-empty">Noch keine Projekte. In einem Projekt arbeitet ASK mit den Dateien eines Ordners.{' '}
          <button type="button" className="link" onClick={onNewProject}>Projekt anlegen</button></div>
      ) : null}
    </div>
  );
  return (
    <aside id="chatbar" className={`chatbar${modern ? ' modern' : ''}`}>
      <button id="new-btn" type="button" className="new-chat" onClick={onNewChat} disabled={!state.folder}
        title={state.free ? 'Neuer Chat ohne Projekt (/neu, Ctrl+N)' : 'Neuer Chat im aktuellen Projekt (/neu, Ctrl+N)'}>
        <Icon name="pen" size={15} /> Neuer Chat
        {modern ? <kbd className="side-kbd">Ctrl N</kbd> : null}
      </button>
      <label className="search">
        <Icon name="search" size={15} />
        <input id="chat-search" type="search" placeholder="Chats durchsuchen" spellCheck={false} value={query}
          onChange={(e) => setQuery(e.target.value)} onKeyDown={(e) => { if (e.key === 'Escape') setQuery(''); }} />
      </label>
      <div id="chat-groups" className="chat-groups">
        {modern ? [pinnedBlock, freeBlock, projectsBlock, teamsBlock, sharedBlock] : [freeBlock, teamsBlock, sharedBlock, projectsBlock]}
        {hits.query && hits.query === query.trim() && hits.list.length ? (
          <section className="chat-group content-hits">
            <div className="group-head"><span className="group-toggle"><span className="gname">Im Inhalt gefunden</span></span></div>
            <ul className="chat-items">
              {hits.list.map((h) => (
                <li key={`${h.folder}-${h.id}`} className="chat-item hit" title={`${h.title}\n${h.name}`} onClick={() => onOpenChat(h.folder, h.id)}>
                  <div className="hit-top"><span className="ctitle">{h.title}</span><span className="hit-folder">{h.name}</span></div>
                  {h.snippets?.[0] ? <div className="hit-snippet">{h.snippets[0]}</div> : null}
                </li>
              ))}
            </ul>
          </section>
        ) : null}
        {q && !groups.some((g) => chatsOf(g).length) && !(hits.query === query.trim() && hits.list.length)
          ? <div className="chat-empty">Keine Treffer</div> : null}
      </div>
      {menu ? <PopMenu x={menu.x} y={menu.y} label="Chat" onClose={closeMenu} items={[
        // Chat, der im Hintergrund arbeitet (parallele Chats): von hier aus anhalten
        runningChats.some((r) => r.id === menu.chat.id) ? { label: 'Stoppen', run: () => api().chatStopChat(menu.folder, menu.chat.id) } : null,
        { label: 'Umbenennen', run: () => setRenamingChat({ folder: menu.folder, id: menu.chat.id }) },
        { label: menu.chat.pinned ? 'Nicht mehr anheften' : 'Anheften', run: async () => { await api().chatPin(menu.folder, menu.chat.id, !menu.chat.pinned); onRefresh?.(); } },
        { label: menu.chat.archived ? 'Aus dem Archiv holen' : 'Archivieren', run: async () => { await api().chatArchive(menu.folder, menu.chat.id, !menu.chat.archived); onRefresh?.(); } },
        // In ein anderes Projekt oder zu den Chats ohne Projekt (E78); nicht, solange der Chat arbeitet
        moveTargets(menu.folder).length ? { label: 'Verschieben nach', enabled: !isBusy(menu.chat.id), submenu: moveTargets(menu.folder).map((g) => ({
          label: g.free ? 'Chats (ohne Projekt)' : g.name, swatch: g.free ? undefined : g.color, run: () => moveChat(menu.folder, menu.chat.id, g.folder) })) } : null,
        { label: 'Exportieren …', run: () => exportChat(menu.folder, menu.chat.id) },
        { separator: true },
        { label: 'Löschen', danger: true, run: () => onDeleteChat(menu.folder, menu.chat.id, menu.chat.title) },
      ]} /> : null}
      {teamMenu ? <PopMenu x={teamMenu.x} y={teamMenu.y} label="Kanal" onClose={() => setTeamMenu(null)} items={[
        { label: 'Öffnen', run: () => onOpenTeam?.(teamMenu.team.id) },
        { separator: true },
        // Open WebUI lässt nur löschen, wer den Kanal erstellt hat (und Admins, die im Browser)
        teamMenu.team.mine ? { label: 'Kanal löschen …', danger: true, run: () => onDeleteTeam?.(teamMenu.team) }
          : { label: 'Löschen darf nur, wer ihn erstellt hat', enabled: false },
      ]} /> : null}
      <div className="side-foot">
        {/* Nur solange das Update noch nicht geladen wird; danach zeigt die Update-Karte den Stand */}
        {update && update.state === 'verfügbar' ? (
          <button type="button" id="update-pill" className="update-chip" onClick={onUpdate}
            title={update.portable ? `ASK ${update.version} ist da (du hast ${update.current}). Klicken für den Download.` : `ASK ${update.version} ist da (du hast ${update.current}).`}>
            <Icon name="down" size={14} />
            <span id="update-text">{`Update ${update.version}${/-/.test(update.version) ? ' (Beta)' : ''}`}</span>
          </button>
        ) : null}
        {/* Terminal und Python nur, wenn etwas nicht stimmt; sonst ruhig */}
        {!termOk || state.python ? (
          <div className="side-status">
            {!termOk ? (
              <button type="button" id="terminal-pill" className={`dot-btn ${term.state === 'fehler' ? 'bad' : 'warn'}`}
                onClick={() => onStatus('terminal')} title={term.error || 'Terminal'}>
                {term.state === 'startet' ? (term.detail || 'Terminal startet') : term.state === 'fehler' ? 'Terminal: Fehler' : 'Terminal gestoppt'}
              </button>
            ) : null}
            {/* Python wird nach einer neuen Fassung einmal entpackt (E68); nur Befehle mit Python warten darauf */}
            {state.python ? (
              <span id="python-pill" className="dot-btn warn" title="Einmalig nach einem Update. Befehle mit Python warten, bis es fertig ist.">
                {`Python wird eingerichtet … ${state.python.percent || 0} %`}
              </span>
            ) : null}
          </div>
        ) : null}
        {/* Das ganze Profil ist ein Knopf und öffnet ein Menü (ENTSCHEIDE E73) */}
        <button type="button" id="account-btn" className={`account${profile ? ' open' : ''}`} aria-haspopup="menu" aria-expanded={!!profile}
          title={ask.message || (askOk ? `Angemeldet bei ${state.askUrl}` : 'Konto und Einstellungen')}
          onClick={(e) => { const r = e.currentTarget.getBoundingClientRect(); setProfile(profile ? null : { x: r.left, y: r.top - 6, w: r.width }); }}>
          <span className="avatar" aria-hidden="true">{initials(ask.user)}</span>
          <span className="who">
            <span className="ell name">{ask.user || 'ASK'}</span>
            <span id="ask-pill" className={`status-text ${askOk ? 'ok' : ask.state === 'fehler' ? 'bad' : 'warn'}`}>
              {askOk ? 'Verbunden' : ask.state === 'fehler' ? 'ASK: Fehler' : 'Nicht angemeldet'}
            </span>
          </span>
          <Icon name="chevUpDown" size={14} className="account-chev" />
        </button>
        {profile ? <PopMenu x={profile.x} y={profile.y} above label="Konto" className="profile-menu" onClose={() => setProfile(null)} items={profileItems()} /> : null}
      </div>
    </aside>
  );
}

function initials(name) {
  const parts = String(name || '').trim().split(/\s+/).filter(Boolean);
  if (!parts.length) return 'A';
  return (parts[0][0] + (parts[1]?.[0] || '')).toUpperCase();
}

export function RenameField({ name, onDone: done, className = 'rename' }) {
  const [value, setValue] = useState(name);
  const finished = useRef(false);
  const onDone = (v) => { if (finished.current) return; finished.current = true; done(v); };
  return (
    <input className={className} value={value} autoFocus maxLength={200} onChange={(e) => setValue(e.target.value)} aria-label="Neuer Name"
      onFocus={(e) => e.target.select()} onBlur={() => onDone(value)}
      onKeyDown={(e) => { e.stopPropagation(); if (e.key === 'Enter') onDone(value); if (e.key === 'Escape') onDone(name); }} />
  );
}
