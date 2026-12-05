import { mkdtempSync, readdirSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { Miniflare, convertV4MiniflareOptions } from 'miniflare';
import { RoomStore } from '../src/store.mjs';

export async function harness(t) {
  const persist = mkdtempSync(join(tmpdir(), 'game-test-d1-'));
  const directory = resolve('dist/server');
  const options = convertV4MiniflareOptions({
    name: 'game-test', resourcePersistencePath: persist, modulesRoot: directory,
    modules: [
      { type: 'ESModule', path: join(directory, 'index.js') },
      ...readdirSync(directory).filter(name => name.endsWith('.wasm'))
        .map(name => ({ type: 'CompiledWasm', path: join(directory, name) })),
    ],
    compatibilityDate: '2026-10-02', cf: false, d1Databases: { DB: 'game-test' },
  });
  let worker = new Miniflare(options);
  t.after(async () => {
    try { await worker.dispose(); }
    finally { rmSync(persist, { recursive: true, force: true }); }
  });
  let db = await worker.getD1Database('DB');
  for (const file of readdirSync('drizzle').filter(name => name.endsWith('.sql')).sort()) {
    const statements = readFileSync(join('drizzle', file), 'utf8').split('--> statement-breakpoint');
    for (const sql of statements.filter(sql => sql.trim())) await db.prepare(sql).run();
  }
  return {
    fetch: (...args) => worker.dispatchFetch(...args),
    db: () => db,
    store: () => new RoomStore(db),
    async reopen() {
      await worker.dispose();
      worker = new Miniflare(options);
      db = await worker.getD1Database('DB');
    },
    async api(path, body, session) {
      const response = await worker.dispatchFetch('http://localhost' + path, {
        method: body ? 'POST' : 'GET',
        headers: { ...(body && { 'Content-Type': 'application/json' }), ...(session && { Authorization: 'Bearer ' + session.token }) },
        body: body ? JSON.stringify(body) : undefined,
      });
      return { status: response.status, body: response.status === 204 ? null : await response.json() };
    },
  };
}
