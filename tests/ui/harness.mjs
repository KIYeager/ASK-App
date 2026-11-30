// Klicktests der Oberfläche (aus der Fork «ASK 2»): Vite mit der Attrappe (src/renderer/src/dev/mockApi.js) und
// Chromium über Playwright. Jeder Test bekommt eine neue Seite; window.__mockCalls zeigt, was die Oberfläche aufgerufen hat.
import { createServer } from 'vite';
import { chromium } from 'playwright';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');

export async function start() {
  const server = await createServer({ configFile: path.join(root, 'vite.config.mjs'), root: path.join(root, 'src', 'renderer'), logLevel: 'error',
    server: { port: 0, host: '127.0.0.1', strictPort: false, hmr: false } });
  await server.listen();
  const url = server.resolvedUrls.local[0];
  const browser = await chromium.launch();
  return {
    url,
    async page(query = '') {
      const context = await browser.newContext({ viewport: { width: 1400, height: 900 } });
      const page = await context.newPage();
      const errors = [];
      page.on('pageerror', (e) => errors.push(e.message));
      await page.goto(`${url}${query ? `?${query}` : ''}`);
      await page.waitForSelector('#input', { timeout: 20000 });
      page.errors = errors;
      page.calls = (name) => page.evaluate((n) => window.__mockCalls.filter((c) => !n || c.name === n).map((c) => c.args), name);
      return page;
    },
    async stop() { await browser.close(); await server.close(); },
  };
}

// Text ins Eingabefeld und Enter
export async function type(page, text, { key = 'Enter' } = {}) {
  await page.fill('#input', text);
  await page.press('#input', key);
}
