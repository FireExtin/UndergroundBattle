import { catalog as currentKernelCatalog } from '../../rust-game-wasm/tests/current-kernel.mjs';
import test from 'node:test';
import assert from 'node:assert/strict';
import {catalog as currentCatalog} from '../../rust-game-wasm/tests/current-kernel.mjs';
import {harness} from './worker.mjs';

for(const societyId of ['MSJC05'])test(`XQ23 in ${societyId} enters with a named complete deck, exposes six-card start and preserves it after D1 reopen`,async t=>{
  const h=await harness(t),api=h.api;
  const catalog=(await api('/api/catalog')).body;for(const key of ['rulesVersion','cardPoolVersion','engineVersion'])assert.equal(catalog[key],currentCatalog[key]);
  assert.equal(catalog.cards.length,currentCatalog.cards.length);
  assert.deepEqual(catalog.societies, currentKernelCatalog.societies);
  assert.deepEqual(catalog.societies.map(s=>s.id).sort(),currentCatalog.societies.map(s=>s.id).sort());
  const draft=(id,count=50)=>{
    const society=catalog.societies.find(c=>c.id===id);let left=count-3;const cards=[{cardId:'XQ23',count:3}];
    for(const card of catalog.cards.filter(c=>c.id!=='XQ23'&&c.color===society.color&&['character','spell','attachment'].includes(c.kind))) {
      if(cards.some(row=>catalog.cards.find(c=>c.id===row.cardId)?.name===card.name))continue;
      const n=Math.min(left,card.deckCopyLimit??left);if(n)cards.push({cardId:card.id,count:n});left-=n;
    }
    assert.equal(left,0);if(count<50)cards.push({cardId:'JC125',count:50-count});
    return {id:`named-${id}`,name:`已命名的${society.name}`,description:'完整牌组入桌快照，本地测试',societyId:id,cards,
      rulesVersion:catalog.rulesVersion,cardPoolVersion:catalog.cardPoolVersion,engineVersion:catalog.engineVersion,updatedAt:'2026-10-19T00:00:00.000Z'};
  };
  assert.equal((await api('/api/rooms',{name:'不合法',mode:'teams',deckDraft:draft(societyId,24),requestId:crypto.randomUUID()})).status,400);
  const create={name:'甲',mode:'teams',deckDraft:draft(societyId),requestId:crypto.randomUUID()};
  const initial=await api('/api/rooms',create);assert.equal(initial.status,200);assert.deepEqual(await api('/api/rooms',create),initial);
  const other=societyId;const expected=[societyId,other,societyId,other];const sessions=[initial.body];
  for(let seat=1;seat<4;seat++) {
    const body={name:`玩家${seat}`,inviteCode:initial.body.inviteCode,deckDraft:draft(expected[seat]),requestId:crypto.randomUUID()};
    const joined=await api('/api/rooms/join',body);assert.equal(joined.status,200);assert.deepEqual(await api('/api/rooms/join',body),joined);sessions.push(joined.body);
  }
  const route=(seat,op)=>`/api/rooms/${sessions[seat].roomId}/${op}`;
  const views=async()=>{const all=[];for(let seat=0;seat<4;seat++){const r=await api(route(seat,'state'),null,sessions[seat]);assert.equal(r.status,200);all.push(r.body);}return all;};
  let all=await views(),last;
  for(let seat=0;seat<4;seat++) {
    assert(all[seat].societyZones.every(z=>z.card===null));
    assert.equal(all[seat].yourDeck.cards.find(c=>c.cardId==='XQ23').count,3);
    assert.equal(all[seat].yourDeck.name,draft(expected[seat]).name);assert.equal(all[seat].yourDeck.societyId,expected[seat]);
    const command={commandId:crypto.randomUUID(),expectedVersion:all[seat].version,action:{kind:'game',action:{kind:'ready'}}};
    const result=await api(route(seat,'commands'),command,sessions[seat]);assert.equal(result.status,200);last={seat,command,result};all=await views();
  }
  const start=await api(route(0,'commands'),{commandId:crypto.randomUUID(),expectedVersion:all[0].version,action:{kind:'game',action:{kind:'start'}}},sessions[0]);assert.equal(start.status,200);
  all=await views();
  assert.deepEqual(all[0].players.map(p=>p.handCount),[6,6,6,6]);
  for(let viewer=0;viewer<4;viewer++) {
    assert.equal(all[viewer].yourDeck.societyId,expected[viewer]);
    assert.equal(all[viewer].yourDeck.name,draft(expected[viewer]).name);
    assert.equal(all[viewer].societyZones.length,4);
    assert.deepEqual(all[viewer].societyZones.map(z=>z.card.cardId),expected);
    all[viewer].societyZones.forEach((z,seat)=>{assert.equal(z.card.owner,`p${seat}`);assert.equal(z.card.controller,`p${seat}`);});
  }
  const opaque=(await h.store().room(initial.body.roomId)).state;
  await h.reopen();
  assert.equal((await h.store().room(initial.body.roomId)).state,opaque);
  for (const [seat, v] of (await views()).entries()) assert.deepEqual(v, {...all[seat], serverNowMs:v.serverNowMs});
  assert.deepEqual(await api(route(last.seat,'commands'),last.command,sessions[last.seat]),last.result);
  assert.deepEqual(await api('/api/rooms',create),initial);
  assert.equal((await h.store().room(initial.body.roomId)).state,opaque);
  t.diagnostic(JSON.stringify({societyId,ordinaryEntryOnly:true,players:4,startingHands:[6,6,6,6],namedSnapshotsAndOriginalReceiptsRestored:true,localSyntheticDatabaseRetained:true}));
});
