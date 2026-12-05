import { expect, it } from 'vitest';
import {kernel,catalog} from '../../../rust-game-wasm/tests/current-kernel.mjs';

const draft=()=>({id:'next20-public-reject',name:'Public admission control',description:'local synthetic test',societyId:null,
  cards:[...catalog.decks.find(d=>d.id==='watchers').cards,{cardId:'BQ033',count:1},{cardId:'BQ009',count:1},{cardId:'BQ001',count:1}],rulesVersion:catalog.rulesVersion,
  cardPoolVersion:catalog.cardPoolVersion,engineVersion:catalog.engineVersion,updatedAt:'2026-10-25T00:00:00Z'});

it('public decks create, join, restore and resume with admission enforced',()=>{
  for(const id of ['BQ034','CQ25','XG25'])expect(catalog.cards.find(card=>card.id===id).supported,id).toBe(true);
  const valid=draft();
  let result=JSON.parse(kernel.newGameWithDeck('a11200000000000000000001','N20PUB','duel','P0',JSON.stringify(valid),'18446744073709551503'));
  const created=result.state;
  for(const id of ['BQ058','TK002','ZHJZ65']){
    const bad=draft();bad.cards.push({cardId:id,count:1});
    expect(()=>kernel.newGameWithDeck('a11200000000000000000002','N20BAD','duel','P0',JSON.stringify(bad),'7')).toThrow();
    expect(()=>kernel.joinGameWithDeck(created,'P1',JSON.stringify(bad))).toThrow();
    expect(JSON.parse(kernel.view(created,0)).players).toHaveLength(1);
  }
  result=JSON.parse(kernel.joinGameWithDeck(created,'P1',JSON.stringify(valid)));
  let state=result.state, sequence=0;
  const command=(seat,action)=>{
    const view=JSON.parse(kernel.view(state,seat));
    const cmd={commandId:`next20-public-${sequence++}`,expectedVersion:view.version,action};
    const out=JSON.parse(kernel.applyRoom(state,seat,JSON.stringify(cmd),'0'));
    expect(out.outcome).toBe('accepted');state=out.state;return out;
  };
  for(const seat of [0,1])command(seat,{kind:'game',action:{kind:'ready'}});
  command(0,{kind:'game',action:{kind:'start'}});
  for(let n=0;n<4;n++){
    const views=[0,1].map(seat=>JSON.parse(kernel.view(state,seat)));
    const seat=views.findIndex(v=>v.pendingChoice);if(seat<0)break;
    command(seat,{kind:'game',action:{kind:'choose',choiceId:views[seat].pendingChoice.id,selected:[]}});
  }
  command(0,{kind:'pauseRoom'});const saved=state;
  for(const seat of [0,1])expect(JSON.parse(kernel.view(saved,seat)).pause).toBeTruthy();
  const polled=JSON.parse(kernel.pollRoom(saved,0,'0'));expect(polled.state).toBe(saved);
  command(0,{kind:'resumeRoom'});expect(JSON.parse(kernel.view(state,0)).pause).toBeFalsy();
});
