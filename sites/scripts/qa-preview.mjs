// Local compiled Worker + persistent D1 SQLite. No Cloudflare account required.
// First run the current WASM and Sites builds; this starts their exact output.
import assert from 'node:assert/strict';
import { mkdirSync, readFileSync, readdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { Miniflare, convertV4MiniflareOptions } from 'miniflare';
import * as current from '../generated/hegemony_wasm.js';

const root = fileURLToPath(new URL('../', import.meta.url));
current.initSync({module: readFileSync(new URL('../generated/hegemony_wasm_bg.wasm', import.meta.url))});
const expectedCatalog = JSON.parse(current.catalog());
const name = 'hegemony-qa-current';
const port = Number(process.env.PORT || 8113);
assert(Number.isInteger(port) && port >= 0 && port <= 65535, 'PORT must be 0..65535');
const stateDir = path.resolve(process.env.HEGEMONY_QA_STATE_DIR || path.join(tmpdir(), 'undergroundbattle-current-candidate-preview'));
mkdirSync(stateDir, { recursive: true });
const server = path.join(root, 'dist/server');
const mf = new Miniflare(convertV4MiniflareOptions({
  name, rootPath: root, host: process.env.HOST || '127.0.0.1', port,
  cf: false, compatibilityDate: '2026-10-02', resourcePersistencePath: stateDir,
  modules: [
    { type: 'ESModule', path: path.join(server, 'index.js') },
    ...readdirSync(server).filter(file => file.endsWith('.wasm'))
      .map(file => ({ type: 'CompiledWasm', path: path.join(server, file) })),
  ],
  d1Databases: { DB: 'hegemony-qa-current-db' },
  assets: { directory: path.join(root, 'dist/client'), binding: 'ASSETS', run_worker_first: ['/api/*'],
    routerConfig: { has_user_worker: true }, assetConfig: { not_found_handling: 'single-page-application' } },
}));

try {
  const url = await mf.ready, db = await mf.getD1Database('DB', name);
  const tables = ['commands', 'entry_receipts', 'journal', 'rooms', 'seats'];
  const existing = await db.prepare("SELECT name FROM sqlite_master WHERE type='table'").all();
  const present = tables.filter(table => existing.results.some(row => row.name === table));
  const needsAge = !await db.prepare("SELECT 1 FROM pragma_table_info('rooms') WHERE name='updated_ms'").first();
  if (!present.length || needsAge) {
    const statements = readdirSync(path.join(root, 'drizzle')).filter(file => file.endsWith('.sql')
      && (!present.length || file.startsWith('0003_'))).sort()
      .flatMap(file => readFileSync(path.join(root, 'drizzle', file), 'utf8')
        .split('--> statement-breakpoint').filter(sql => sql.trim()));
    await db.batch(statements.map(sql => db.prepare(sql)));
  } else assert.equal(present.length, tables.length, 'Incomplete local QA schema');
  const response = await fetch(new URL('/api/health', url));
  assert.equal(response.status, 200);
  const health = await response.json();
  assert.equal(health.engineVersion, expectedCatalog.engineVersion);
  const catalogResponse = await fetch(new URL('/api/catalog', url));
  assert.equal(catalogResponse.status, 200);
  const catalog = await catalogResponse.json();
  assert.deepEqual(catalog, {...expectedCatalog, transport: 'polling', entryIdempotency: true});
  assert.equal(catalog.engineVersion, health.engineVersion);
  console.log(`READY ${url.href}`);
  console.log(`ENGINE ${health.engineVersion} | local workerd and persistent D1 SQLite`);
  console.log('Parent browser gameplay acceptance remains pending. Stop with Ctrl+C.');
  for (const signal of ['SIGINT', 'SIGTERM']) process.once(signal, async () => {
    await mf.dispose(); process.exit(0);
  });
} catch (error) {
  await mf.dispose(); throw error;
}
