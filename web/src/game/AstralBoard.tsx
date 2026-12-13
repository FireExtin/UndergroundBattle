import { useLayoutEffect, useRef, useState } from 'react';
import type { BattleFrame, makeBoard } from './astralScene';
import type { Card, CardDefinition, Region } from './types';

export function AstralBoard({frame,midnight,onFocus,onFailure}: {
  midnight:boolean;
  frame:BattleFrame; onFocus:(index:number|null)=>void; onFailure:()=>void;
}) {
  const canvas=useRef<HTMLCanvasElement>(null),effects=useRef<HTMLCanvasElement>(null);
  const engine=useRef<ReturnType<typeof makeBoard>>(null);
  const latest=useRef(frame);
  const [ready,setReady]=useState(false);
  const [above,setAbove]=useState(false);
  useLayoutEffect(()=>{
    latest.current=frame;
    engine.current?.update(frame);
  });
  useLayoutEffect(()=>{
    let live=true;
    import('./astralScene').then(({makeBoard})=>{
      if(!live)return;
      engine.current=makeBoard(canvas.current!.closest('.hg-arena')!,canvas.current!,effects.current!,onFailure,midnight);
      engine.current.update(latest.current);
      setReady(true);
    }).catch(error=>{if(live){console.error(error);onFailure()}});
    return ()=>{live=false;engine.current?.dispose();engine.current=null};
  },[]);
  const {focus,view}=frame;
  const cities=view.regions.filter(r=>r.cardId);
  const current=cities.findIndex(r=>r.index===focus);
  function travel(step:number){
    onFocus(cities[(current+step+cities.length)%cities.length].index);
  }
  return <>
    <canvas className="astral-board" ref={canvas} aria-hidden="true"/>
    <canvas className="astral-fx" ref={effects} aria-hidden="true"/>
    {!ready&&<div role="status" className="astral-load">{midnight?'正在铺设牌桌…':'星盘展开中…'}</div>}
    {frame.effect && <output className="astral-spell" data-mine={view.players.find(p=>p.id===frame.effect?.controller)?.team===frame.team}>
      <span>{frame.effect.resolutionState==='resolving'?'结算中':'响应中'}</span>{frame.effect.label}
      {frame.effect.targetSummaries?.filter(t=>t.kind==='player'&&t.status!=='missing').map(t=>
        <span key={t.instanceId}> → {t.label}</span>)}
    </output>}
    <nav className="astral-nav" aria-label="牌桌视角">
      {focus!==null ? <>
        <button type="button" onClick={()=>travel(-1)} aria-label="上一座城市">‹</button>
        <button type="button" onClick={()=>onFocus(null)}>全场</button>
        <button type="button" onClick={()=>travel(1)} aria-label="下一座城市">›</button>
      </>:<button type="button" title="拖动桌面可调整角度" onClick={()=>{engine.current?.cameraMode(!above);setAbove(!above)}}>
        {above?'斜视':'俯视'}
      </button>}
      <button type="button" aria-label="复位镜头" title="复位镜头" onClick={()=>{
        setAbove(false);onFocus(null);engine.current?.cameraMode(false);
      }}>⟲</button>
      {focus!==null&&!frame.effect&&<span className="astral-orbit">左右拖动环看城市</span>}
    </nav>
  </>;
}

export function AstralLabel({card,definition,hand,hint}: {
  card:Card;definition?: CardDefinition;hand:boolean;hint?:string;
}) {
  const cost=card.effectiveCost??card.cost??definition?.cost;
  const defense=card.defense??definition?.defense;
  const appearance=card.costAppearance??definition?.costAppearance;
  return <span className="astral-face" aria-hidden="true">
    {hand&&cost!==undefined&&appearance!=='absent'&&<b className="astral-cost">{appearance==='dash'?'–':cost}</b>}
    {!hand&&!card.faceDown&&defense!=null&&<b className="astral-defense" data-hit={!!card.damage}>{defense-(card.damage??0)}</b>}
    {!hand&&card.exhausted&&<i>横置</i>}
    <span className="astral-name">{card.faceDown?'暗藏者':card.name}</span>
    {!hand&&!card.faceDown&&!!(card.shield||card.wounds||card.timeMarkers||card.lockMarkers||card.chargeMarkers)&&
      <b className="astral-counters">{[card.shield&&'盾'+card.shield,card.wounds&&'伤'+card.wounds,
        card.timeMarkers&&'时'+card.timeMarkers,card.lockMarkers&&'锁'+card.lockMarkers,card.chargeMarkers&&'充'+card.chargeMarkers].filter(Boolean).join(' ')}</b>}
    {hint&&<span className="astral-hint">{hint.replace('候选·','')}</span>}
  </span>;
}

export function CityPlate({region,team,zoom,select,bonus}: {
  region:Region;team:number;select:()=>void;zoom:(index:number|null)=>void;bonus?:Card['icons'];
}) {
  const mine=region.iconsByTeam?.[team], theirs=region.iconsByTeam?.[1-team];
  return <div className="astral-plate">
    <div className="astral-place">
      <span className="astral-point" title="地区分数">{region.points}</span>
      <button type="button" className="astral-title" onClick={select}>{region.name}</button>
      <button type="button" aria-label={'聚焦'+region.name} className="astral-zoom" title="聚焦地区" onClick={()=>zoom(region.index)}>
        <svg viewBox="0 0 20 20" width="16" height="16" fill="none" stroke="currentColor" strokeWidth="1.6">
          <path d="M2 7V2h5m6 0h5v5M2 13v5h5m6 0h5v-5"/><circle cx="10" cy="10" r="3"/>
        </svg>
      </button>
    </div>
    <div className="astral-influence" title="势力标志 · 控制阈值">
      <span>{region.influence[team]||0}</span>
      <span className="astral-meter" aria-label={'控制阈值 '+region.threshold}>{Array.from({length:region.threshold},(_,j)=>
        <i key={j} data-mine={j<region.influence[team]} data-enemy={region.threshold-j<=region.influence[1-team]}/>)}</span>
      <span>{region.influence[1-team]||0}</span>
    </div>
    {mine&&theirs&&<div className="astral-icons">{([['调查','◈','investigation'],['战斗','⚔','combat'],['势力','⚑','influence']] as const).map(([name,symbol,key])=>
      <span key={key} title={name+' · 我方 / 对方'}><b data-boost={!!bonus?.[key]}>{mine[key]+(bonus?.[key]||0)}</b>{symbol}<b>{theirs[key]}</b></span>)}</div>}
    {(region.destroyed||region.skipConfrontation)&&<em>{region.destroyed?'已毁灭':'跳过对抗'}</em>}
  </div>;
}
