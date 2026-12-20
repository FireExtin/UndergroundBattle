import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, readdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { Miniflare, convertV4MiniflareOptions } from 'miniflare';
import { RoomStore } from '../src/store.mjs';
import { digest } from '../src/service.mjs';
import { initSync, newGame, catalog as kernelCatalog } from '../generated/hegemony_wasm.js';


test('real workerd/WASM with D1 SQLite: concurrency, receipts, rollback and reopen', async t => {
  const persist = mkdtempSync(join(tmpdir(), 'hegemony-worker-d1-'));
  const options = convertV4MiniflareOptions({ name: 'hegemony-integration', resourcePersistencePath: persist, modules: [
    { type: 'ESModule', path: resolve('dist/server/index.js') },
    ...readdirSync('dist/server').filter(name => name.endsWith('.wasm')).map(name => ({ type: 'CompiledWasm', path: resolve('dist/server', name) })),
  ], compatibilityDate: '2026-10-02', d1Databases: { DB: 'hegemony-integration-db' } });
  let mf = new Miniflare(options);
  t.after(() => mf.dispose());
  let db = await mf.getD1Database('DB');
  const store = new RoomStore(db);
  for (const migration of readdirSync('drizzle').filter(name => name.endsWith('.sql')).sort()) {
    if (migration.startsWith('0003')) await db.prepare("INSERT INTO rooms VALUES('legacy','OLD','{}','{}',0,'old')").run();
    for (const sql of readFileSync('drizzle/' + migration, 'utf8').split('--> statement-breakpoint').filter(s => s.trim())) await db.prepare(sql).run();
  }
  assert.equal((await store.room('legacy')).updated_ms, 0);
  const durableView = value => ({ ...value, serverNowMs: undefined });
  const api = async (path, body, session) => {
    if (body?.action && !['game','beginResponse','passResponse','cancelAndPass','submitResponse','pauseRoom','resumeRoom'].includes(body.action.kind)) {
      body = { ...body, action: { kind: 'game', action: body.action } };
    }
    const response = await mf.dispatchFetch('http://localhost' + path, {
      method: body ? 'POST' : 'GET', headers: { ...(body ? { 'Content-Type': 'application/json' } : {}),
        ...(session ? { Authorization: 'Bearer ' + session.token } : {}) }, ...(body ? { body: JSON.stringify(body) } : {}) });
    const result = { status: response.status, body: response.status === 204 ? null : await response.json() };
    return result;
  };
  const counts = async id => {
    const rows = await db.batch(['seats', 'commands', 'journal'].map(table => db.prepare(`SELECT count(*) AS n FROM ${table} WHERE room_id=?`).bind(id)));
    return rows.map(r => r.results[0].n);
  };
  const key = () => crypto.randomUUID();
  const path = (session, action) => `/api/rooms/${session.roomId}/${action}`;
  try {
    const health = await api('/api/health'); assert.equal(health.body.transport, 'polling');
    const catalog = await api('/api/catalog');
    initSync({module: readFileSync(new URL('../generated/hegemony_wasm_bg.wasm', import.meta.url))});
    const expectedCatalog = JSON.parse(kernelCatalog());
    assert.deepEqual(catalog.body.cards, expectedCatalog.cards); for (const id of ['JC075','JC104','JZ31','JZ55','JZ49','JZ48','JC089','XQ40','XQ41','XQ45','JZ50','BQ104','XQ48','XQ37','JZ30','BQ028','BQ040','WM059','BQ078','JZ44','JZ45','WM062','JC054','JC044','JC066','JC041','XQ23','JC035']) assert(catalog.body.cards.some(c => c.id === id)); assert.equal(catalog.body.entryIdempotency, true); assert(catalog.body.cards.some(c => c.id === 'XQ18')); assert(catalog.body.cards.some(c => c.id === 'XQ24'));


    assert(catalog.body.cards.some(card => card.id === 'JC047'));
    assert(catalog.body.cards.some(card => card.id === 'JC007'));
    assert.equal(catalog.body.engineVersion, expectedCatalog.engineVersion);
    assert.equal(catalog.body.cardPoolVersion, expectedCatalog.cardPoolVersion);
    assert.equal(catalog.body.deckBuildRules.minimumCards, 50);
    assert.equal(catalog.body.cards.find(card => card.id === 'JC125').deckCopyLimit, null);
    // A missing request ID must not create an unrecoverable lobby/seat.
    const countAll = async () => (await db.batch(['rooms', 'seats', 'entry_receipts'].map(table =>
      db.prepare(`SELECT count(*) AS n FROM ${table}`)))).map(r => r.results[0].n);
    const entryCounts = await countAll();
    for (const requestId of [undefined, null, '', 'short', 'x'.repeat(129), 42, ' '.repeat(36)]) {
      assert.equal((await api('/api/rooms', { name: '缺请求ID', mode: 'duel', deckId: 'watchers', requestId })).status, 400);
      assert.equal((await api('/api/rooms/join', { name: '缺请求ID', inviteCode: 'UNKNOWN', deckId: 'watchers', requestId })).status, 400);
    }
    assert.deepEqual(await countAll(), entryCounts);
    const create = { name: '甲', mode: 'teams', deckId: 'responders', requestId: key() };
    const hosts = await Promise.all([api('/api/rooms', create), api('/api/rooms', create)]);
    assert.equal(hosts[0].status, 200); assert.equal(hosts[1].status, 200); assert.deepEqual(hosts[0].body, hosts[1].body);
    const host = hosts[0].body;
    assert.equal((await api(path(host, 'catalog'))).status, 401);
    assert.deepEqual((await api(path(host, 'catalog'), null, host)).body, catalog.body);
    const currentKeepers = catalog.body.decks.find(deck => deck.id === 'keepers');
    assert.equal(currentKeepers.cards.find(entry => entry.cardId === 'JC058').count, 3);
    assert.equal(currentKeepers.cards.find(entry => entry.cardId === 'JC125').count, 14);
    assert.equal((await api('/api/rooms', { ...create, name: '异意图' })).status, 409);
    const joins = [1, 2, 3].map(i => ({ inviteCode: host.inviteCode, name: String(i), deckId: 'responders', requestId: key() }));
    const joined = await Promise.all(joins.map(body => api('/api/rooms/join', body)));
    assert(joined.every(r => r.status === 200));
    const players = [host, ...joined.map(r => r.body)];
    assert.equal(new Set(players.map(s => s.seat)).size, 4);
    assert.deepEqual(await counts(host.roomId), [4, 0, 3]);
    const retryJoin = await api('/api/rooms/join', joins[0]); assert.deepEqual(retryJoin.body, joined[0].body);
    assert.equal((await api('/api/rooms/join', { ...joins[0], name: '不同' })).status, 409);
    assert.deepEqual(await counts(host.roomId), [4, 0, 3]);
    const unauthenticated = await api(path(host, 'state'));
    assert.equal(unauthenticated.status, 401); assert.equal(unauthenticated.body.error, 'invalid_seat_token');
    assert.equal((await api(path(host, 'state') + '?afterVersion=3', null, host)).status, 204);
    const original = { commandId: key(), expectedVersion: 3, action: { kind: 'ready' } };
    const identical = await Promise.all([api(path(host, 'commands'), original, host), api(path(host, 'commands'), original, host)]);
    assert(identical.every(r => r.status === 200)); assert.deepEqual(identical[0].body, identical[1].body);
    assert.deepEqual(await counts(host.roomId), [4, 1, 4]);
    assert.equal((await api(path(host, 'commands'), original)).status, 401);
    assert.equal((await api(path(host, 'commands'), { ...original, action: { kind: 'pass' } }, host)).status, 409);
    assert.equal((await api(path(host, 'commands'), original, players[1])).status, 409);
    const concurrent = await Promise.all(players.slice(1, 3).map(s => api(path(s, 'commands'),
      { commandId: key(), expectedVersion: 4, action: { kind: 'ready' } }, s)));
    assert.deepEqual(concurrent.map(r => r.status).sort(), [200, 409]);
    assert.deepEqual(await counts(host.roomId), [4, 2, 5]);
    const duelBody = { name: '末席测试', mode: 'duel', deckId: 'watchers', requestId: key() };
    const duel = (await api('/api/rooms', duelBody)).body;
    const lastSeatBody = { inviteCode: duel.inviteCode, name: '同一末席', deckId: 'responders', requestId: key() };
    const lastSeat = await Promise.all([api('/api/rooms/join', lastSeatBody), api('/api/rooms/join', lastSeatBody)]);
    assert(lastSeat.every(r => r.status === 200)); assert.deepEqual(lastSeat[0].body, lastSeat[1].body);
    assert.deepEqual(await counts(duel.roomId), [2, 0, 1]);
    // Test-only fresh lobby fixture; never mutate a live game's intermediate state.
    // The identical Rust WASM creates the maximum-u64 seed, kept opaque through D1 and Worker.
    const preciseId = 'f'.repeat(24), preciseToken = 'a'.repeat(64);
    const precise = JSON.parse(newGame(preciseId, 'U64MAXTEST', 'duel', '精度测试', 'watchers', '18446744073709551615'));
    assert(precise.state.includes('"seed":18446744073709551615')); assert(precise.state.includes('"random":18446744073709551615'));
    await store.create({ id: preciseId, invite: 'U64MAXTEST', state: precise.state, nonce: key(), tokenHash: await digest(preciseToken),
      requestHash: await digest(key()), intentHash: 'fixture', response: '{}' });
    const preciseSession = { roomId: preciseId, token: preciseToken };
    const preciseReady = await api(path(preciseSession, 'commands'), { commandId: key(), expectedVersion: 0, action: { kind: 'ready' } }, preciseSession);
    assert.equal(preciseReady.status, 200);
    const opaqueAfter = (await store.room(preciseId)).state;
    assert(opaqueAfter.includes('"seed":18446744073709551615')); assert(opaqueAfter.includes('"random":18446744073709551615'));
    // A mismatched identity must reject even a pre-existing entry or command receipt.
    const retired = { roomId: 'e'.repeat(24), token: 'e'.repeat(64) };
    await store.create({ id: retired.roomId, invite: 'RETIRED', state: '{"state_schema":3,"versions":{"engine":"retired","rules":"old","cardPool":"old"}}',
      nonce: key(), tokenHash: await digest(retired.token), requestHash: key(), intentHash: key(), response: '{}' });
    const gone = await api(path(retired, 'state'), null, retired);
    assert.equal((await api(path(retired, 'spectate?invite=RETIRED&afterVersion=0'))).status, 410);
    assert.equal((await api(path(retired, 'replay?invite=RETIRED'))).status, 410);
    assert.equal(gone.status, 410);
    assert.equal(gone.body.error, 'unsupported_room_version');
    assert.match(gone.body.message, /新建牌桌/);
    const draft = { id: 'cloud-draft-a', name: '云端自组', description: '复制预组后编辑', societyId: null,
      cards: [{ cardId: 'JC005', count: 3 }, { cardId: 'JC125', count: 47 }],
      rulesVersion: catalog.body.rulesVersion, cardPoolVersion: catalog.body.cardPoolVersion,
      engineVersion: catalog.body.engineVersion, updatedAt: '2026-10-02T16:00:00Z' };
    const customBody = { name: '构筑甲', mode: 'duel', deckDraft: draft, requestId: key() };
    const customCreates = await Promise.all([api('/api/rooms', customBody), api('/api/rooms', customBody)]);
    assert(customCreates.every(result => result.status === 200));
    assert.deepEqual(customCreates[0], customCreates[1]);
    const customHost = customCreates[0].body;
    const entries = cards => [...cards].sort((left, right) => left.cardId.localeCompare(right.cardId));
    assert.deepEqual(entries(customHost.view.yourDeck.cards), entries(draft.cards));
    assert.equal(customHost.view.players[0].deckName, draft.name);
    assert.equal((await api('/api/rooms', { ...customBody, deckDraft: { ...draft, name: '改变同请求意图' } })).status, 409);
    for (const invalidDraft of [
      { ...draft, cards: [{ cardId: 'JC125', count: 49 }] },
      { ...draft, cards: [{ cardId: 'unknown-source', count: 50 }] },
      { ...draft, cards: [{ cardId: 'JC058', count: 50 }] },
      { ...draft, societyId: 'unknown-society-source' },
      { ...draft, engineVersion: draft.engineVersion + '-retired' },
    ]) assert.equal((await api('/api/rooms', { ...customBody, deckDraft: invalidDraft, requestId: key() })).status, 400);
    const guestDraft = { ...draft, id: 'cloud-draft-b', name: '构筑乙卡组', cards: [{ cardId: 'JC125', count: 50 }] };
    const customJoinBody = { name: '构筑乙', inviteCode: customHost.inviteCode, deckDraft: guestDraft, requestId: key() };
    const customJoins = await Promise.all([api('/api/rooms/join', customJoinBody), api('/api/rooms/join', customJoinBody)]);
    assert(customJoins.every(result => result.status === 200)); assert.deepEqual(customJoins[0], customJoins[1]);
    const customGuest = customJoins[0].body;
    assert.deepEqual(customGuest.view.yourDeck.cards, guestDraft.cards);
    assert(!JSON.stringify(customGuest.view.players).includes('cards'));
    const frozenHostView = (await api(path(customHost, 'state'), null, customHost)).body;
    draft.cards[0].count += 1; // Editing the original browser draft cannot mutate the persisted copy.
    assert.deepEqual(durableView((await api(path(customHost, 'state'), null, customHost)).body), durableView(frozenHostView));
    const stale = await api(path(host, 'commands'), { commandId: key(), expectedVersion: 4, action: { kind: 'ready' } }, host);
    assert.equal(stale.status, 409); assert.equal(stale.body.view.version, 5);
    assert.deepEqual(await counts(host.roomId), [4, 2, 5]);
    const before = await db.prepare('SELECT * FROM rooms WHERE id=?').bind(host.roomId).first();
    const zero = await store.command({ id: host.roomId, seat: 0, commandId: key(), intentHash: 'fixture', expectedVersion: 4,
      state: before.state, version: 5, nonce: key(), response: '{}', entry: '{}' });
    assert.equal(zero, false); assert.deepEqual(await counts(host.roomId), [4, 2, 5]);
    assert.deepEqual(await db.prepare('SELECT * FROM rooms WHERE id=?').bind(host.roomId).first(), before);
    // A journal unique violation after a successful CAS must roll back that CAS.
    await db.prepare('INSERT INTO journal(room_id,version,entry) VALUES(?,6,?)').bind(host.roomId, '{}').run();
    await assert.rejects(store.command({ id: host.roomId, seat: 0, commandId: key(), intentHash: 'fixture', expectedVersion: 5,
      state: before.state, version: 6, nonce: key(), response: '{}', entry: '{}' }));
    assert.deepEqual(await db.prepare('SELECT * FROM rooms WHERE id=?').bind(host.roomId).first(), before);
    await db.prepare('DELETE FROM journal WHERE room_id=? AND version=6').bind(host.roomId).run();
    assert.deepEqual(await counts(host.roomId), [4, 2, 5]);
    const snapshot = (await api(path(host, 'state'), null, host)).body;
    assert.equal(snapshot.version, 5); assert(!('state' in snapshot)); assert(!('seed' in snapshot));
    await mf.dispose(); mf = new Miniflare(options); db = await mf.getD1Database('DB');
    assert.deepEqual(durableView((await api(path(customHost, 'state'), null, customHost)).body), durableView(frozenHostView));
    assert.deepEqual((await api('/api/rooms/join', customJoinBody)).body, customGuest);
    assert.deepEqual(durableView((await api(path(host, 'state'), null, host)).body), durableView(snapshot));
    assert.deepEqual((await api(path(host, 'commands'), original, host)).body, identical[0].body);
    assert.deepEqual(await counts(host.roomId), [4, 2, 5]);
    t.diagnostic('Provider emulation only; remote Cloudflare D1 acceptance is still required. Persisted at ' + persist);
  } finally { await mf.dispose(); }
});
