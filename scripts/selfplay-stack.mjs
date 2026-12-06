import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
import { parseArgs } from 'node:util';
import { fileURLToPath } from 'node:url';
import { publicPassRecord } from '../sites/src/pass-history.mjs';
import { checkPrivacy } from './selfplay-privacy.mjs';

const root = fileURLToPath(new URL('../',import.meta.url)), sites=path.join(root,'sites');
const requireSite = createRequire(path.join(sites,'package.json'));
const { Miniflare, convertV4MiniflareOptions } = requireSite('miniflare');
const { tsImport } = requireSite('tsx/esm/api');
const { actionForRoom } = await tsImport(path.join(root,'web/src/game/api.ts'),import.meta.url);
const buildRoot = process.env.UNDERGROUNDBATTLE_BUILD_ROOT ?? path.join(root,'.build-cache');
const binary = path.join(process.env.CARGO_TARGET_DIR ?? path.join(buildRoot,'p3tools-target'),'release/selfplay');
const native=(args,input)=>execFileSync(binary,args,{input,encoding:'utf8',maxBuffer:64*1024*1024}).trimEnd();
const wrapper = `import {kernel} from './src/kernel.mjs';
import {createWorker} from './src/http.mjs';
export default {fetch(request,env) {
  const local={...kernel,newGameWithDeck:(id,invite,mode,name,deck)=>kernel.newGameWithDeck(id,invite,mode,name,deck,env.SEED)};
  return createWorker(local,()=>0).fetch(request,env);
}};`;

async function worker(seed) {
  const module = (type,name,contents)=>({type,path:path.join(sites,name),contents});
  const pkg=path.join(root,'rust-game-wasm/pkg');
  const modules=[module('ESModule','selfplay-worker.mjs',wrapper),
    ...readdirSync(path.join(sites,'src')).filter(n=>n.endsWith('.mjs')).map(n=>
      module('ESModule','src/'+n,readFileSync(path.join(sites,'src',n),'utf8'))),
    module('ESModule','generated/hegemony_wasm.js',readFileSync(path.join(pkg,'hegemony_wasm.js'),'utf8')),
    module('CompiledWasm','generated/hegemony_wasm_bg.wasm',readFileSync(path.join(pkg,'hegemony_wasm_bg.wasm')))];
  const mf=new Miniflare(convertV4MiniflareOptions({name:'selfplay',modulesRoot:sites,modules,compatibilityDate:'2026-10-02',
    cf:false,d1Databases:{DB:'selfplay'},bindings:{SEED:seed}}));
  const db=await mf.getD1Database('DB');
  for (const file of readdirSync(path.join(sites,'drizzle')).filter(n=>n.endsWith('.sql')).sort())
    for (const sql of readFileSync(path.join(sites,'drizzle',file),'utf8').split('--> statement-breakpoint').filter(s=>s.trim()))
      await db.prepare(sql).run();
  return {mf,db};
}

function random(seed) {
  let state=BigInt(seed);
  return n=>{
    state=BigInt.asUintN(64,state*6364136223846793005n+1442695040888963407n);
    return Number((state>>32n)%BigInt(n));
  };
}

function actions(view, pick, step) {
  if (view.pendingChoice) return [actionForRoom(view,JSON.parse(native(['choice',String(pick(2**32))],JSON.stringify(view))))];
  if (view.waitingChoice) return [];
  const w=view.responseWindow, member=w?.members.find(m=>m.playerId===view.you);
  if (w && member?.status==='undecided') {
    const result=[{kind:'passResponse',windowId:w.id}];
    if (w.canBegin) result.push({kind:'beginResponse',windowId:w.id,intentId:`intent-${step}-${view.you}`});
    return result;
  }
  return view.legalActions
    .filter(a=>!w || a.kind==='inspect-hidden' || member?.status==='composing')
    .map(a=>actionForRoom(view,a));
}

async function request(mf,route,body,token) {
  const r=await mf.dispatchFetch('http://localhost/api/rooms'+route,{method:body?'POST':'GET',
    headers:{...(token?{Authorization:'Bearer '+token}:{}),...(body?{'Content-Type':'application/json'}:{})},
    ...(body?{body:JSON.stringify(body)}:{})});
  const text=await r.text(), data=JSON.parse(text);
  if (!r.ok) throw Object.assign(Error(`HTTP ${r.status} ${data.error}: ${data.message}`), { view: data.view });
  return {text,data};
}

export async function game({mode,seed,limit,out}) {
  const {mf,db}=await worker(seed);
  const seats=mode==='duel'?2:4, sessions=[], steps=[], used=new Set(), pick=random(seed);
  let roomId,fixture=null,views=[],reads=0,auditSeats=0,initial,context;
  const room=()=>db.prepare('SELECT initial_state,state FROM rooms WHERE id=?').bind(roomId).first();
  const rows=async()=> (await db.prepare('SELECT entry FROM journal WHERE room_id=? ORDER BY version').bind(roomId).all()).results.map(r=>JSON.parse(r.entry));
  const get=async seat=>request(mf,`/${roomId}/state`,null,sessions[seat].token);
  const poll=async receipt=>{
    const stored=await room(), g=JSON.parse(stored.state).game;
    views=[];
    for (let seat=0;seat<sessions.length;seat++) views.push(await get(seat));
    for (const [seat,v] of views.entries()) {checkPrivacy(g,seat,v.data);reads++;}
    if (receipt) { checkPrivacy(g,receipt.seat,receipt.view); reads++; }
  };
  const send=async (seat,action)=>{
    const command={commandId:`selfplay-${steps.length}`,expectedVersion:views[seat].data.version,action};
    steps.push({seat,command,serverNowMs:'0'});
    const r=await request(mf,`/${roomId}/commands`,command,sessions[seat].token).catch(async error=>{
      if (error.view) await poll({seat,view:error.view});
      throw error;
    });
    await poll({seat,view:r.data});
  };
  let failure, auditFailure;
  try {
    const decks=JSON.parse(native(['decks',seed]));
    for (let seat=0;seat<seats;seat++) {
      const body={name:`P${seat}`,deckDraft:decks[seat],requestId:crypto.randomUUID(),
        ...(seat?{inviteCode:sessions[0].inviteCode}:{mode})};
      const {data}=await request(mf,seat?'/join':'',body);
      roomId=data.roomId;
      sessions.push({token:data.token,inviteCode:data.inviteCode});
      await poll({seat,view:data.view});
    }
    initial=(await room()).initial_state;
    for (let seat=0;seat<seats;seat++) await send(seat,{kind:'game',action:{kind:'ready'}});
    await send(0,{kind:'game',action:{kind:'start',option:'encounters'}});
    fixture=views[0].data.version;
    const mixed=native(['fixture'],(await room()).state);
    await db.prepare('UPDATE rooms SET state=? WHERE id=?').bind(mixed,roomId).run();
    await poll();
    while (views[0].data.status!=='finished' && steps.length<limit) {
      const choices=views.map(({data},s)=>({s,menu:actions(data,pick,steps.length)})).filter(c=>c.menu.length);
      if (!choices.length) throw Error('no legal action');
      const {s,menu}=choices[pick(choices.length)], action=menu[pick(menu.length)];
      const view=views[s].data, a=action.action;
      const cards=[...view.hand,...view.regions.flatMap(r=>r.characters),...view.graveyard,...view.attachments??[],...view.sealedCards??[]];
      const source=cards.find(c=>c.instanceId===a?.cardId)?.cardId;
      if (source) used.add(source);
      context={turn:view.turn,step:view.step,source,pending:view.pendingChoice?.title,stack:view.stack.map(s=>s.label)};
      await send(s,action);
    }
  } catch (error) {
    failure=error.message;
  }
  try {
    const journal=roomId ? await rows() : [];
    if (initial) {
      try {
        const expected=JSON.parse(native(['audit'],JSON.stringify({initial,journal,fixture})));
        const history=journal.flatMap((e,i)=>(e.SessionEvents?.publicPasses??[]).map(p=>publicPassRecord(p,i+1))).slice(-50);
        for (const [seat,v] of expected.entries()) {
          if (history.length) v.passHistory=history;
          if (JSON.stringify(v)!==views[seat].text) throw Error('native view bytes p'+seat);
          auditSeats++;
        }
      } catch (error) {
        auditFailure=error.message;
      }
    }
    const row={mode,seed,steps:steps.length,cards:[...used].sort(),privacyViews:reads,auditSeats};
    if (failure || auditFailure) {
      mkdirSync(out,{recursive:true});
      const repro=path.join(out,`stack-${mode}-${seed}.json`);
      writeFileSync(repro,JSON.stringify({mode,seed,failure,auditFailure,initial,fixture,steps,context,journal}));
      return {...row,outcome:'failed',failure:failure??auditFailure,auditFailure,repro};
    }
    const v=views[0].data;
    return {...row,outcome:v.status==='finished'?'finished':'maxSteps',turn:v.turn,winnerTeam:v.winnerTeam??null};
  } finally { await mf.dispose(); }
}

export async function run(args) {
  const {values:o}=parseArgs({args,options:{mode:{type:'string',default:'duel'},seed:{type:'string',default:'1'},
    games:{type:'string',default:'1'},'max-steps':{type:'string',default:'10000'},out:{type:'string',default:'selfplay-out'}}});
  const games=Number(o.games),limit=Number(o['max-steps']),first=BigInt(o.seed);
  if (!['duel','teams'].includes(o.mode) || !Number.isSafeInteger(games) || games<1 || !Number.isSafeInteger(limit) || limit<1 ||
      first<0n || first>2n**64n-1n) throw Error('invalid mode, seed, games or max-steps');
  let passed=true;
  for (let i=0;i<games;i++) {
    const seed=BigInt.asUintN(64,first+BigInt(i)).toString();
    const row=await game({mode:o.mode,seed,limit,out:o.out});
    console.log(JSON.stringify(row));
    passed &&= row.outcome==='finished';
  }
  return passed;
}
if (process.argv[1] && path.resolve(process.argv[1])===fileURLToPath(import.meta.url))
  process.exitCode=await run(process.argv.slice(2))?0:1;
