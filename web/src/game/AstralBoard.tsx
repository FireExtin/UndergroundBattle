import { useLayoutEffect, useRef, useState } from 'react';
import type { BattleFrame, DistrictPage, makeBoard } from './astralScene';
import type { Card, CardDefinition, Region } from './types';

export function AstralBoard({frame,midnight,onFocus,onFailure,onStack}: {
  midnight:boolean;onStack:()=>void;
  frame:BattleFrame; onFocus:(index:number|null)=>void; onFailure:()=>void;
}) {
  const canvas=useRef<HTMLCanvasElement>(null),effects=useRef<HTMLCanvasElement>(null);
  const engine=useRef<ReturnType<typeof makeBoard>>(null);
  const latest=useRef(frame);
  const [ready,setReady]=useState(false);
  const [above,setAbove]=useState(false);
  const [page,setPage]=useState<DistrictPage|null>(null);
  useLayoutEffect(()=>{
    latest.current=frame;
    engine.current?.update(frame);
  });
  useLayoutEffect(()=>{
    let live=true;
    import('./astralScene').then(({makeBoard})=>{
      if(!live)return;
      engine.current=makeBoard(canvas.current!.closest('.hg-arena')!,canvas.current!,effects.current!,onFailure,midnight,setPage);
      engine.current.update(latest.current);
      setReady(true);
    }).catch(error=>{if(live){console.error(error);onFailure()}});
    return ()=>{live=false;engine.current?.dispose();engine.current=null};
  },[]);
  const {focus,view}=frame;
  const top=midnight&&view.stack.length>1?view.stack.at(-1):null;
  const cities=view.regions.filter(r=>r.cardId);
  const current=cities.findIndex(r=>r.index===focus);
  function travel(step:number){
    onFocus(cities[(current+step+cities.length)%cities.length].index);
  }
  return <>
    <canvas className="astral-board" ref={canvas} aria-hidden="true"/>
    <canvas className="astral-fx" ref={effects} aria-hidden="true"/>
    {!ready&&<div role="status" className="astral-load">{midnight?'正在铺设牌桌…':'星盘展开中…'}</div>}
    {top?
      <button type="button" className="astral-spell midnight-stack" onClick={onStack} aria-label={`查看堆叠，${view.stack.length} 层待结算`}>
        <b>{view.stack.length} 层</b>{top.label}
      </button>:frame.effect&&<output className="astral-spell" data-mine={view.players.find(p=>p.id===frame.effect?.controller)?.team===frame.team}>
      <span>{frame.effect.resolutionState==='resolving'?'结算中':'响应中'}</span>{frame.effect.label}
      {frame.effect.targetSummaries?.filter(t=>t.kind==='player'&&t.status!=='missing').map(t=>
        <span key={t.instanceId}> → {t.label}</span>)}
    </output>}
    <nav className="astral-nav" aria-label="牌桌视角">
      {focus!==null ? <>
        <button type="button" onClick={()=>travel(-1)} aria-label="上一座城市">‹</button>
        <button type="button" onClick={()=>onFocus(null)}>全场</button>
        <button type="button" onClick={()=>travel(1)} aria-label="下一座城市">›</button>
      </>:page?<div className="midnight-page">
        {!page.overview&&<>
          <button type="button" aria-label="向前滑动地区" disabled={!page.first} onClick={()=>engine.current?.slide(-1)}>‹</button>
          <span aria-live="polite" title="左右滑动查看其他地区">{page.first+1}–{page.first+page.visible} / {view.regions.length}</span>
          <button type="button" aria-label="向后滑动地区" disabled={page.first+page.visible>=view.regions.length} onClick={()=>engine.current?.slide(1)}>›</button>
        </>}
        <button type="button" onClick={()=>engine.current?.allDistricts()}>{page.overview?'分区':'总览'}</button>
      </div>:<button type="button" title="拖动桌面可调整角度" onClick={()=>{engine.current?.cameraMode(!above);setAbove(!above)}}>
        {above?'斜视':'俯视'}
      </button>}
      {(!page||focus!==null)&&<button type="button" aria-label="复位镜头" title="复位镜头" onClick={()=>{
        setAbove(false);onFocus(null);engine.current?.cameraMode(false);
      }}>⟲</button>}
      {focus!==null&&!frame.effect&&<span className="astral-orbit">左右拖动环看城市</span>}
    </nav>
  </>;
}

export function AstralLabel({card,definition,hand,hint,remaining}: {
  card:Card;definition?: CardDefinition;hand:boolean;hint?:string;remaining?:number;
}) {
  const printed=card.cost??definition?.cost;
  const cost=card.effectiveCost??printed;
  const appearance=card.costAppearance??definition?.costAppearance;
  const adjusted=!appearance && printed!==undefined && cost!==printed;
  return <span className="astral-face" aria-hidden="true">
    {hand&&cost!==undefined&&appearance!=='absent'&&<b className="astral-cost" data-adjusted={adjusted || undefined}>
      {appearance==='dash'?'–':<>{adjusted && <s>{printed}</s>}{cost}</>}
    </b>}
    {remaining!==undefined&&<b className="astral-defense" data-hit={!!card.damage}>{remaining}</b>}
    {!hand&&card.exhausted&&<i>横置</i>}
    <span className="astral-name">{card.faceDown?'暗藏者':card.name}</span>
    {!hand&&!card.faceDown&&!!(card.shield||card.wounds||card.timeMarkers||card.lockMarkers||card.chargeMarkers)&&
      <b className="astral-counters">{[card.shield&&'盾'+card.shield,card.wounds&&'伤'+card.wounds,
        card.timeMarkers&&'时'+card.timeMarkers,card.lockMarkers&&'锁'+card.lockMarkers,card.chargeMarkers&&'充'+card.chargeMarkers].filter(Boolean).join(' ')}</b>}
    {hint&&<span className="astral-hint">{hint.replace('候选·','')}</span>}
  </span>;
}

export function CityPlate({region,team,zoom,select,bonus,task,targeted}: {
  task?:boolean;targeted?:boolean;region:Region;team:number;select:()=>void;zoom:(index:number|null)=>void;bonus?:Card['icons'];
}) {
  const mine=region.iconsByTeam?.[team], theirs=region.iconsByTeam?.[1-team];
  return <div className="astral-plate">
    {targeted&&<span className="astral-pick-tag">点此选择</span>}
    <div className="astral-place">
      <span className="astral-point" title={task?'任务地区':'赢得此地区得 '+region.points+' 分'}>{task?'任务':`${region.points}分`}</span>
      <button type="button" className="astral-title" onClick={select}>{region.name}</button>
      <button type="button" aria-label={'聚焦'+region.name} className="astral-zoom" title="聚焦地区" onClick={()=>zoom(region.index)}>
        <svg viewBox="0 0 20 20" width="16" height="16" fill="none" stroke="currentColor" strokeWidth="1.6">
          <path d="M2 7V2h5m6 0h5v5M2 13v5h5m6 0h5v-5"/><circle cx="10" cy="10" r="3"/>
        </svg>
      </button>
    </div>
    <div className="astral-influence" title={`势力标志（左我方 ${region.influence[team]||0} · 右对方 ${region.influence[1-team]||0} / 阈值 ${region.threshold}）`}>
      <span title="我方势力标志">{region.influence[team]||0}</span>
      <span className="astral-meter" aria-label={'控制阈值 '+region.threshold}>{Array.from({length:region.threshold},(_,j)=>
        <i key={j} data-mine={j<region.influence[team]} data-enemy={region.threshold-j<=region.influence[1-team]}/>)}</span>
      <span title="对方势力标志">{region.influence[1-team]||0}</span>
    </div>
    {mine&&theirs&&<div className="astral-icons">{([['调查','◈','investigation'],['战斗','⚔','combat'],['势力','⚑','influence']] as const).map(([name,symbol,key])=>{
      const m=mine[key]+(bonus?.[key]||0), t=theirs[key];
      const lead=m>t?'mine':t>m?'enemy':undefined;
      return <span key={key} data-lead={lead} title={`${name}对抗 · 我方 ${m} : 对方 ${t}`}><b data-boost={!!bonus?.[key]}>{m}</b>{symbol}<b>{t}</b></span>;
    })}</div>}
    {(region.destroyed||region.skipConfrontation)&&<em>{region.destroyed?'已毁灭':'跳过对抗'}</em>}
  </div>;
}
