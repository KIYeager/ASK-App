// Neue Version setzen (ENTSCHEIDE E130):  npm run neue-version -- 0.6.0 "Was ist neu"
// Setzt die Version in package.json und package-lock.json (tauri.conf.json liest sie von dort) und schreibt den Text
// für «Neu in ASK» nach resources/neu.json. Committen, bauen (npm run dist) und ins Unternehmensportal stellen
// macht man danach selbst (README, «Neue Version bauen und verteilen»).
const fs = require('node:fs');
const path = require('node:path');

const VERSION = /^\d+\.\d+\.\d+$/;

// Vergleich für 1.2.3; eine alte Beta (1.2.3-beta.4) zählt vor 1.2.3
function compare(a, b) {
  const parse = (v) => {
    const [main, pre] = String(v).split('-beta.');
    return [...main.split('.').map(Number), pre === undefined ? Infinity : Number(pre)];
  };
  const pa = parse(a);
  const pb = parse(b);
  for (let i = 0; i < pa.length; i++) if (pa[i] !== pb[i]) return pa[i] < pb[i] ? -1 : 1;
  return 0;
}

function readJson(file) {
  return JSON.parse(fs.readFileSync(file, 'utf8'));
}

function writeJson(file, data) {
  fs.writeFileSync(file, `${JSON.stringify(data, null, 2)}\n`);
}

// Prüft und schreibt; gibt { error } oder { version, previous } zurück
function setVersion(repo, version, text = '') {
  if (!VERSION.test(version)) return { error: `Version in der Form 0.6.0 angeben, nicht «${version}».` };
  const pkgFile = path.join(repo, 'package.json');
  const previous = readJson(pkgFile).version;
  if (compare(version, previous) <= 0) return { error: `${version} ist nicht grösser als die jetzige Version ${previous}.` };
  for (const name of ['package.json', 'package-lock.json']) {
    const file = path.join(repo, name);
    if (!fs.existsSync(file)) continue;
    const data = readJson(file);
    data.version = version;
    if (data.packages?.['']) data.packages[''].version = version;
    writeJson(file, data);
  }
  writeJson(path.join(repo, 'resources', 'neu.json'), { version, text: String(text).trim() });
  return { version, previous };
}

function main() {
  const [version, ...words] = process.argv.slice(2);
  if (!version) {
    console.error('Aufruf: npm run neue-version -- 0.6.0 "Was ist neu (für «Neu in ASK»)"');
    process.exit(1);
  }
  const res = setVersion(path.join(__dirname, '..'), version, words.join(' '));
  if (res.error) {
    console.error(res.error);
    process.exit(1);
  }
  console.log(`Version ${res.previous} → ${res.version}. Geändert: package.json, package-lock.json, resources/neu.json.`);
  if (!words.join(' ').trim()) console.log('Ohne Text zeigt «Neu in ASK» nur «ASK ist jetzt auf Version …».');
  console.log('Weiter: committen, unter Windows «npm run dist» und den Installer ins Unternehmensportal stellen.');
}

if (require.main === module) main();

module.exports = { VERSION, compare, setVersion };
