import {loadCurrentFixture} from '../../tools/current-native-source.mjs';
// Actual local HTTP/workerd/WASM/D1; explicit current layouts, not live rooms.
import test from 'node:test';
import assert from 'node:assert/strict';
import {assertPublicView,assertSessionJournal} from './assert-session-journal.mjs';

import {harness} from './xq23-http-harness.mjs';
const fixture=loadCurrentFixture('xq23');

for(const scenario of fixture.scenarios)test(`XQ23 current HTTP ${scenario.name}`,async t=>{
  const h=await harness(t,scenario);let accepted=0,rejected=0,projections=0;
  const receipts=[];
  const viewAll=async views=>{for(let seat=0;seat<4;seat++){
    const result=await h.api('state',seat);assert.equal(result.status,200);assertPublicView(result.body,views[seat]);projections++;
  }};
  const before=await h.snapshot();await viewAll(scenario.initial.views);assert.deepEqual(await h.snapshot(),before);
  await h.reopen();await viewAll(scenario.initial.views);assert.deepEqual(await h.snapshot(),before);
  for(const row of scenario.steps) {
    assert.equal((await h.store().room(h.id)).state,row.state);
    const saved=await h.snapshot(),result=await h.api('commands',row.seat,row.command);
    if(row.expected.errorCode) {
      assert.equal(result.status,row.expected.errorCode==='invalid_action'?400:409);assert.equal(result.body.error,row.expected.errorCode);
      assertPublicView(result.body.view,row.expected.view);assert.deepEqual(await h.snapshot(),saved);rejected++;
    } else {
      assert.equal(result.status,200,JSON.stringify(result.body));assertPublicView(result.body,row.expected.view);
      receipts.push({row,body:result.body});accepted++;
    }
    assert.equal((await h.store().room(h.id)).state,row.expected.state);
    if(row.expected.changed) {
      const journal=await h.db().prepare('SELECT entry FROM journal WHERE room_id=? AND version=?').bind(h.id,row.expected.version).first();
      assertSessionJournal(journal.entry,row.expected.journal);
    }
    await viewAll(row.views);
    // Reopen every accepted command: paid response frames,
    // pause/resume and post-resolution state all cross real D1 reopen.
    if(!row.expected.errorCode){await h.reopen();await viewAll(row.views);}
  }
  const final=await h.snapshot();assert.equal(final.commands.length,accepted);
  await h.reopen();
  for(const {row,body}of receipts) {
    const retry=await h.api('commands',row.seat,row.command);assert.equal(retry.status,200);assert.deepEqual(retry.body,body);
    assert.deepEqual(await h.snapshot(),final);
  }
  t.diagnostic(JSON.stringify({scenario:scenario.name,reference:'compiler-bound current',accepted,rejected,projections,
    originalReceiptsAfterReopen:true,opaqueStatesAndJournalsEqual:true,localSyntheticDatabaseRetained:true}));
});
