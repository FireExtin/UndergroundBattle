import { digest, HttpError, secure } from './service.mjs';

const error = (status, message) => new HttpError(status, message, undefined, 'match_error');
const seatToken = ticket => digest('seat:' + ticket);
const activeMs = 20_000;
const activeQueue = 'FROM match_tickets WHERE mode=? AND room_id IS NULL AND seen_ms>=? AND (allow_bots=0 OR bot_after_seconds>0)';
async function row(store, hash, seenMs) {
  const statement = seenMs === undefined ? store.stmt('SELECT * FROM match_tickets WHERE ticket_hash=?', hash) :
    store.stmt('UPDATE match_tickets SET seen_ms=? WHERE ticket_hash=? RETURNING *', seenMs, hash);
  const result = await statement.first();
  if (!result) throw error(404, '排队票据不存在');
  return result;
}

export async function enqueue({ store, kernel, now }, body) {
  const ticket = body.ticket === undefined ? secure(32) : body.ticket;
  if (typeof ticket !== 'string' || !/^[0-9a-f]{64}$/.test(ticket)) throw error(400, '排队票据格式无效');
  let entrant;
  try { entrant = kernel.matchEntrant(JSON.stringify(body), BigInt('0x' + ticket.slice(0, 16)).toString()); }
  catch (e) { throw error(400, String(e)); }
  const hash = await digest(ticket), bots = Number(body.allowBots), created = now();
  const result = await store.stmt('INSERT INTO match_tickets(ticket_hash,token_hash,mode,entrant,allow_bots,bot_after_seconds,created_ms,seen_ms) VALUES(?,?,?,?,?,?,?,?) ON CONFLICT(ticket_hash) DO NOTHING',
    hash, await digest(await seatToken(ticket)), body.mode, entrant, bots, body.botAfterSeconds, created, created).run();
  if (!result.meta.changes) {
    const original = await row(store, hash);
    if (original.mode !== body.mode || original.entrant !== entrant || original.allow_bots !== bots || original.bot_after_seconds !== body.botAfterSeconds)
      throw error(409, '此票据已用于另一排队请求');
  }
  return { ticket };
}

function seatAssignments({ store, kernel }, mode, group, now) {
  const id = secure(12), invite = secure(6).toUpperCase();
  const { state } = JSON.parse(kernel.matchedRoom(id, invite, mode,
    '[' + group.map(p => p.entrant).join(',') + ']', BigInt('0x' + secure(8)).toString()));
  const hashes = group.map(p => p.ticket_hash);
  // Polls and cancellations can interleave before this batch claims the seats.
  const batch = [store.cleanup(now), store.stmt(`INSERT INTO rooms(id,invite,initial_state,state,version,attempt_nonce,updated_ms)
    SELECT ?,?,?,?,0,?,? WHERE (SELECT COUNT(*) FROM match_tickets WHERE room_id IS NULL AND seen_ms>=? AND ticket_hash IN (${hashes.map(() => '?').join(',')}))=?`,
    id, invite, state, state, secure(16), now, now - activeMs, ...hashes, group.length)];
  for (const [seat, p] of group.entries()) {
    const assigned = group.length === 1 ? (JSON.parse(p.entrant).my_seat ?? seat) : seat;
    batch.push(store.stmt('INSERT INTO seats(room_id,seat,token_hash) SELECT id,?,? FROM rooms WHERE id=?', assigned, p.token_hash, id),
      store.stmt('UPDATE match_tickets SET room_id=?,seat=? WHERE ticket_hash=? AND EXISTS(SELECT 1 FROM rooms WHERE id=?)', id, assigned, p.ticket_hash, id));
  }
  return batch;
}

export async function matchStatus(service, ticket, fill) {
  const { store } = service, hash = await digest(ticket), now = service.now();
  let mine = await row(store, hash, now);
  if (!mine.room_id) {
    const waitedSeconds = Math.max(0, Math.floor((now - mine.created_ms) / 1000));
    if (fill && waitedSeconds < 15) throw error(400, '排队满15秒后可立即补位');
    const capacity = mine.mode === 'teams' ? 4 : 2;
    const queue = mine.allow_bots && mine.bot_after_seconds === 0 ? [mine] :
      (await store.stmt(`SELECT * ${activeQueue} ORDER BY rowid LIMIT ?`, mine.mode, now - activeMs, capacity).all()).results;
    const group = queue.length === capacity ? queue :
      queue.filter(p => (fill && hash === p.ticket_hash) || (p.allow_bots && now >= p.created_ms + p.bot_after_seconds * 1000));
    const matchTime = service.now(), activeSince = matchTime - activeMs;
    const results = await store.db.batch([
      store.stmt('DELETE FROM match_tickets WHERE room_id IS NULL AND seen_ms<?', matchTime - 120_000),
      ...(group.length ? seatAssignments(service, mine.mode, group, matchTime) : []),
      store.stmt(`SELECT COUNT(*) AS count FROM (SELECT 1 ${activeQueue} LIMIT ?)`, mine.mode, activeSince, capacity),
    ]);
    if (group.length) mine = await row(store, hash);
    if (!mine.room_id) {
      const count = results.at(-1).results[0].count;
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
