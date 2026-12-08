// Tests für die Build- und Release-Skripte (node --test tests/). Die Tests der App selbst sind nach Rust
// portiert (src-tauri/core, cargo test).
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { compare, VERSION, setVersion } = require('../scripts/version');
const { pythonId, countEntries } = require('../scripts/pack-python');

test('Versionen für npm run neue-version', () => {
  assert.ok(VERSION.test('0.2.0') && VERSION.test('1.10.3'));
  assert.ok(!VERSION.test('v0.2.0') && !VERSION.test('0.2') && !VERSION.test('0.3.0-beta.1'));
  assert.strictEqual(compare('0.2.0', '0.1.9'), 1);
  assert.strictEqual(compare('0.5.1', '0.5.1-beta.17'), 1); // alte Betas zählen vor der Vollversion
  assert.strictEqual(compare('0.10.0', '0.9.9'), 1);
  assert.strictEqual(compare('0.1.0', '0.1.0'), 0);
});

test('npm run neue-version setzt Version und «Neu in ASK»', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'ask-version-'));
  fs.mkdirSync(path.join(dir, 'resources'));
  fs.writeFileSync(path.join(dir, 'package.json'), JSON.stringify({ name: 'ask-desktop', version: '0.5.1' }));
  fs.writeFileSync(path.join(dir, 'package-lock.json'), JSON.stringify({ name: 'ask-desktop', version: '0.5.1', packages: { '': { version: '0.5.1' } } }));
  const read = (f) => JSON.parse(fs.readFileSync(path.join(dir, f), 'utf8'));
  assert.match(setVersion(dir, '0.5.1').error, /nicht grösser/);
  assert.match(setVersion(dir, '0.5.0').error, /nicht grösser/);
  assert.match(setVersion(dir, 'v0.6').error, /Form/);
  assert.match(setVersion(dir, '0.6.0-beta.1').error, /Form/);
  assert.strictEqual(read('package.json').version, '0.5.1', 'bei Fehlern bleibt alles');
  assert.ok(!fs.existsSync(path.join(dir, 'resources', 'neu.json')));
  assert.deepStrictEqual(setVersion(dir, '0.5.2', '  Test  '), { version: '0.5.2', previous: '0.5.1' });
  assert.strictEqual(read('package.json').version, '0.5.2');
  assert.strictEqual(read('package-lock.json').version, '0.5.2');
  assert.strictEqual(read('package-lock.json').packages[''].version, '0.5.2');
  assert.deepStrictEqual(read('resources/neu.json'), { version: '0.5.2', text: 'Test' });
});

test('resources/neu.json passt zur Version in package.json', () => {
  const root = path.join(__dirname, '..');
  const neu = JSON.parse(fs.readFileSync(path.join(root, 'resources', 'neu.json'), 'utf8'));
  assert.strictEqual(neu.version, require('../package.json').version, 'npm run neue-version vergessen?');
  assert.ok(neu.text.trim());
});

test('Dateiversion der einzelnen EXE: immer vier Zahlen, auch bei Betas', () => {
  const { viVersion } = require('../scripts/build-portable');
  assert.strictEqual(viVersion('0.2.3'), '0.2.3.0');
  assert.strictEqual(viVersion('0.2.3-beta.1'), '0.2.3.1');
  assert.strictEqual(viVersion('1.10.0-beta.12'), '1.10.0.12');
  assert.throws(() => viVersion('v1'), /Form/);
});

test('Fassung hängt nur von Build-Skript und requirements.txt ab', () => {
  const files = { 'scripts/build-python.ps1': 'a', 'python/requirements.txt': 'numpy==1' };
  const id = pythonId((f) => files[f]);
  assert.match(id, /^[0-9a-f]{16}$/);
  assert.strictEqual(pythonId((f) => files[f]), id);
  assert.notStrictEqual(pythonId((f) => ({ ...files, 'python/requirements.txt': 'numpy==2' })[f]), id);
  assert.match(pythonId(), /^[0-9a-f]{16}$/); // echte Dateien im Repository
});

test('Dateien und Ordner zählen', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'ask-count-'));
  fs.mkdirSync(path.join(dir, 'a', 'b'), { recursive: true });
  fs.writeFileSync(path.join(dir, 'x'), '');
  fs.writeFileSync(path.join(dir, 'a', 'b', 'y'), '');
  assert.deepStrictEqual(countEntries(dir), { files: 2, dirs: 2 });
});
