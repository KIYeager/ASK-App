// Klicktests für Git mit mehreren Servern (ENTSCHEIDE E122) in der Attrappe. Aufruf: npm run test:ui
import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { start } from './harness.mjs';

let h;
before(async () => { h = await start(); });
after(async () => { await h?.stop(); });

test('Git-Konten: GitLab-Konto hinzufügen, Token geht nicht in die Liste', async () => {
  const page = await h.page();
  await page.click('#account-btn');
  await page.click('[role=menuitem]:has-text("Git-Konten")');
  await page.waitForSelector('#dlg-github .git-account:has-text("GitHub")');
  await page.click('#git-add');
  await page.click('#dlg-github [role=radiogroup] >> text=GitLab').catch(() => page.click('#dlg-github button:text("GitLab")'));
  await page.fill('#git-server', 'https://gitlab.schule.example.org');
  await page.fill('#github-token', 'glpat-test-token');
  await page.click('#github-ok');
  await page.waitForSelector('#dlg-github .git-account:has-text("GitLab gitlab.schule.example.org")');
  const [added] = (await page.calls('gitAddAccount')).at(-1);
  assert.equal(added.art, 'gitlab');
  assert.equal(added.token, '***', 'die Attrappe merkt sich kein Token');
  assert.ok(!(await page.locator('#dlg-github').innerText()).includes('glpat'), 'Token nirgends sichtbar');
  // Ohne Adresse: verständliche Meldung
  await page.click('#git-add');
  await page.click('#dlg-github [role=radiogroup] >> text=GitLab').catch(() => page.click('#dlg-github button:text("GitLab")'));
  await page.fill('#github-token', 'glpat-test-token');
  await page.click('#github-ok');
  await page.waitForSelector('#github-error:has-text("Adresse des Servers fehlt")');
  assert.deepEqual(page.errors, []);
});

test('Reiter «Git» mit einem Projekt auf GitLab: Merge Requests statt Pull Requests', async () => {
  const page = await h.page('github=gitlab');
  await page.click('#tab-github');
  await page.waitForSelector('.gh-repo:has-text("klasse-3a/haushaltsbudget")');
  assert.match(await page.locator('#tab-github').innerText(), /Git/);
  assert.match(await page.locator('.gh-pane').innerText(), /Merge Requests/i, 'Überschrift in Grossbuchstaben (CSS)');
  assert.match(await page.locator('.gh-hint').first().innerText(), /Auf GitLab gitlab\.example\.org gibt es Neueres/);
  assert.deepEqual(page.errors, []);
});

test('Ohne Repository: Konto wählen, Klonen mit diesem Konto', async () => {
  const page = await h.page('github=leer');
  await page.click('#tab-github');
  await page.waitForSelector('#gh-konto');
  await page.selectOption('#gh-konto', 'gitlab-gitlab.example.org');
  assert.equal(await page.locator('#gh-clone').getAttribute('placeholder'), 'gruppe/projekt');
  await page.fill('#gh-clone', 'klasse-3a/webauftritt');
  await page.click('.gh-row button[type=submit]');
  await page.waitForSelector('.gh-repo:has-text("klasse-3a/webauftritt")');
  assert.deepEqual((await page.calls('githubClone')).at(-1), ['klasse-3a/webauftritt', 'gitlab-gitlab.example.org']);
});

// Konto des Projekts entfernt (E127): Dialog zeigt die übrigen Konten und trennt die Verbindung, danach Repository neu wählen
test('Konto des Projekts entfernt: Konten trotzdem sichtbar, Verbindung trennen im Dialog', async () => {
  const page = await h.page('github=fehlt');
  await page.click('#account-btn');
  await page.click('[role=menuitem]:has-text("Git-Konten")');
  await page.waitForSelector('#dlg-github .git-account:has-text("GitHub")');
  const text = await page.locator('#dlg-github').innerText();
  assert.ok(!text.includes('Noch kein Git-Konto verbunden'), 'GitHub steht in der Liste, auch wenn das Konto des Projekts fehlt');
  assert.match(text, /nicht mehr verbunden/);
  // «Nein» lässt die Verbindung
  await page.click('#git-unlink');
  await page.click('.app-ask button:has-text("Nein")');
  await page.waitForSelector('#git-unlink');
  // «Ja» trennt: danach kein Repository, Hinweis auf den Reiter «Git»
  await page.click('#git-unlink');
  await page.click('.app-ask button:has-text("Ja")');
  await page.waitForSelector('#dlg-github :text("mit keinem Repository verbunden")');
  assert.equal((await page.calls('githubUnlink')).length, 2);
  assert.deepEqual(page.errors, []);
});

test('Reiter «Git»: fehlendes Konto, Verbindung trennen, dann mit GitHub verbinden', async () => {
  const page = await h.page('github=fehlt');
  await page.click('#tab-github');
  await page.waitForSelector('#gh-missing:has-text("klasse-3a/haushaltsbudget")');
  assert.match(await page.locator('#gh-missing').innerText(), /Konto «gitlab-gitlab\.example\.org»/);
  await page.click('#gh-unlink');
  await page.click('.app-ask button:has-text("Ja")');
  await page.waitForSelector('#gh-clone');
  assert.match(await page.locator('.gh-msg').innerText(), /Verbindung mit klasse-3a\/haushaltsbudget getrennt/);
  await page.fill('#gh-clone', 'lea-muster/haushaltsbudget');
  await page.click('.gh-row button[type=submit]');
  await page.waitForSelector('.gh-repo:has-text("lea-muster/haushaltsbudget")');
  assert.deepEqual((await page.calls('githubClone')).at(-1), ['lea-muster/haushaltsbudget', 'github']);
  // Auch ein verbundenes Projekt lässt sich trennen
  await page.click('#gh-unlink');
  await page.click('.app-ask button:has-text("Ja")');
  await page.waitForSelector('#gh-clone');
  assert.deepEqual(page.errors, []);
});
