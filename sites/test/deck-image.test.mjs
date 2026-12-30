import test from 'node:test';
import assert from 'node:assert/strict';
import { kernel } from '../../rust-game-wasm/tests/current-kernel.mjs';
import { createWorker } from '../src/http.mjs';

const env = { VISION_API_URL: 'https://example.test/vision', VISION_API_KEY: 'test-only', VISION_MODEL: 'test-model' };
const upload = (body = new Uint8Array([255, 216, 255]), init = {}) => new Request('https://example.test/api/deck/import-image', { method: 'POST', body, ...init });

test('image importer sends the picture, returns canonical IDs and flags unmatched rows', async () => {
  const worker = createWorker(kernel, Date.now, async (url, init) => {
    assert.equal(url, env.VISION_API_URL);
    assert.equal(init.headers.Authorization, 'Bearer test-only');
    assert.equal(init.redirect, 'error');
    const { model, messages } = JSON.parse(init.body);
    assert.equal(model, env.VISION_MODEL);
    assert.equal(messages[0].content[0].image_url.url, 'data:image/jpeg;base64,/9j/');
    return Response.json({ choices: [{ message: { content: JSON.stringify({
      cards: [{ name: 'ＪＣ００１', count: 2 }, { name: '无法辨认？？', count: 1 }],
    }) } }] });
  });
  const response = await worker.fetch(upload(), env);
  assert.equal(response.status, 200);
  const result = await response.json();
  assert.deepEqual(result.cards, [{ cardId: 'JC001', count: 2 }]);
  assert.match(result.warnings[0], /未匹配/);
});

test('image importer rejects unconfigured, streamed oversize and invalid image requests before calling the model', async () => {
  const worker = createWorker(kernel, Date.now, () => assert.fail('Unexpected upstream call'));
  const missing = await worker.fetch(upload(), {});
  assert.equal(missing.status, 503);
  assert.match((await missing.json()).message, /尚未配置/);
  const body = new ReadableStream({ start(controller) {
    controller.enqueue(new Uint8Array(6 * 1024 * 1024));
    controller.enqueue(new Uint8Array(1));
    controller.close();
  } });
  assert.equal((await worker.fetch(upload(body, { duplex: 'half' }), env)).status, 413);
  assert.equal((await worker.fetch(upload(new Uint8Array(20)), env)).status, 415);
});

test('image importer bounds upstream requests', async () => {
  let time = 0;
  let upstream = 0;
  const worker = createWorker(kernel, () => time, () => {
    upstream++;
    return new Response(null, { status: 500 });
  });
  for (let i = 0; i < 30; i++) assert.equal((await worker.fetch(upload(), env)).status, 502);
  assert.equal((await worker.fetch(upload(), env)).status, 429);
  time = 60_000;
  assert.equal((await worker.fetch(upload(), env)).status, 502);
  assert.equal(upstream, 31);
});
