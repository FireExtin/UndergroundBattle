import test from 'node:test';
import assert from 'node:assert/strict';
import { RoomService } from '../src/service.mjs';
import { kernel } from '../../rust-game-wasm/tests/current-kernel.mjs';
import { harness } from './worker.mjs';

test('D1 keeps 50 receipts, reserves old IDs and expires idle lobbies and leaves games in progress', async t => {
  const h = await harness(t);
  let now = 1000;
  const service = new RoomService(h.db(), kernel, () => now);
  const create = () => service.create({ name: '甲', mode: 'duel', deckId: 'hunters', requestId: crypto.randomUUID() });
  const { roomId: id, inviteCode, token } = await create();
  const age = async () => (await service.store.room(id)).updated_ms;
  assert.equal(await age(), now++);
  await service.join({ name: '乙', inviteCode, deckId: 'hunters', requestId: crypto.randomUUID() });
  assert.equal(await age(), now++);
  const ready = (n, version = n) => service.command(id, 'Bearer ' + token,
    { commandId: 'ready-' + n, expectedVersion: version, action: { kind: 'game', action: { kind: 'ready' } } });
  await ready(1);
  const recent = await ready(2);
  for (let i = 3; i <= 51; i++) await ready(i);
  assert.equal(await age(), now);
  assert.deepEqual(await ready(2), recent);
  await assert.rejects(ready(1), e => e.code === 'version_conflict' && e.message.includes('过期'));
  await assert.rejects(ready(1, 2), /不同操作/);
  assert.equal((await service.store.receipt(id, 'ready-1')).response, '0');
  const entrant = kernel.matchEntrant(JSON.stringify({ mode: 'duel', name: '练习', deck: 'responders',
    allowBots: true, botDeck: 'watchers', botAfterSeconds: 0 }), '1');
  const { state } = JSON.parse(kernel.matchedRoom('playing', 'LIVE', 'duel', '[' + entrant + ']', '1'));
  await service.store.create({ id: 'playing', invite: 'LIVE', state, nonce: 'start', tokenHash: 'seat',
    requestHash: 'start', intentHash: 'open', response: '{}' });
  now += 30 * 86400000;
  const active = await create();
  assert.ok(await service.store.room(id));
  now++;
  await create();
  assert.equal(await service.store.room(id), null);
  assert.ok(await service.store.room(active.roomId));
  assert.equal((await service.store.room('playing')).state, state);
  for (const table of ['commands','journal','entry_receipts','seats']) {
    assert.equal(await h.db().prepare(`SELECT count(*) AS n FROM ${table} WHERE room_id=?`).bind(id).first('n'), 0);
  }
});
