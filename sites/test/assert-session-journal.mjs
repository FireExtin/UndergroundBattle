import assert from 'node:assert/strict';
import { publicPassRecord } from '../src/pass-history.mjs';

export function assertSessionJournal(raw, events, message) {
  const entry = JSON.parse(raw);
  assert.deepEqual(Object.keys(entry), ['SessionEvents'], message);
  const session = entry.SessionEvents;
  assert.deepEqual(Object.keys(session).sort(), session.publicPasses ? ['events','publicPasses'] : ['events'], message);
  assert.deepEqual(session.events, events, message);
  if (session.publicPasses) {
    assert(session.publicPasses.length > 0 && session.publicPasses.length <= 5, message);
    for (const record of session.publicPasses) assert.deepEqual(publicPassRecord(record, record.version), record, message);
  }
}
