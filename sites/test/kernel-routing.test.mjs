import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, existsSync } from 'node:fs';
import * as current from '../generated/hegemony_wasm.js';
import { routeKernels } from '../src/kernel-router.mjs';

const currentBytes = readFileSync(new URL('../generated/hegemony_wasm_bg.wasm', import.meta.url));
current.initSync({ module: currentBytes });
const latest = JSON.parse(current.catalog());
const isUnsupported = error => error.status === 410 && error.code === 'unsupported_room_version' && /新建牌桌/.test(error.message);

test('routed current kernel preserves the module bytes and the new-room flow', () => {
  const abiRoot = existsSync(new URL('../../rust-game-wasm/Cargo.toml', import.meta.url))
    ? new URL('../../rust-game-wasm/', import.meta.url)
    : new URL('../rust-game-wasm/', import.meta.url);
  const sourceBytes = readFileSync(new URL('pkg/hegemony_wasm_bg.wasm', abiRoot));
  assert.deepEqual(currentBytes, sourceBytes);
  const routed = routeKernels(current);
  const room = JSON.parse(routed.newGame('new45', 'invite', 'duel', 'P0', 'watchers', '18446744073709551615'));
  assert.equal(room.view.versions.engine, latest.engineVersion);
  assert.equal(room.view.versions.cardPool, latest.cardPoolVersion);
  assert.equal(routed.catalog(room.state), current.catalog());
  assert.deepEqual(JSON.parse(routed.view(room.state, 0)), room.view);
  assert.equal(routed.joinGame(room.state, 'P1', 'hunters'), current.joinGame(room.state, 'P1', 'hunters'));
  const command = JSON.stringify({ commandId: 'ready-current', expectedVersion: 0, action: { kind: 'game', action: { kind: 'ready' } } });
  assert.equal(routed.applyRoom(room.state, 0, command, '1000'), current.applyRoom(room.state, 0, command, '1000'));
  assert.equal(routed.pollRoom(room.state, 0, '1000'), current.pollRoom(room.state, 0, '1000'));
  assert(room.state.includes('"seed":18446744073709551615'));
});

test('each mismatched identity field rejects before any current state operation', async t => {
  const stateOperations = ['view', 'joinGame', 'joinGameWithDeck', 'applyRoom', 'pollRoom', 'quoteRoom'];
  let interpreted = 0;
  const guarded = { ...current };
  for (const name of stateOperations) guarded[name] = () => { interpreted++; throw Error('A historical state must never reach the current reducer/projector'); };
  const routed = routeKernels(guarded);
  const reject = state => {
    for (const name of ['assertSupported', 'catalog', ...stateOperations]) assert.throws(() => routed[name](state, 0, '{}', '1000'), isUnsupported);
  };
  const room = JSON.parse(current.newGame('current', 'invite', 'duel', 'P0', 'watchers', '1'));
  const header = JSON.parse(current.stateIdentity(room.state));
  for (const key of Object.keys(header.versions)) {
    reject(JSON.stringify({ ...header, versions: { ...header.versions, [key]: header.versions[key] + '-retired' } }));
  }
  for (const delta of [-1, 1]) reject(JSON.stringify({ ...header, state_schema: header.state_schema + delta }));
  assert.equal(interpreted, 0);
});
