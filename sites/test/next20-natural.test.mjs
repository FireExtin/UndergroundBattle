import test from 'node:test';
import assert from 'node:assert/strict';
import {harness} from './worker.mjs';

test('unwrapped production Worker admits all three cards through public create join start and resumes after cold reopen',async t=>{
 const h=await harness(t),api=h.api;
 const {rulesVersion,cardPoolVersion,engineVersion}=(await api('/api/catalog')).body;
 const draft={id:'public',name:'公开组牌',description:'',societyId:null,rulesVersion,cardPoolVersion,engineVersion,updatedAt:'',
   cards:[{cardId:'BQ034',count:1},{cardId:'CQ25',count:1},{cardId:'XG25',count:1},{cardId:'JC125',count:47}]};
 const host=await api('/api/rooms',{requestId:crypto.randomUUID(),name:'Production P0',mode:'duel',deckDraft:draft});assert.equal(host.status,200);
 const guest=await api('/api/rooms/join',{requestId:crypto.randomUUID(),name:'Production P1',inviteCode:host.body.inviteCode,deckDraft:draft});assert.equal(guest.status,200);
 const sessions=[host.body,guest.body];let version=guest.body.view.version,n=0;
 const send=async(seat,action)=>{const command={commandId:crypto.randomUUID(),expectedVersion:version,action},response=await api(`/api/rooms/${host.body.roomId}/commands`,command,sessions[seat]);assert.equal(response.status,200);version=response.body.version;
  assert.deepEqual(await api(`/api/rooms/${host.body.roomId}/commands`,command,sessions[seat]),response);n++;return response.body;};
 for(let seat=0;seat<2;seat++)await send(seat,{kind:'game',action:{kind:'ready'}});
 const start=await send(0,{kind:'game',action:{kind:'start'}});assert.equal(start.status,'playing');
 const pause=await send(0,{kind:'pauseRoom'});assert(pause.pause);const stored=await h.store().room(host.body.roomId);await h.reopen();assert.deepEqual(await h.store().room(host.body.roomId),stored);
 const resumed=await send(0,{kind:'resumeRoom'});assert.equal(resumed.pause,undefined);assert.equal(resumed.status,'playing');
 for(let seat=0;seat<2;seat++)assert.equal((await api(`/api/rooms/${host.body.roomId}/state`,null,sessions[seat])).status,200);
 t.diagnostic(JSON.stringify({productionBundleUnwrapped:true,publicCreateJoinStart:true,cards:['BQ034','CQ25','XG25'],realRandomSeed:true,commandReceipts:n,coldReopens:1}));
});
