import sourcePool from '../../rust-game/data/cards.json' with {type:'json'};
import test from 'node:test';
import assert from 'node:assert/strict';
import {harness} from './worker.mjs';

test('public next20: playable decks and invalid create/join inputs, original receipts and D1 pause/reopen/resume',async t=>{
  const h=await harness(t),api=h.api;
  const catalog=(await api('/api/catalog')).body;
  assert.equal(catalog.cards.length,sourcePool.cards.length);assert.equal(catalog.cards.filter(c=>c.supported).length,sourcePool.cards.filter(c => c.supported !== false).length);
  const draft=()=>({id:'next20-public',name:'Public control',description:'local synthetic entry',societyId:null,
    cards:[...catalog.decks.find(d=>d.id==='watchers').cards,{cardId:'BQ033',count:1},{cardId:'BQ009',count:1},{cardId:'BQ001',count:1}],rulesVersion:catalog.rulesVersion,
    cardPoolVersion:catalog.cardPoolVersion,engineVersion:catalog.engineVersion,updatedAt:'2026-10-25T00:00:00Z'});
  const create={name:'Public P0',mode:'duel',deckDraft:draft(),requestId:crypto.randomUUID()};
  const created=await api('/api/rooms',create);assert.equal(created.status,200);assert.deepEqual(await api('/api/rooms',create),created);
  const counts=async()=>Promise.all(['rooms','seats','entry_receipts'].map(async table=>(await h.db().prepare(`SELECT COUNT(*) AS n FROM ${table}`).first()).n));
  const before=await counts(),original=(await h.store().room(created.body.roomId)).state;
  for(const id of ['BQ058','TK002','ZHJZ65']){
    const bad=draft();bad.cards.push({cardId:id,count:1});
    assert.equal((await api('/api/rooms',{...create,deckDraft:bad,requestId:crypto.randomUUID()})).status,400);
    assert.equal((await api('/api/rooms/join',{name:'Rejected',inviteCode:created.body.inviteCode,deckDraft:bad,requestId:crypto.randomUUID()})).status,400);
    assert.deepEqual(await counts(),before);assert.equal((await h.store().room(created.body.roomId)).state,original);
  }
  const joinBody={name:'Public P1',inviteCode:created.body.inviteCode,deckDraft:draft(),requestId:crypto.randomUUID()};
  const joined=await api('/api/rooms/join',joinBody);assert.equal(joined.status,200);assert.deepEqual(await api('/api/rooms/join',joinBody),joined);
  const sessions=[created.body,joined.body];const route=(seat,op)=>`/api/rooms/${sessions[seat].roomId}/${op}`;
  const views=async()=>Promise.all(sessions.map(async(session,seat)=>{const r=await api(route(seat,'state'),null,session);assert.equal(r.status,200);return r.body;}));
  let all=await views(),first;
  const command=async(seat,action)=>{
    const cmd={commandId:crypto.randomUUID(),expectedVersion:all[seat].version,action};
    const result=await api(route(seat,'commands'),cmd,sessions[seat]);assert.equal(result.status,200);first||={seat,cmd,result};all=await views();return {seat,cmd,result};
  };
  for(const seat of [0,1])await command(seat,{kind:'game',action:{kind:'ready'}});
  await command(0,{kind:'game',action:{kind:'start'}});
  for(let n=0;n<4;n++){
    const seat=all.findIndex(v=>v.pendingChoice);if(seat<0)break;
    await command(seat,{kind:'game',action:{kind:'choose',choiceId:all[seat].pendingChoice.id,selected:[]}});
  }
  await command(0,{kind:'pauseRoom'});assert(all.every(v=>v.pause));
  const state=(await h.store().room(created.body.roomId)).state,saved=all;
  await h.reopen();
  assert.equal((await h.store().room(created.body.roomId)).state,state);for (const [seat, v] of (await views()).entries()) assert.deepEqual(v, {...saved[seat], serverNowMs:v.serverNowMs});
  assert.deepEqual(await api('/api/rooms',create),created);
  assert.deepEqual(await api(route(first.seat,'commands'),first.cmd,sessions[first.seat]),first.result);
  assert.equal((await h.store().room(created.body.roomId)).state,state);
  await command(0,{kind:'resumeRoom'});assert(all.every(v=>!v.pause));
  t.diagnostic(JSON.stringify({publicAdmission:true,invalidCardsRejectedAtCreateAndJoin:3,originalEntryAndCommandReceipts:true,opaquePausedStateRestored:true,players:2}));
});
