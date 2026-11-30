// Schnittstelle zwischen der eigenen Oberfläche und dem Hauptprozess (Tauri, src-tauri). Ersetzt den
// Preload von Electron (früher src/preload/shell.js): dieselben Funktionen unter window.ask, darum ändert sich in
// der Oberfläche nichts. Aufrufe gehen über den Befehl «ipc» an src-tauri/src/ipc.rs, Ereignisse kommen als
// Tauri-Ereignisse mit demselben Namen wie früher die Kanäle von Electron.
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

// Binärdaten (Anhänge, importierte Dateien) gehen als Base64, sonst würde JSON aus jedem Uint8Array ein Objekt
// mit einem Feld pro Byte machen. Der Hauptprozess erkennt { $b64 } wieder.
function toBase64(bytes) {
  let bin = '';
  const CHUNK = 0x8000;
  for (let i = 0; i < bytes.length; i += CHUNK) bin += String.fromCharCode.apply(null, bytes.subarray(i, i + CHUNK));
  return btoa(bin);
}
function pack(value) {
  if (value instanceof Uint8Array) return { $b64: toBase64(value) };
  if (value instanceof ArrayBuffer) return { $b64: toBase64(new Uint8Array(value)) };
  if (Array.isArray(value)) return value.map(pack);
  if (value && typeof value === 'object') return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, pack(v)]));
  return value === undefined ? null : value;
}

// Wie ipcRenderer.invoke: Fehler des Hauptprozesses kommen als abgelehntes Promise
const call = (channel, ...args) => invoke('ipc', { channel, args: pack(args) });
// Wie ipcRenderer.send: ohne Antwort (Grösse und Sichtbarkeit der Webansichten)
const fire = (channel, ...args) => { invoke('ipc', { channel, args: pack(args) }).catch(() => {}); };

// Wie ipcRenderer.on: gibt eine Funktion zum Abmelden zurück
const on = (channel) => (callback) => {
  let stop = null;
  let cancelled = false;
  listen(channel, (event) => callback(event.payload)).then((unlisten) => {
    if (cancelled) unlisten(); else stop = unlisten;
  });
  return () => { cancelled = true; if (stop) stop(); };
};

export function install() {
  // Eigene Protokolle: unter Windows (WebView2) http://<name>.localhost/, sonst <name>://
  window.__ASK_FILE_BASE__ = /Windows/i.test(navigator.userAgent) ? 'http://askfile.localhost/datei/' : 'askfile://datei/';
  window.ask = {
  getState: () => call('state:get'),
  onState: on('state'),
  onFiles: on('files'),
  onNotice: on('app:notice'),
  onMenuChooseFolder: on('menu:choose-folder'),
  onMenuNewFolder: on('menu:new-folder'),
  onMenuGithub: on('menu:github'),
  onFolderError: on('folder:error'),
  chooseFolder: () => call('folder:choose'),
  newFolder: (name) => call('folder:new', name),
  projectMenu: (folder) => call('project:menu', folder),
  projectUpdate: (folder, patch) => call('project:update', folder, patch),
  onProjectRename: on('project:rename'),
  onGroupsChanged: on('chat:groups-changed'),
  setSettings: (values) => call('settings:set', values),
  listDir: (rel) => call('workspace:list', rel),
  findFiles: (query) => call('workspace:find', query),
  importFiles: (rel, files) => call('workspace:import', rel, files),
  openFolder: (folder) => call('folder:open', folder),
  forgetFolder: (folder) => call('folder:forget', folder),
  folderMenu: () => call('folder:menu'),
  showFolder: () => call('folder:show'),
  restartTerminal: () => call('terminal:restart'),
  terminalLogs: () => call('terminal:logs'),
  acceptWarning: () => call('warning:accept'),
  setAskUrl: (url) => call('ask:set-url', url),
  connectAsk: () => call('ask:connect'),
  logout: () => call('ask:logout'),
  askLoginWindow: () => call('ask:login-window'),
  askOpenBrowser: () => call('ask:open-browser'),
  askUseToken: (token) => call('ask:use-token', token),
  models: () => call('ask:models'),
  setModel: (id) => call('model:set', id),
  setWebSearch: (on) => call('web:set', on),
  setChatMemory: (on) => call('memory:set', on),
  setInteractiveUi: (on) => call('ui:set', on),
  setAskTools: (on) => call('asktools:set', on),
  refreshAskTools: () => call('asktools:refresh'),
  setChatAskTool: (id, on) => call('asktools:chat', id, on),
  uiPut: (html) => call('ui:put', html),
  setThinking: (level) => call('thinking:set', level),
  chatSend: (text, files = [], kept = [], options = {}) => call('chat:send', text, files, kept, options),
  chatLearn: (on) => call('chat:learn', on),
  chatReview: (focus) => call('chat:review', focus),
  chatBtw: (question) => call('chat:btw', question),
  chatRewind: (time = null) => call('chat:rewind', time),
  chatSteer: (text) => call('chat:steer', text),
  chatLoop: (every, text) => call('chat:loop', every, text),
  chatLoopStop: () => call('chat:loop-stop'),
  scheduleList: () => call('schedule:list'),
  scheduleSave: (task) => call('schedule:save', task),
  scheduleRemove: (id) => call('schedule:remove', id),
  scheduleRun: (id) => call('schedule:run', id),
  onSchedule: on('schedule:changed'),
  chatRename: (folder, id, title) => call('chat:rename', folder, id, title),
  chatPin: (folder, id, on) => call('chat:pin', folder, id, on),
  chatArchive: (folder, id, on) => call('chat:archive', folder, id, on),
  trashList: () => call('trash:list'),
  trashRestore: (key) => call('trash:restore', key),
  trashRemove: (key) => call('trash:remove', key),
  chatSearch: (query) => call('chat:search', query),
  whatsNewSeen: () => call('whatsnew:seen'),
  setPrefs: (values) => call('prefs:set', values),
  usageGet: (withAsk = true) => call('usage:get', withAsk),
  chatUndo: (snapshot) => call('chat:undo', snapshot),
  chatRedo: (id) => call('chat:redo', id),
  chatStop: () => call('chat:stop'),
  chatStopChat: (folder, id) => call('chat:stop-chat', folder, id),
  chatApprove: (id, answer) => call('chat:approve', id, answer),
  chatAnswer: (id, text) => call('chat:answer', id, text),
  chatGoal: (text) => call('chat:goal', text),
  chatCompact: () => call('chat:compact'),
  chatMove: (from, id, to) => call('chat:move', from, id, to),
  chatExport: (folder, id) => call('chat:export', folder, id),
  githubStatus: () => call('github:status'),
  githubConnect: (token) => call('github:connect', token),
  githubDisconnect: () => call('github:disconnect'),
  githubUntrust: (repo) => call('github:untrust', repo),
  githubBranches: () => call('github:branches'),
  githubPulls: () => call('github:pulls'),
  githubPull: () => call('github:pull'),
  githubClone: (repo) => call('github:clone', repo),
  githubPush: (message, overwrite = false) => call('github:push', message, overwrite),
  githubCreate: (name, privat = true) => call('github:create', name, privat),
  githubSwitch: (branch) => call('github:switch', branch),
  githubBranchCreate: (branch) => call('github:branch-create', branch),
  githubPrCreate: (title, body) => call('github:pr-create', title, body),
  chatNew: (folder) => call('chat:new', folder),
  chatGroups: () => call('chat:groups'),
  chatOpen: (folder, id) => call('chat:open', folder, id),
  chatDelete: (folder, id, title) => call('chat:delete', folder, id, title),
  chatTranscript: () => call('chat:transcript'),
  onChatEvent: on('chat:event'),
  onChatChanged: on('chat:changed'),
  reloadAsk: () => call('ask:reload'),
  setSidebar: (open) => call('ui:sidebar', open),
  setChatbar: (open) => call('ui:chatbar', open),
  setAskBounds: (rect) => fire('ui:ask-bounds', rect),
  setAskVisible: (visible) => fire('ui:ask-visible', visible),
  setBrowserBounds: (rect) => fire('ui:browser-bounds', rect),
  setBrowserVisible: (visible) => fire('ui:browser-visible', visible),
  servers: () => call('servers:list'),
  onServers: on('servers'),
  serverStart: (command, name) => call('servers:start', command, name),
  serverStop: (id) => call('servers:stop', id),
  serverRemove: (id) => call('servers:remove', id),
  serverOutput: (id) => call('servers:output', id),
  browserShow: () => call('browser:show'),
  browserGo: (text) => call('browser:go', text),
  browserBack: () => call('browser:back'),
  browserForward: () => call('browser:forward'),
  browserClear: () => call('browser:clear'),
  onBrowserState: on('browser:state'),
  onBrowserNotice: on('browser:notice'),
  browserReload: () => call('browser:reload'),
  browserClose: () => call('browser:close'),
  copy: (text) => call('clipboard:write', text),
  openLink: (url) => call('link:open', url),
  files: () => call('workspace:files'),
  preview: (rel) => call('file:preview', rel),
  fileData: (rel) => call('file:data', rel),
  openFile: (rel) => call('file:open', rel),
  toPdf: (rel, preview) => call('file:pdf', rel, !!preview),
  showFile: (rel) => call('file:show', rel),
  renameFile: (rel, name) => call('file:rename', rel, name),
  deleteFile: (rel) => call('file:delete', rel),
  makeFolder: (rel, name) => call('file:mkdir', rel, name),
  downloadFile: (rel) => call('file:download', rel),
  chatFileDiff: (snapshot, rel) => call('chat:file-diff', snapshot, rel),
  chatRevertFile: (snapshot, rel) => call('chat:revert-file', snapshot, rel),
  updateAction: () => call('update:action'),
  onUiAsk: on('ui:ask'),
  onUiMenu: on('ui:menu'),
  uiAnswer: (id, value) => call('ui:answer', id, value),
  updateLater: () => call('update:later'),
  setBetaUpdates: (on, tell) => call('update:beta', on, tell),
  // Gedächtnis und eigene Skills (src/main/knowledge.js)
  memoryList: () => call('memory:list'),
  memoryAdd: (item) => call('memory:add', item),
  memoryUpdate: (id, patch) => call('memory:update', id, patch),
  memoryRemove: (id) => call('memory:remove', id),
  memoryClear: () => call('memory:clear'),
  memoryImportRead: (text) => call('memory:import-read', text),
  memoryImportSave: (items) => call('memory:import-save', items),
  setMemoryEnabled: (on) => call('memory:enable', on),
  onMemoryChanged: on('memory:changed'),
  skillsList: () => call('skills:list'),
  skillsGet: (name, source = '') => call('skills:get', name, source),
  skillsEnable: (name, on) => call('skills:enable', name, on),
  skillsSave: (skill, previous) => call('skills:save', skill, previous),
  skillsRemove: (name) => call('skills:remove', name),
  skillsExport: (name) => call('skills:export', name),
  skillsImport: () => call('skills:import'),
  // ASK Docs (ENTSCHEIDE E81): immer im sichtbaren Projekt
  docsList: () => call('docs:list'),
  docsRead: (path) => call('docs:read', path),
  docsSave: (path, content, base) => call('docs:save', path, content, base || ''),
  docsCreate: (title, content) => call('docs:create', title, content || ''),
  docsDelete: (path) => call('docs:delete', path),
  docsOpen: (path) => call('docs:open', path || ''),
  docsComments: (path) => call('docs:comments', path),
  docsCommentAdd: (path, quote, text, color) => call('docs:comment-add', path, quote, text, color || ''),
  docsCommentReply: (path, id, text) => call('docs:comment-reply', path, id, text),
  docsCommentDone: (path, id, done) => call('docs:comment-done', path, id, done),
  docsCommentDelete: (path, id) => call('docs:comment-delete', path, id),
  docsExport: (path, format) => call('docs:export', path, format),
  docsShare: (path) => call('docs:share', path),
  docsJoin: () => call('docs:join'),
  docsUnshare: (path) => call('docs:unshare', path),
  docsShareInfo: (path) => call('docs:share-info', path),
  docsShowFolder: (path) => call('docs:show-folder', path),
  docsMsStatus: () => call('docs:ms-status'),
  docsMsLogin: () => call('docs:ms-login'),
  docsMsLogout: () => call('docs:ms-logout'),
  docsShareLink: (path) => call('docs:share-link', path),
  docsJoinLink: (link) => call('docs:join-link', link),
  onDocsSync: on('docs:sync'),
  // Mods und Kataloge (ENTSCHEIDE E71, E72)
  modsList: () => call('mods:list'),
  modsGet: (id) => call('mods:get', id),
  modsActive: () => call('mods:active'),
  modsEnable: (id, on) => call('mods:enable', id, on),
  modsOffAll: () => call('mods:off-all'),
  modsRemove: (id) => call('mods:remove', id),
  modsImport: () => call('mods:import'),
  modsFolder: () => call('mods:folder'),
  modsGuide: (action) => call('mods:guide', action || ''),
  onModsChanged: on('mods:changed'),
  catalogSources: (list) => call('catalog:sources', list === undefined ? null : list),
  catalogList: (repo) => call('catalog:list', repo),
  catalogInstall: (repo, kind, path) => call('catalog:install', repo, kind, path),
  catalogLink: (url) => call('catalog:link', url),
  // Fenster ohne Rahmen von Windows (E73)
  winMinimize: () => call('win:minimize'),
  winMaximize: () => call('win:maximize'),
  winClose: () => call('win:close'),
  winDrag: () => fire('win:drag'),
  winState: () => call('win:state'),
  onWinState: on('win:state'),
};
}
