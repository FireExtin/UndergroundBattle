// D1 alone arbitrates room writes. No isolate-local mutex or authoritative cache.
export class RoomStore {
  constructor(db, now = Date.now) { this.db = db; this.now = now; }
  cleanup(now) {
    return this.stmt(`DELETE FROM rooms WHERE id IN (SELECT id FROM rooms WHERE updated_ms>0 AND updated_ms<?
      AND json_extract(state,'$.game.status') IN ('finished','lobby') ORDER BY updated_ms LIMIT 4)`, now - 30 * 86400000);
  }
  stmt(sql, ...args) { return this.db.prepare(sql).bind(...args); }
  room(id) { return this.stmt('SELECT * FROM rooms WHERE id=?', id).first(); }
  version(id) { return this.stmt('SELECT version FROM rooms WHERE id=?', id).first(); }
  byInvite(invite) { return this.stmt('SELECT * FROM rooms WHERE invite=?', invite).first(); }
  seat(id, hash) { return this.stmt('SELECT seat FROM seats WHERE room_id=? AND token_hash=?', id, hash).first(); }
  receipt(id, commandId) {
    return this.stmt('SELECT intent_hash,response FROM commands WHERE room_id=? AND command_id=?', id, commandId).first();
  }
  async journal(id, version) {
    const rows = await this.stmt('SELECT entry FROM journal WHERE room_id=? AND version<=? ORDER BY version', id, version).all();
    return rows.results.map(row => row.entry);
  }
  async botTraces(id, version) {
    const rows = await this.stmt(`SELECT json_extract(entry,'$.SessionEvents.botTrace') AS trace FROM journal
      WHERE room_id=?1 AND version<=?2 AND json_type(entry,'$.SessionEvents.botTrace')='object'
      AND version>coalesce((SELECT max(j.version) FROM journal j, json_each(j.entry,'$.SessionEvents.events') e
        WHERE j.room_id=?1 AND j.version<=?2 AND json_extract(e.value,'$.Command.command.action.action.kind')='restart'),0)
      ORDER BY version`, id, version).all();
    return rows.results.map(row => JSON.parse(row.trace));
  }
  async publicPasses(id, version) {
    // Metadata is committed in the existing journal CAS transaction. Older rows
    // remain unchanged; no schema migration or opaque-state rewrite is needed.
    const rows = await this.stmt("SELECT version,coalesce(json_extract(entry,'$.SessionEvents.publicPasses'),json_extract(entry,'$.Command.publicPasses')) AS events FROM journal WHERE room_id=? AND version<=? AND (json_type(entry,'$.SessionEvents.publicPasses')='array' OR json_type(entry,'$.Command.publicPasses')='array') ORDER BY version DESC LIMIT 50", id, version).all();
    return rows.results.reverse().flatMap(row => JSON.parse(row.events).map(record => ({ record, version: row.version }))).slice(-50);
  }
  entryReceipt(requestHash) { return this.stmt('SELECT intent_hash,response FROM entry_receipts WHERE request_hash=?', requestHash).first(); }
  async create({ id, invite, state, nonce, tokenHash, requestHash, intentHash, response }) {
    const now = this.now();
    await this.db.batch([
      this.cleanup(now),
      this.stmt('INSERT INTO rooms(id,invite,initial_state,state,version,attempt_nonce,updated_ms) VALUES(?,?,?,?,0,?,?)', id, invite, state, state, nonce, now),
      this.stmt('INSERT INTO seats(room_id,seat,token_hash) VALUES(?,0,?)', id, tokenHash),
      this.stmt('INSERT INTO entry_receipts(request_hash,intent_hash,response,room_id) VALUES(?,?,?,?)', requestHash, intentHash, response, id),
    ]);
  }
  async join({ id, expectedVersion, state, version, nonce, seat, tokenHash, requestHash, intentHash, response, entry }) {
    const result = await this.db.batch([
      this.stmt('UPDATE rooms SET state=?,version=?,attempt_nonce=?,updated_ms=? WHERE id=? AND version=? AND NOT EXISTS(SELECT 1 FROM entry_receipts WHERE request_hash=?)',
        state, version, nonce, this.now(), id, expectedVersion, requestHash),
      this.stmt('INSERT INTO seats(room_id,seat,token_hash) SELECT id,?,? FROM rooms WHERE id=? AND version=? AND attempt_nonce=?', seat, tokenHash, id, version, nonce),
      this.stmt('INSERT INTO journal(room_id,version,entry) SELECT id,?,? FROM rooms WHERE id=? AND version=? AND attempt_nonce=?', version, entry, id, version, nonce),
      this.stmt('INSERT INTO entry_receipts(request_hash,intent_hash,response,room_id) SELECT ?,?,?,id FROM rooms WHERE id=? AND version=? AND attempt_nonce=?', requestHash, intentHash, response, id, version, nonce),
    ]);
    // Triggers on rooms (e.g. retire_receipts) add to D1 meta.changes; > 0 proves the PK CAS matched.
    return result[0].meta.changes > 0;
  }
  async practiceBefore(id, step) {
    const row = await this.stmt("SELECT json_extract(entry,'$.SessionEvents.practiceBefore') AS state FROM journal WHERE room_id=? AND version=?", id, step + 1).first();
    return row?.state;
  }
  prunePractice(id, version, nonce, through) {
    return through === undefined ? [] : [this.stmt(`UPDATE journal SET entry=json_remove(entry,'$.SessionEvents.practiceBefore')
      WHERE room_id=? AND version<=? AND json_type(entry,'$.SessionEvents.practiceBefore') IS NOT NULL
      AND EXISTS (SELECT 1 FROM rooms WHERE id=? AND version=? AND attempt_nonce=?)`, id, through, id, version, nonce)];
  }
  async command({ id, seat, commandId, intentHash, expectedVersion, state, version, nonce, response, entry, rewind, pruneThrough }) {
    const result = await this.db.batch([
      this.stmt('UPDATE rooms SET state=?,version=?,attempt_nonce=?,updated_ms=? WHERE id=? AND version=? AND NOT EXISTS(SELECT 1 FROM commands WHERE room_id=? AND command_id=?)',
        state, version, nonce, this.now(), id, expectedVersion, id, commandId),
      // The same winning CAS retires abandoned snapshots, passes and receipts. Keep IDs reserved.
      ...(rewind === undefined ? [] : [
        this.stmt('DELETE FROM journal WHERE room_id=? AND version>? AND EXISTS (SELECT 1 FROM rooms WHERE id=? AND version=? AND attempt_nonce=?)',
          id, rewind, id, version, nonce),
        this.stmt("UPDATE commands SET response='null' WHERE room_id=? AND version>? AND EXISTS (SELECT 1 FROM rooms WHERE id=? AND version=? AND attempt_nonce=?)",
          id, rewind, id, version, nonce),
      ]),
      ...this.prunePractice(id, version, nonce, pruneThrough),
      this.stmt('INSERT INTO journal(room_id,version,entry) SELECT id,?,? FROM rooms WHERE id=? AND version=? AND attempt_nonce=?', version, entry, id, version, nonce),
      this.stmt('INSERT INTO commands(room_id,seat,command_id,intent_hash,response,version) SELECT id,?,?,?,?,? FROM rooms WHERE id=? AND version=? AND attempt_nonce=?',
        seat, commandId, intentHash, response, version, id, version, nonce),
    ]);
    return result[0].meta.changes > 0;
  }
  async system({ id, expectedVersion, state, version, nonce, entry, pruneThrough }) {
    const result = await this.db.batch([
      this.stmt('UPDATE rooms SET state=?,version=?,attempt_nonce=?,updated_ms=? WHERE id=? AND version=?',
        state, version, nonce, this.now(), id, expectedVersion),
      ...this.prunePractice(id, version, nonce, pruneThrough),
      this.stmt('INSERT INTO journal(room_id,version,entry) SELECT id,?,? FROM rooms WHERE id=? AND version=? AND attempt_nonce=?',
        version, entry, id, version, nonce),
    ]);
    return result[0].meta.changes > 0;
  }
}
