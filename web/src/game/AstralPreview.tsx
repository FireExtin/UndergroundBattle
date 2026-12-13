import { useEffect, useState } from 'react';
import { getCatalog } from './api';
import { Table, type Surface } from './Table';
import type { Action, Card, Catalog, Icons, LegalAction, Region, View } from './types';

const cities = ['DQJC110','DQJC109','DQJC114','DQJC113','DQJC115','BQ112','BQ114'];
const opposing = ['JC032','JC045','JC088','JC031','JC046','JC002','JC023'];
const friendly = ['JC015','JC104','JC003','XQ41','JC029','BQ045','JC016'];
const hand = ['JC001','JC018','JC044','JZ64','JC004','JC030'];
const zero = (): Icons => ({investigation:0, combat:0, influence:0});

// This stand-alone table only places pieces. It has no session, turn engine or network actions.
export function arrangePreview(catalog:Catalog, count:number, moves:Action[], stackDemo=false):View {
  const cards=new Map(catalog.cards.map(c=>[c.id,c]));
  const piece=(id:string,owner:string):Card=>{
    const {name,kind,icons,permanentIcons,cost,defense,color}=cards.get(id)!;
    return {instanceId:id,cardId:id,owner,controller:owner,name,kind,icons:icons?.permanent??permanentIcons,
      cost,color,defense,exhausted:false,faceDown:false};
  };
  const regions:Region[]=cities.slice(0,count).map((id,index)=>{
    const city=cards.get(id)!;
    return {id,cardId:id,index,name:city.name,threshold:city.threshold!,points:city.points??0,
      influence:[[1,2],[2,1],[1,1],[0,1],[1,0],[0,0],[1,1]][index],iconsByTeam:[zero(),zero()],
      characters:[{...piece(opposing[index],'rival'),region:index}]};
  });
  const mine=[...friendly.slice(0,count),...hand].map((id,i)=>({...piece(id,'you'),region:i<count?i:undefined}));
  mine[1].faceDown=true;
  if(count===7){
    for(const id of ['JC014','JC017','JC022','JC026','JC042','JC043'])
      mine.push({...piece(id,'you'),region:1});
    regions[5].characters[0].exhausted=true;
    regions[6].characters[0].damage=1;
  }
  const log=[{version:1,text:'夜幕降临，观星者与守夜人已入席。'}];
  for(const move of moves){
    const card=mine.find(c=>c.instanceId===move.cardId)!;
    if(move.kind!=='reveal')card.region=move.region;
    card.faceDown=move.kind==='conceal';
    log.push({version:log.length+1,text:card.name+(card.region===undefined?' 回到手牌':(card.faceDown?' 暗置于 ':' 现身于 ')+regions[card.region].name)});
  }
  const legalActions:LegalAction[]=[];
  const inHand:Card[]=[];
  for(const card of mine){
    const cardId=card.instanceId;
    if(card.region===undefined){
      inHand.push(card);
      for(const region of regions)for(const kind of ['deploy','conceal']){
        legalActions.push({id:cardId+kind+region.index,kind,cardId,region:region.index,
          label:(kind==='deploy'?'正面派遣':'秘密派遣')+' → '+region.name});
      }
    }else{
      regions[card.region].characters.push(card);
      if(card.faceDown)legalActions.push({id:cardId+'up',kind:'reveal',cardId,label:'翻开这张牌'});
      legalActions.push({id:cardId+'back',kind:'return',cardId,label:'收回手牌'});
    }
  }
  for(const region of regions)for(const c of region.characters){
    if(c.faceDown||!c.icons)continue;
    const side=region.iconsByTeam![c.controller==='you'?0:1];
    for(const key of ['investigation','combat','influence'] as const)side[key]+=c.icons[key];
  }
  return {
    roomId:'preview-'+count,inviteCode:'',status:'playing',mode:'duel',you:'you',version:log.length,turn:1,
    firstTeam:0,activeTeam:0,priorityTeam:0,phase:'action',step:'team:0',winScore:10,
    players:['you','rival'].map((id,team)=>({id,team,seat:team,name:team?'守夜人':'观星者',deckId:'',
      ready:true,eliminated:false,handCount:team?5:inHand.length,deckCount:32,score:0})),
    regions,hand:inHand,assets:[],graveyard:[],scoreCards:[],pendingChoice:null,log,
    legalActions:stackDemo?[]:legalActions,
    stack:stackDemo?[
      {id:'a',controller:'rival',region:0,label:'示例 · 伦敦的行动'},
      {id:'b',controller:'you',region:1,label:'示例 · 京都的响应'},
      {id:'c',controller:'rival',region:2,label:'示例 · 上海的响应'},
    ]:[],
    versions:{rules:catalog.rulesVersion,cardPool:catalog.cardPoolVersion,engine:catalog.engineVersion},
  };
}

export function AstralPreview({initial}:{initial:Surface}){
  const [surface,select]=useState(initial);
  const [demo,setDemo]=useState(()=>{
    const value=new URLSearchParams(location.search).get('demo');
    return initial==='midnight'&&(value==='stack'||value==='snow')?value:'';
  });
  function setSurface(next:Surface){
    const url=new URL(location.href);
    url.searchParams.set('table',next==='astral'?'3d':next);
    url.searchParams.delete('demo');
    setDemo('');
    history.replaceState(history.state,'',url);
    select(next);
  }
  const midnight=surface==='midnight';
  const [catalog,setCatalog]=useState<Catalog>();
  const [failed,setFailed]=useState(false);
  const [count,setCount]=useState(()=>{
    const preset=new URLSearchParams(location.search).get('districts');
    return initial!=='midnight'?3:preset==='7'?7:preset==='5'?5:3;
  });
  function changeLayout(value:string){
    const url=new URL(location.href);
    const mode=value==='stack'||value==='snow'?value:'';
    if(mode)url.searchParams.set('demo',mode);
    else{
      url.searchParams.delete('demo');
      const next=Number(value);
      if(next===3||!midnight)url.searchParams.delete('districts');
      else url.searchParams.set('districts',value);
      if(count!==next){setCount(next);setMoves([])}
    }
    setDemo(mode);
    history.replaceState(history.state,'',url);
  }
  const [moves,setMoves]=useState<Action[]>([]);
  const [reset,setReset]=useState(0);
  useEffect(()=>{
    const abort=new AbortController();
    getCatalog(abort.signal).then(setCatalog,()=>{if(!abort.signal.aborted)setFailed(true)});
    return ()=>abort.abort();
  },[]);
  return <div className="hg-app hg-at-table">
    <header className="hg-header astral-preview" data-midnight={midnight}>
      <span className="hg-brand">{midnight&&<svg width="36" height="36" aria-hidden="true" viewBox="0 0 40 40" fill="none" stroke="currentColor" strokeWidth="1.4">
        <circle cx="20" cy="20" r="18"/><path d="M23 6A14 14 0 1 0 34 23A12 12 0 0 1 23 6Z" fill="currentColor"/>
        <path d="m27 9 1.1 4.7L32 15l-3.9 1.3L27 21l-1.2-4.7L22 15l3.8-1.3Z"/>
      </svg>}<b>{midnight?'午夜牌桌':surface==='astral'?'星盘试桌':'经典试桌'}</b><small>{demo==='stack'?'三层响应示例 · 点击层数查看顺序':demo==='snow'?'京都雪夜 · 拖动桌面环看':'自由摆牌 · 不结算技能与胜负'}</small></span>
      <nav>
        {midnight?<label className="table-finish midnight-size">
          <select aria-label="试桌布局" value={demo||count} onChange={e=>changeLayout(e.target.value)}>
            <option value={3}>三城</option><option value={5}>五城</option><option value={7}>七区</option><option value="stack">堆叠</option><option value="snow">赏雪</option>
          </select>
        </label>:<button type="button" className="hg-nav-button" onClick={()=>changeLayout(count===3?'5':'3')}>{count===3?'五城':'三城'}</button>}
        {demo?<button type="button" className="hg-nav-button" onClick={()=>changeLayout(String(count))}>返回</button>:
          <button type="button" className="hg-nav-button" onClick={()=>{setReset(reset+1);setMoves([])}}>重摆</button>}
        <a className="hg-nav-button" href="/">对战大厅</a>
      </nav>
    </header>
    {catalog?<Table preview={{surface,setSurface,snow:demo==='snow'}} key={demo||reset}
      catalog={catalog} view={arrangePreview(catalog,count,moves,demo==='stack')} busy={false}
      connection="online" onAction={action=>setMoves(prev=>[...prev,action])}/>:
      <p role="status">{failed?<a href="">牌表未载入，点此重试</a>:'正在铺设牌桌…'}</p>}
  </div>;
}
