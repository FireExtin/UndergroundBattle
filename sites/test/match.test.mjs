import test from 'node:test';
import assert from 'node:assert/strict';
import { setTimeout as delay } from 'node:timers/promises';
import { kernel } from '../../rust-game-wasm/tests/current-kernel.mjs';
import { RoomService } from '../src/service.mjs';
import { createWorker } from '../src/http.mjs';
import { harness } from './worker.mjs';

function matchApi(fetchApi) {
  const call = async (route, method = 'GET', body, token) => {
    const res = await fetchApi('/api/' + route, { method,
      headers: { 'content-type': 'application/json', ...(token ? { authorization: 'Bearer ' + token } : {}) },
      ...(body ? { body: JSON.stringify(body) } : {}) });
    return { status: res.status, body: await res.json() };
  };
  const join = async (name, options = {}) => {
    const result = await call('match', 'POST', { name, mode: 'teams', deck: 'watchers', allowBots: false, botAfterSeconds: 60, ...options });
    assert.equal(result.status, 200);
    return 'match/' + result.body.ticket;
  };
  return { call, join };
}

test('the D1 room records committed Master actions once and exposes them only after finish', async t => {
  const h = await harness(t);
  const found = await h.api('/api/match', { name: '训练局', mode: 'duel', deck: 'watchers',
    botDeck: 'watchers', botDifficulty: 'master', allowBots: true, botAfterSeconds: 0, gameSeed: 1, firstTeam: 0 });
  const { body: session } = await h.api(`/api/match/${found.body.ticket}`);
  const room = `/api/rooms/${session.roomId}`;
  assert.equal((await h.api(`${room}/bot-traces`, undefined, session)).status, 400);

  for (let i = 0; i < 8; i++) {
    await h.api(`${room}/state`, undefined, session);
    const stored = await h.store().room(session.roomId);
    const command = JSON.parse(kernel.botCommand(stored.state, session.seat));
    command.commandId = `human-${i}`;
    const response = await h.api(`${room}/commands`, command, session);
    assert.equal(response.status, 200);
    if (i === 0) assert.deepEqual(await h.api(`${room}/commands`, command, session), response);
  }

  const { body: view } = await h.api(`${room}/state`, undefined, session);
  const finished = await h.api(`${room}/commands`, { commandId: 'finish', expectedVersion: view.version,
    action: { kind: 'concede' } }, session);
  assert.equal(finished.body.status, 'finished');
  await h.reopen();
  const traces = await h.api(`${room}/bot-traces`, undefined, session);
  assert.equal(traces.status, 200);
  const entries = await h.store().journal(session.roomId, finished.body.version);
  const expected = entries.flatMap(entry => JSON.parse(entry).SessionEvents?.events || [])
    .filter(({ Command }) => Command && Command.seat !== session.seat && Command.command.action.kind !== 'beginResponse')
    .map(({ Command }) => Command.command.expectedVersion);
  assert.deepEqual(traces.body.map(trace => trace.version), expected);
  assert.ok(traces.body.some(trace => trace.executedIndex !== null));
  assert.deepEqual(await h.api(`${room}/bot-traces?invite=${session.inviteCode}`), traces);

  const restarted = await h.api(`${room}/commands`, { commandId: 'restart', expectedVersion: finished.body.version,
    action: { kind: 'game', action: { kind: 'restart' } } }, session);
  assert.equal(restarted.body.status, 'playing');
  const { body: current } = await h.api(`${room}/state`, undefined, session);
  const second = await h.api(`${room}/commands`, { commandId: 'finish-again', expectedVersion: current.version,
    action: { kind: 'concede' } }, session);
  assert.equal(second.body.status, 'finished');
  const latest = await h.api(`${room}/bot-traces`, undefined, session);
  assert.equal(latest.status, 200);
  assert.ok(latest.body.every(trace => trace.version >= restarted.body.version));
  const rounds = (await h.store().journal(session.roomId, second.body.version))
    .filter(entry => JSON.parse(entry).SessionEvents?.arenaFinish);
  assert.equal(rounds.length, 2);
});

async function contract(fetchApi) {
  const { call, join } = matchApi(fetchApi);
  const queue = await join('取消');
  assert.equal((await call(queue)).body.count, 1);
  assert.equal((await call(queue, 'DELETE')).body.status, 'cancelled');
  assert.equal((await call(queue)).status, 404);
  const tickets = [];
  for (const name of ['甲','乙','丙','丁']) tickets.push(await join(name));
  const entries = (await Promise.all(tickets.map(t => call(t)))).map(r => r.body);
  assert.equal(new Set(entries.map(s => s.roomId)).size, 1);
  assert.equal(new Set(entries.map(s => s.token)).size, 4);
  for (const [seat,s] of entries.entries()) {
    assert.equal(s.status, 'matched'); assert.equal(s.seat, seat); assert.equal(s.view.you, 'p' + seat);
    assert.deepEqual(s.view.players.map(p => [p.name,p.team]), [['甲',0],['乙',0],['丙',1],['丁',1]]);
  }
  assert.equal((await call(tickets[0], 'DELETE')).status, 409);
  const duels = [];
  for (const name of ['甲','乙','丙','丁']) duels.push(await join(name, { mode: 'duel' }));
  const waiting = (await call(duels[3])).body;
  assert.deepEqual([waiting.status, waiting.count], ['queued', 2]);
  assert.deepEqual((await call(duels[3])).body.view.players.map(p => p.name), ['丙','丁']);
  const human = await join('只等真人');
  const timed = await join('愿意补位', { allowBots: true, botAfterSeconds: 1, deck: 'random' });
  const practice = await join('独自陪练', { allowBots: true, botAfterSeconds: 0, botDeck: 'hunters' });
  const solo = (await call(practice)).body;
  assert.deepEqual(solo.view.players.map(p => !!p.isBot), [false,true,true,true]);
  assert.deepEqual(solo.view.players.map(p => p.deckId), ['watchers','hunters','hunters','hunters']);
  const random = await join('随机陪练', { mode: 'duel', allowBots: true, botAfterSeconds: 0 });
  assert.notEqual((await call(random)).body.view.players[1].deckId, 'watchers');
  assert.equal((await call(human + '/fill', 'POST')).status, 400);
  await delay(1100);
  const s = (await call(timed)).body;
  assert.equal(s.status,'matched'); assert.notEqual(s.roomId,solo.roomId);
  assert.equal(s.view.players.filter(p => p.isBot).length,3);
  assert.equal(s.view.yourDeck.cards.reduce((n,e) => n + e.count,0),50);
  assert.equal((await call(human)).body.status,'queued');
  const room = 'rooms/' + s.roomId;
  const poll = () => call(room + '/state', 'GET', undefined, s.token);
  const before = (await poll()).body;
  const action = {kind:'game',action:{kind:'choose',choiceId:before.pendingChoice.id,selected:[]}};
  const cmd = {commandId:'opening',expectedVersion:before.version,action};
  const response = await call(room + '/commands','POST',cmd,s.token);
  assert.equal(response.status,200);
  assert.equal((await call(room + '/commands','POST',cmd,s.token)).body.version,response.body.version);
  assert.ok((await poll()).body.version > response.body.version);
  const invite = (await call('rooms','POST',{ mode:'teams',name:'房主',deckId:'watchers',requestId:crypto.randomUUID() })).body;
  const bots = 'rooms/' + invite.roomId + '/bots';
  const edit = (version,occupied,token) => call(bots,'POST',{commandId:crypto.randomUUID(),expectedVersion:version,seat:2,occupied},token);
  const added = (await edit(0,true,invite.token)).body;
  assert.deepEqual(added.players.map(p => p.seat),[0,2]);
  const friend = (await call('rooms/join','POST',{inviteCode:invite.inviteCode,name:'朋友',deckId:'hunters',requestId:crypto.randomUUID()})).body;
  assert.equal(friend.seat,1); assert.equal((await edit(friend.view.version,false,friend.token)).status,400);
  assert.deepEqual((await edit(friend.view.version,false,invite.token)).body.players.map(p => p.seat),[0,1]);
  await call(human,'DELETE');
}

test('matching, cancellation, timed bot seats and host commands over HTTP', async t => {
  const h = await harness(t);
  await contract((p,o) => h.fetch('http://localhost' + p,o));
});

test('a poll skips a stale ticket and removes it after 120 seconds', async t => {
  const h = await harness(t);
  let clock = 1000;
  const worker = createWorker(kernel, () => clock);
  const { call, join } = matchApi((p,o) => worker.fetch(new Request('http://localhost' + p,o), {DB:h.db()}));
  const stale = await join('离席', { mode: 'duel' });
  const live = await join('在线', { mode: 'duel' });
  const poll = async now => {
    clock = now;
    const { body } = await call(live);
    assert.deepEqual([body.status, body.count], ['queued', 1]);
  };
  await poll(31_000);
  await poll(121_000);
  const db = h.db();
  assert.equal(await db.prepare('SELECT COUNT(*) AS n FROM match_tickets').first('n'), 2);
  await poll(121_001);
  assert.equal((await call(stale)).status, 404);
});

test('practice only: D1 rewinds atomic decisions, invalidates late requests and keeps random draws reproducible', async t => {
  const h = await harness(t);
  const worker = createWorker(kernel, () => 10_000);
  const { call, join } = matchApi((p, o) => worker.fetch(new Request('http://localhost' + p, o), { DB: h.db() }));
  const solo = (await call(await join('旅人', { mode: 'duel', allowBots: true, botAfterSeconds: 0 }))).body;
  const room = 'rooms/' + solo.roomId;
  const state = async () => (await call(room + '/state', 'GET', undefined, solo.token)).body;
  const post = command => call(room + '/commands', 'POST', command, solo.token);
  const initial = await state();
  assert.deepEqual(initial.practice, { branch: 0, steps: [] });
  const opening = { commandId: 'opening', expectedVersion: initial.version, action: { kind: 'game',
    action: { kind: 'choose', choiceId: initial.pendingChoice.id, selected: initial.pendingChoice.options.slice(0, 3).map(o => o.id) } } };
  const first = await post(opening);
  assert.equal(first.status, 200);
  const played = await state();
  assert.equal(played.practice.steps.length, 1);
  assert.equal(played.practice.steps[0].version, 0);
  const undo = { commandId: 'undo', expectedVersion: played.version, action: { kind: 'rewindPractice', step: 0 } };
  assert.equal((await post({ ...undo, action: { ...undo.action, state: '{}' } })).status, 400);
  assert.equal((await post({ ...undo, action: { ...undo.action, step: -1 } })).status, 400);
  assert.equal((await post({ ...undo, action: { ...undo.action, step: played.version } })).status, 400);
  assert.equal((await post({ ...undo, expectedVersion: 0 })).status, 409);
  const [a, b] = await Promise.all([post(undo), post({ ...undo, commandId: 'concurrent' })]);
  assert.deepEqual([a.status, b.status].sort(), [200, 409]);
  const restored = await state();
  assert.equal(restored.version, played.version + 1);
  assert.deepEqual(restored.practice, { branch: restored.version, steps: [] });
  assert.deepEqual(restored.hand, initial.hand);
  assert.deepEqual(restored.pendingChoice, initial.pendingChoice);
  assert.equal((await post(a.status === 200 ? undo : { ...undo, commandId: 'concurrent' })).body.version, restored.version);
  assert.equal((await post(opening)).status, 409);
  assert.equal((await post({ ...opening, commandId: 'late' })).status, 409);
  assert.equal(await h.db().prepare('SELECT count(*) AS n FROM journal WHERE room_id=?').bind(solo.roomId).first('n'), 1);
  const replay = await post({ ...opening, commandId: 'replay', expectedVersion: restored.version });
  assert.equal(replay.status, 200);
  assert.deepEqual(replay.body.hand, first.body.hand);
  assert.deepEqual(replay.body.practice.steps.map(s => s.version), [restored.version]);
  const again = await state();
  assert.equal((await post({ ...undo, commandId: 'missing', expectedVersion: again.version })).status, 400);
  assert.equal((await post({ ...undo, commandId: 'again', expectedVersion: again.version,
    action: { kind: 'rewindPractice', step: restored.version } })).status, 200);
  assert.deepEqual((await state()).hand, initial.hand);
});

test('a live duel cannot rewind from either seat after both players see replacement cards', async t => {
  const h = await harness(t);
  const { call } = matchApi((path, options) => h.fetch('http://localhost' + path, options));
  const host = (await call('rooms', 'POST', { mode: 'duel', name: '甲', deckId: 'watchers', requestId: crypto.randomUUID() })).body;
  const friend = (await call('rooms/join', 'POST', { inviteCode: host.inviteCode, name: '乙', deckId: 'hunters', requestId: crypto.randomUUID() })).body;
  const players = [host, friend];
  const room = 'rooms/' + host.roomId;
  const read = async player => (await call(room + '/state', 'GET', undefined, player.token)).body;
  const send = (player, expectedVersion, action) => call(room + '/commands', 'POST',
    { commandId: crypto.randomUUID(), expectedVersion, action }, player.token);
  let view = friend.view;
  const play = async (player, action) => {
    const result = await send(player, view.version, { kind: 'game', action });
    assert.equal(result.status, 200);
    view = result.body;
  };
  for (const player of players) await play(player, { kind: 'ready' });
  await play(host, { kind: 'start' });
  const step = view.version;
  for (let i = 0; i < players.length; i++) {
    const actor = (view.pendingChoice || view.waitingChoice).playerId;
    const player = players.find(p => p.view.you === actor);
    const { pendingChoice, hand } = await read(player);
    await play(player, { kind: 'choose', choiceId: pendingChoice.id, selected: [pendingChoice.options[0].id] });
    assert.notDeepEqual(view.hand, hand);
  }
  for (const player of players) {
    const before = await read(player);
    assert.equal(before.practice, undefined);
    const denied = await send(player, before.version, { kind: 'rewindPractice', step });
    assert.equal(denied.status, 400);
    assert.equal(denied.body.view.practice, undefined);
    assert.equal(denied.body.view.version, before.version);
    assert.deepEqual(denied.body.view.hand, before.hand);
    assert.deepEqual((await read(player)).hand, before.hand);
  }
});

test('D1 retains 60 real decisions, preserves passes and drops only snapshots on finish', async t => {
  const h = await harness(t);
  const service = new RoomService(h.db(), kernel);
  const id = 'practice';
  const entrant = kernel.matchEntrant(JSON.stringify({mode:'duel', name:'练习', deck:'responders',
    allowBots:true, botDeck:'watchers', botAfterSeconds:0}), '1');
  let { state } = JSON.parse(kernel.matchedRoom(id, 'SOLO', 'duel', '[' + entrant + ']', '1'));
  await service.store.create({id, invite:'SOLO', state, nonce:'start', tokenHash:'seat', requestHash:'start', intentHash:'open', response:'{}'});
  const snapshots = () => h.db().prepare("SELECT count(json_type(entry,'$.SessionEvents.practiceBefore')) AS n FROM journal").first('n');
  let saved = 0, passes = 0;
  for (let version = 1; ; version++) {
    const [seat, cmd] = JSON.parse(kernel.nextBot(state)) || [0, JSON.parse(kernel.botCommand(state, 0))];
    const next = JSON.parse(kernel.applyRoom(state, seat, JSON.stringify(cmd), String(10000 + version * 30)));
    const values = {id, expectedVersion:version - 1, state:next.state, version, nonce:String(version), ...service.sessionEntry(state, next)};
    assert.equal(next.outcome, 'accepted');
    passes += JSON.parse(values.entry).SessionEvents.publicPasses?.length || 0;
    if (seat === 0 && next.view.practice.steps.at(-1).passed) assert.equal(next.savePractice, false);
    if (next.savePractice) saved++;
    const finished = next.view.status === 'finished';
    if (finished) {
      assert.equal(await service.store.system({...values, expectedVersion:0, nonce:'lost'}), false);
      assert.equal(await snapshots(), 60);
    }
    assert.ok(await service.store.command({...values, seat, commandId:cmd.commandId, intentHash:cmd.commandId, response:JSON.stringify(next.view)}));
    state = next.state;
    if (saved === 61 && next.savePractice) {
      assert.equal(await snapshots(), 60);
      assert.equal(await service.store.practiceBefore(id, 0), null);
      const rewind = {commandId:'old', expectedVersion:version, action:{kind:'rewindPractice',step:0}};
      const denied = JSON.parse(kernel.applyRoom(state, 0, JSON.stringify(rewind), '60000'));
      assert.match(denied.errorMessage, /快照已清理/);
    }
    if (finished) {
      assert.ok(saved > 60 && passes > 0);
      assert.equal(await snapshots(), 0);
      const rows = await h.db().prepare(`SELECT count(json_type(entry,'$.SessionEvents.events')) AS events,
        sum(json_array_length(entry,'$.SessionEvents.publicPasses')) AS passes FROM journal`).first();
      assert.deepEqual(rows, { events:version, passes });
      break;
    }
  }
});
