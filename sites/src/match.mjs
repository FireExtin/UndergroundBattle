import { digest, HttpError, secure } from './service.mjs';

const error = (status, message) => new HttpError(status, message, undefined, 'match_error');
const seatToken = ticket => digest('seat:' + ticket);
async function row(store, hash) {
  const result = await store.stmt('SELECT * FROM match_tickets WHERE ticket_hash=?', hash).first();
  if (!result) throw error(404, '排队票据不存在');
  return result;
}

export async function enqueue({ store, kernel, now }, body) {
  const ticket = body.ticket === undefined ? secure(32) : body.ticket;
  if (typeof ticket !== 'string' || !/^[0-9a-f]{64}$/.test(ticket)) throw error(400, '排队票据格式无效');
  let entrant;
  try { entrant = kernel.matchEntrant(JSON.stringify(body), BigInt('0x' + ticket.slice(0, 16)).toString()); }
  catch (e) { throw error(400, String(e)); }
  const hash = await digest(ticket), bots = Number(body.allowBots);
  const result = await store.stmt('INSERT INTO match_tickets(ticket_hash,token_hash,mode,entrant,allow_bots,bot_after_seconds,created_ms) VALUES(?,?,?,?,?,?,?) ON CONFLICT(ticket_hash) DO NOTHING',
    hash, await digest(await seatToken(ticket)), body.mode, entrant, bots, body.botAfterSeconds, now()).run();
  if (!result.meta.changes) {
    const original = await row(store, hash);
    if (original.mode !== body.mode || original.entrant !== entrant || original.allow_bots !== bots || original.bot_after_seconds !== body.botAfterSeconds)
      throw error(409, '此票据已用于另一排队请求');
  }
  return { ticket };
}

async function allocate({ store, kernel }, mode, group) {
  const id = secure(12), invite = secure(6).toUpperCase();
  const { state } = JSON.parse(kernel.matchedRoom(id, invite, mode,
    '[' + group.map(p => p.entrant).join(',') + ']', BigInt('0x' + secure(8)).toString()));
  const hashes = group.map(p => p.ticket_hash);
  // The room, credentials and ticket assignments commit together only if every selected ticket is still queued.
  const batch = [store.stmt(`INSERT INTO rooms(id,invite,initial_state,state,version,attempt_nonce)
    SELECT ?,?,?,?,0,? WHERE (SELECT COUNT(*) FROM match_tickets WHERE room_id IS NULL AND ticket_hash IN (${hashes.map(() => '?').join(',')}))=?`,
    id, invite, state, state, secure(16), ...hashes, group.length)];
  for (const [seat, p] of group.entries()) {
    batch.push(store.stmt('INSERT INTO seats(room_id,seat,token_hash) SELECT id,?,? FROM rooms WHERE id=?', seat, p.token_hash, id),
      store.stmt('UPDATE match_tickets SET room_id=?,seat=? WHERE ticket_hash=? AND EXISTS(SELECT 1 FROM rooms WHERE id=?)', id, seat, p.ticket_hash, id));
  }
  await store.db.batch(batch);
}

export async function matchStatus(service, ticket, fill) {
  const { store } = service, hash = await digest(ticket);
  let mine = await row(store, hash);
  if (!mine.room_id) {
    const now = service.now(), waitedSeconds = Math.max(0, Math.floor((now - mine.created_ms) / 1000));
    if (fill && waitedSeconds < 15) throw error(400, '排队满15秒后可立即补位');
    const capacity = mine.mode === 'teams' ? 4 : 2;
    const queue = mine.allow_bots && mine.bot_after_seconds === 0 ? [mine] :
      (await store.stmt('SELECT * FROM match_tickets WHERE mode=? AND room_id IS NULL AND (allow_bots=0 OR bot_after_seconds>0) ORDER BY rowid LIMIT ?',
        mine.mode, capacity).all()).results;
    const group = queue.length === capacity ? queue :
      queue.filter(p => (fill && hash === p.ticket_hash) || (p.allow_bots && now >= p.created_ms + p.bot_after_seconds * 1000));
    if (!group.length) return { status: 'queued', count: queue.length, capacity, waitedSeconds };
    await allocate(service, mine.mode, group);
    mine = await row(store, hash);
    if (!mine.room_id) {
      const count = await store.stmt('SELECT COUNT(*) AS count FROM (SELECT 1 FROM match_tickets WHERE mode=? AND room_id IS NULL AND (allow_bots=0 OR bot_after_seconds>0) LIMIT ?)', mine.mode, capacity).first('count');
      return { status: 'queued', count, capacity, waitedSeconds };
    }
  }
  const room = await store.room(mine.room_id);
  const view = await service.publicView(service.view(room.state, mine.seat));
  return { status: 'matched', roomId: room.id, inviteCode: room.invite, token: await seatToken(ticket), seat: mine.seat, view };
}

export async function cancelMatch({ store }, ticket) {
  const hash = await digest(ticket);
  const result = await store.stmt('DELETE FROM match_tickets WHERE ticket_hash=? AND room_id IS NULL', hash).run();
  if (!result.meta.changes) {
    await row(store, hash);
    throw error(409, '已经入席，请领取座位');
  }
  return { status: 'cancelled' };
}
