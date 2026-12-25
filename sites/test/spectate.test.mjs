import test from 'node:test';
import assert from 'node:assert/strict';
import { concealedRoom } from '../../rust-game-wasm/tests/spectator-room.mjs';
import { harness } from './worker.mjs';

test('spectating through workerd exposes only the public projection and never advances D1', async t => {
  const h = await harness(t);
  const { state, view, version } = concealedRoom();
  const { roomId, inviteCode } = view;
  await h.db().prepare('INSERT INTO rooms(id,invite,initial_state,state,version,attempt_nonce) VALUES(?,?,?,?,?,?)')
    .bind(roomId, inviteCode, state, state, version, crypto.randomUUID()).run();
  const base = '/api/rooms/' + roomId;
  const path = base + '/spectate?invite=' + inviteCode;
  assert.equal((await h.api(base + '/spectate?invite=wrong')).status, 404);
  const result = await h.api(path);
  assert.equal(result.status, 200);
  const publicView = result.body;
  assert.equal(publicView.you, 'spectator');
  assert.equal(publicView.version, version);
  assert.deepEqual(publicView.hand, []);
  assert.deepEqual(publicView.legalActions, []);
  assert.equal(publicView.yourDeck, null);
  assert.equal(publicView.privateDeckTop, undefined);
  assert(publicView.players.every(p => p.handCount > 0 && p.deckCount > 0));
  assert.equal(publicView.regions[0].characters[0].name, '暗藏者');
  assert.equal(publicView.assets[0].cardId, 'JC125');
  assert.doesNotMatch(JSON.stringify({ ...publicView, assets: [] }), /JC125|无知路人|privateInspections|revealedHands|seed/);
  assert.equal((await h.api(path + '&afterVersion=' + version)).status, 204);
  const command = { commandId: crypto.randomUUID(), expectedVersion: version, action: { kind: 'pauseRoom' } };
  assert.equal((await h.api(base + '/commands?invite=' + inviteCode, command, { token: inviteCode })).status, 401);
  assert.equal((await h.api(path, command)).status, 405);
  assert.equal((await h.store().room(roomId)).state, state);
});
