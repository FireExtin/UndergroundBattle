import test from 'node:test';
import assert from 'node:assert/strict';
import { kernel as abi } from '../../rust-game-wasm/tests/current-kernel.mjs';
import { passRecord } from '../src/pass-history.mjs';
import { harness } from './worker.mjs';

test('real HTTP manual passes traverse a complete duel turn; both clients and a reopened Worker see identical event-time history', async t => {
  const h = await harness(t);
  const api = async (route, body, session) => {
    const response = await h.fetch('http://localhost/api/' + route, { method: body ? 'POST' : 'GET', headers: {
      ...(body ? { 'Content-Type': 'application/json' } : {}), ...(session ? { Authorization: 'Bearer ' + session.token } : {}),
    }, ...(body ? { body: JSON.stringify(body) } : {}) });
    return { status: response.status, body: response.status === 204 ? null : await response.json() };
  };
  const versions = JSON.parse(abi.catalog());
  const deckDraft = { id: 'pass-only', name: '让过验证牌组', description: '', societyId: null, cards: [{ cardId: 'JC125', count: 50 }], rulesVersion: versions.rulesVersion, cardPoolVersion: versions.cardPoolVersion, engineVersion: versions.engineVersion, updatedAt: '' };
  const host = (await api('rooms', { name: '甲端', mode: 'duel', deckDraft, requestId: crypto.randomUUID() })).body;
  const guest = (await api('rooms/join', { name: '乙端', inviteCode: host.inviteCode, deckDraft, requestId: crypto.randomUUID() })).body;
  const sessions = [host, guest].sort((a,b) => a.seat - b.seat);
  const id = host.roomId;
  const pathFor = operation => `rooms/${id}/${operation}`;
  let view = guest.view;
  const send = async (seat, action) => {
    const command = { commandId: crypto.randomUUID(), expectedVersion: view.version, action };
    const result = await api(pathFor('commands'), command, sessions[seat]);
    assert.equal(result.status, 200, JSON.stringify(result.body)); view = result.body;
    return command;
  };
  for (const session of sessions) await send(session.seat, { kind: 'game', action: { kind: 'ready' } });
  await send(0, { kind: 'game', action: { kind: 'start' } });
  const seen = new Set(), expected = [];
  let firstPass, firstReceipt;
  for (let guard = 0; guard < 250 && !(view.turn > 1); guard++) {
    if (view.pendingChoice || view.waitingChoice) {
      const playerId = (view.pendingChoice || view.waitingChoice).playerId;
      const seat = view.players.find(player => player.id === playerId).seat;
      const own = (await api(pathFor('state'), null, sessions[seat])).body;
      const choice = own.pendingChoice;
      assert(choice); view = own;
      const action = choice.kind === 'forecast' ? { kind: 'choose', choiceId: choice.id, top: choice.options.map(option => option.id), bottom: [] }
        : { kind: 'choose', choiceId: choice.id, selected: choice.options.slice(0, choice.min).map(option => option.id) };
      await send(seat, { kind: 'game', action });
      continue;
    }
    let seat;
    for (const session of sessions) {
      const candidate = (await api(pathFor('state'), null, session)).body;
      if (candidate.legalActions.some(action => action.kind === 'pass')) { view = candidate; seat = session.seat; break; }
    }
    assert.notEqual(seat, undefined);
    const deploy = view.legalActions.find(action => action.kind === 'deploy' && action.region === 0);
    if (deploy && !view.regions[0].characters.length) {
      await send(seat, { kind: 'game', action: JSON.parse(deploy.id) });
      continue;
    }
    const before = view;
    seen.add(before.phase + '/' + before.step);
    const command = await send(seat, before.responseWindow
      ? { kind: 'passResponse', windowId: before.responseWindow.id }
      : { kind: 'game', action: { kind: 'pass' } });
    expected.push(passRecord(before, seat, view.version, 0, before.responseWindow ? 'response' : 'pass'));
    assert.deepEqual(view.passHistory, expected.slice(-50));
    if (!firstPass) { firstPass = { seat, command }; firstReceipt = structuredClone(view); }
    for (const session of sessions) assert.deepEqual((await api(pathFor('state'), null, session)).body.passHistory, expected.slice(-50));
  }
  assert(view.turn > 1, 'complete first turn');
  for (const prefix of ['start/prepare','start/draw','action/team:','confrontation/mobility','confrontation/region:','end/end']) assert([...seen].some(step => step.startsWith(prefix)), prefix);
  assert(expected.some(record => record.region)); assert(expected.some(record => record.region === null));
  assert(expected.every(record => !record.region || record.region.index === 0));
  const raw = await h.db().prepare('SELECT state FROM rooms WHERE id=?').bind(id).first();
  assert(!raw.state.includes('passHistory')); assert(!raw.state.includes('publicPasses'));
  const original = await api(pathFor('commands'), firstPass.command, sessions[firstPass.seat]);
  assert.deepEqual(original.body, firstReceipt);
  await h.reopen();
  for (const session of sessions) {
    const restored = await api(pathFor('state'), null, session);
    assert.equal(restored.status, 200); assert.deepEqual(restored.body.passHistory, expected.slice(-50));
  }
  assert.equal((await api(pathFor('state'))).status, 401);
  assert.equal((await api(pathFor('state') + '?afterVersion=' + view.version, null, host)).status, 204);
  t.diagnostic(JSON.stringify({ publicPasses: expected.length, windows: [...seen], fullTurn: true, bothClients: true, reopened: true }));
});
