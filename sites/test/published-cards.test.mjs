import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import path from 'node:path';
import test from 'node:test';
import { Miniflare, convertV4MiniflareOptions } from 'miniflare';

test('workerd serves every published card image at its original URL', async t => {
  const server = path.resolve('dist/server');
  const mf = new Miniflare(convertV4MiniflareOptions({
    name: 'published-cards', cf: false, compatibilityDate: '2026-10-02',
    modules: [
      { type: 'ESModule', path: path.join(server, 'index.js') },
      ...readdirSync(server).filter(name => name.endsWith('.wasm')).map(name => ({
        type: 'CompiledWasm', path: path.join(server, name),
      })),
    ],
    assets: {
      directory: path.resolve('dist/client'), binding: 'ASSETS', run_worker_first: ['/api/*'],
      routerConfig: { has_user_worker: true }, assetConfig: { not_found_handling: 'single-page-application' },
    },
  }));
  t.after(() => mf.dispose());
  const faces = new URL('../../web/public/cards/', import.meta.url);
  const files = readdirSync(faces);
  const mime = { '.png': 'image/png', '.jpg': 'image/jpeg', '.webp': 'image/webp' };
  for (const name of files) {
    const response = await mf.dispatchFetch('http://localhost/cards/' + name);
    assert.equal(response.status, 200, name);
    assert.equal(response.headers.get('content-type'), mime[path.extname(name)], name);
    assert.deepEqual(Buffer.from(await response.arrayBuffer()), readFileSync(new URL(name, faces)), name);
  }
  t.diagnostic(`${files.length} card images matched the published files`);
});
