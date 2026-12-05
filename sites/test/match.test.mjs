// Exercise the same public contract against the Native HTTP host and workerd/D1.
import test from 'node:test';
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { createServer } from 'node:net';
import { mkdtempSync, readdirSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';
import { Miniflare, convertV4MiniflareOptions } from 'miniflare';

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
  const practice = await join('独自陪练', { allowBots: true, botAfterSeconds: 0 });
  const solo = (await call(practice)).body;
  assert.deepEqual(solo.view.players.map(p => !!p.isBot), [false,true,true,true]);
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

async function matchWorker(t, entry) {
  const dir = path.dirname(entry);
  const options = now => convertV4MiniflareOptions({ name:'match-api', cf:false, compatibilityDate:'2026-10-02',
    modulesRoot:dir, bindings:{ LOCAL_TEST_CLOCK_MS:String(now) }, d1Databases:{ DB:'match-api' }, modules:[{type:'ESModule',path:entry},
      ...readdirSync(dir).filter(f => f.endsWith('.wasm')).map(f => ({type:'CompiledWasm',path:path.join(dir,f)}))] });
  const worker = new Miniflare(options(1000));
  t.after(() => worker.dispose());
  const db = await worker.getD1Database('DB');
  for (const file of readdirSync('drizzle').filter(f => f.endsWith('.sql')).sort())
    for (const sql of readFileSync('drizzle/' + file,'utf8').split('--> statement-breakpoint').filter(s => s.trim())) await db.prepare(sql).run();
  return { worker, setTime: now => worker.setOptions(options(now)) };
}

test('matching, cancellation, timed bot seats and host commands share one HTTP contract', async t => {
  const { worker } = await matchWorker(t, path.resolve('dist/server/index.js'));
  const socket = createServer().listen(0,'127.0.0.1'); await once(socket,'listening');
  const port = socket.address().port; await new Promise(resolve => socket.close(resolve));
  const native = spawn(path.resolve(process.env.CARGO_TARGET_DIR || '../.build-cache/target','debug/hegemony-server'), [], {
    env:{...process.env,PORT:String(port),HEGEMONY_DB:path.join(mkdtempSync(path.join(tmpdir(),'native-match-')),'room.db')}, stdio:'ignore' });
  t.after(() => native.kill());
  const url = 'http://127.0.0.1:' + port;
  for (let i=0; i<100; i++) {
    if (await fetch(url + '/api/health').then(r => r.ok, () => false)) break;
    await delay(50);
  }
  await Promise.all([contract((p,o) => fetch(url + p,o)),contract((p,o) => worker.dispatchFetch('http://localhost' + p,o))]);
});

test('a poll skips a stale ticket and removes it after 120 seconds', async t => {
  const { worker, setTime } = await matchWorker(t, process.env.CURRENT_CLOCK_WORKER || path.resolve('dist/current-clock/worker.js'));
  const { call, join } = matchApi((p,o) => worker.dispatchFetch('http://localhost' + p,o));
  const stale = await join('离席', { mode: 'duel' });
  const live = await join('在线', { mode: 'duel' });
  const poll = async now => {
    await setTime(now);
    const { body } = await call(live);
    assert.deepEqual([body.status, body.count], ['queued', 1]);
  };
  await poll(31_000);
  await poll(121_000);
  const db = await worker.getD1Database('DB');
  assert.equal(await db.prepare('SELECT COUNT(*) AS n FROM match_tickets').first('n'), 2);
  await poll(121_001);
  assert.equal((await call(stale)).status, 404);
});
