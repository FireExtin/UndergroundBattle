// One normal legal-input smoke client from a fresh two-player lobby to terminal.
// It controls two synthetic seats through their own public views; it is not a
// product Bot, browser playtest, card-batch acceptance or archive-boundary probe.
import test from 'node:test';
import assert from 'node:assert/strict';
import {digest} from '../src/service.mjs';
import {kernel,catalog} from '../../rust-game-wasm/tests/current-kernel.mjs';
import {harness} from './worker.mjs';
const seeded=JSON.parse(kernel.newGame('95000000000000000000abcd','95ABCD','duel','Normal0','hunters','18446744073709551520'));
const joined=JSON.parse(kernel.joinGame(seeded.state,'Normal1','hunters'));
const definitions=new Map(catalog.cards.map(c=>[c.id,c]));
function choiceAction(choice){
 const base={kind:'choose',choiceId:choice.id};
 if(choice.kind==='investigation'||choice.kind==='order')return{...base,top:choice.options.map(o=>o.id),bottom:[]};
 if(choice.kind==='bottom')return{...base,bottom:choice.options.map(o=>o.id)};
 if(choice.kind==='damage'){
  let remaining=choice.amount;const allocations={};
  for(const option of choice.options){
   const card=definitions.get(option.card?.cardId),printed=(card?.text||'').match(/护卫\s*([0-9]+)/);
   const guard=printed?Number(printed[1]):0,assigned=Math.min(remaining,guard);
   if(assigned){allocations[option.id]=assigned;remaining-=assigned;}
  }
  if(remaining)allocations[choice.options[0].id]=(allocations[choice.options[0].id]||0)+remaining;
  return{...base,allocations};
 }
 return{...base,selected:choice.options.slice(0,choice.min||0).map(o=>o.id)};
}
test('current normal legal HTTP game reaches terminal from a fresh lobby',async t=>{
 const h=await harness(t),id=joined.view.roomId,sessions=[{token:'1'.repeat(64)},{token:'2'.repeat(64)}];
 await h.store().create({id,invite:joined.view.inviteCode,state:joined.state,nonce:crypto.randomUUID(),
   tokenHash:await digest(sessions[0].token),requestHash:crypto.randomUUID(),intentHash:'duel',response:'{}'});
 await h.db().prepare('UPDATE rooms SET version=? WHERE id=?').bind(joined.version,id).run();
 await h.db().prepare('INSERT INTO seats(room_id,seat,token_hash) VALUES(?,1,?)').bind(id,await digest(sessions[1].token)).run();
 const api=(op,seat,body)=>h.api(`/api/rooms/${id}/${op}`,body,sessions[seat]);
 const publicLog = [];
 let views,ended=false;
 for(let i=0;i<2500;i++){
  views=await Promise.all([0,1].map(async s=>{const r=await api('state',s);assert.equal(r.status,200);return r.body;}));
  const lastVersion = publicLog.at(-1)?.version ?? -1;
  publicLog.push(...views[0].log.filter(entry => entry.version > lastVersion));
  if(views[0].status==='finished'){ended=true;break;}
  for (const view of views) assert(!Object.hasOwn(view, 'chronicle'));
  let seat=views.findIndex(v=>v.pendingChoice),action;
  if(seat>=0)action={kind:'game',action:choiceAction(views[seat].pendingChoice)};
  else{
   seat=views.findIndex(v=>v.responseWindow?.members.some(m=>m.playerId===v.you&&m.status==='undecided'));
   if(seat>=0)action={kind:'passResponse',windowId:views[seat].responseWindow.id};
   else{
    const priorities=['start','ready','deploy','asset','pass'];let entry;
    for(const kind of priorities){seat=views.findIndex(v=>v.legalActions.some(a=>a.kind===kind)&&(kind!=='ready'||!v.players.find(p=>p.id===v.you)?.ready));if(seat>=0){entry=views[seat].legalActions.find(a=>a.kind===kind);break;}}
    assert(entry,JSON.stringify({message:'A normal public legal action must exist',status:views[0].status,turn:views[0].turn,step:views[0].step}));action={kind:'game',action:JSON.parse(entry.id)};
   }
  }
  const version=views[seat].version,command={commandId:`normal95-${i}`,expectedVersion:version,action};
  const result=await api('commands',seat,command);assert.equal(result.status,200,JSON.stringify({index:i,seat,command,error:result.body}));
  if(i&&i%200===0)t.diagnostic(JSON.stringify({normalCommands:i+1,turn:result.body.turn,phase:result.body.phase}));
 }
 assert(ended,'Normal legal-input game must reach a terminal state within the explicit smoke budget');assert([0,1].includes(views[0].winnerTeam));assert.equal(views[1].winnerTeam,views[0].winnerTeam);
 const { chronicle, log, turn } = views[0];
 assert.equal(log.length, 150);
 assert(chronicle.length > log.length);
 assert(chronicle.some(entry => entry.turn === 1));
 assert.equal(chronicle.at(-1).turn, turn);
 assert.deepEqual(chronicle.map(({ turn, ...line }) => line), publicLog);
 await h.reopen();
 assert.deepEqual((await api('state', 1)).body.chronicle, chronicle);
 t.diagnostic(JSON.stringify({ turn, chronicleEntries: chronicle.length, logEntries: log.length,
   snapshotBytesAdded: Buffer.byteLength(',"chronicle":' + JSON.stringify(chronicle)), firstFive: chronicle.slice(0, 5) }));
 const before = await h.store().room(id);
 assert.equal((await api('replay')).status,401);
 assert.equal((await api('replay?invite=wrong')).status,404);
 const replay = await api('replay',0);
 assert.equal(replay.status,200);
 assert.deepEqual(await api('replay?invite='+joined.view.inviteCode),replay);
 assert.deepEqual(await h.store().room(id),before);
 const {frames} = replay.body;
 assert.deepEqual(replay.body.chronicle,chronicle);
 assert.equal(frames[0].status,'playing');
 const final = Object.assign({}, ...frames);
 for(const key of ['status','version','turn','winnerTeam','players','regions','scoreCards','stack']) assert.deepEqual(final[key],views[0][key]);
 for(const v of views) assert.deepEqual(final.revealedHands.find(h=>h.playerId===v.you).cards,v.hand);
 assert.doesNotMatch(JSON.stringify(replay.body), /"seed"|"random"|"commandId"|practiceBefore|95ABCD|"token"/);
 t.diagnostic(JSON.stringify({steps:frames.length,replayBytes:Buffer.byteLength(JSON.stringify(replay.body))}));
 const restart={commandId:'restart',expectedVersion:views[0].version,action:{kind:'game',action:{kind:'restart'}}};
 const fresh=await api('commands',0,restart);
 assert.equal(fresh.status,200);assert.equal(fresh.body.status,'playing');
 assert.equal((await api('replay',0)).status,400);
 assert.equal((await api('replay?invite='+joined.view.inviteCode)).status,400);
 const openingVersion = await h.db().prepare(
   "SELECT json_extract(state, '$.game.chronicle[0].version') AS version FROM rooms WHERE id=?"
 ).bind(id).first('version');
 assert.equal(openingVersion, fresh.body.version);
 await h.reopen();
 assert.deepEqual(await api('commands',0,restart),fresh);
 const seat=fresh.body.players.find(p=>p.id===(fresh.body.pendingChoice||fresh.body.waitingChoice).playerId).seat;
 const own=(await api('state',seat)).body;
 const next=await api('commands',seat,{commandId:'new-hand',expectedVersion:own.version,action:{kind:'game',action:choiceAction(own.pendingChoice)}});
 assert.equal(next.status,200);
});
