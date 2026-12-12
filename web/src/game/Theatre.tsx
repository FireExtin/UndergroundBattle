import { lazy, Suspense, useState } from 'react';
import { cardScanUrl } from './cardScans';
import { isCity } from './cityPaint';
import { cue } from './sound';
import './theatre.css';

const Orrery = lazy(() => import('./Orrery'));
export const tints: Record<string,string> = {调查:'#62dfff',战斗:'#ff7746',势力:'#ffce5e',秘密:'#c493ff',响应:'#c493ff',派遣:'#66efcd'};
export function Sigil({kind}: {kind:string}) {
  return <span className="st-sigil" aria-hidden="true" data-ritual={kind} style={{color:tints[kind]}}>
    <svg viewBox="-100 -100 200 200" fill="none" stroke="currentColor" strokeWidth="1.65">
      <circle r="90" strokeDasharray="1 5" strokeWidth="7"/><circle r="84"/><circle r="77"/>
      {kind==='调查' ? <><path d="M-71 0Q0 -76 71 0Q0 76 -71 0Z"/><circle r="30"/><circle r="9" fill="currentColor"/><path d="M0 -70V-41M0 70V41M-42 -48L-27 -30M42 -48L27 -30"/></>
        :kind==='战斗'?<path d="M-65 -52L-5 -17 0 -74 12 -13 68 -47 28 0 70 41 11 19 0 74 -14 13 -68 48 -22 0Z" fill="currentColor" fillOpacity=".4"/>
        :kind==='势力'?<path d="M0 -72L60 0 0 72 -60 0Z M0 -48L39 0 0 48 -39 0Z M0 -21L15 0 0 21 -15 0Z"/>
        :<><path d="M0 -70L61 35H-61Z M0 70L61 -35H-61Z"/><circle r="26"/><circle r="13" fill="currentColor"/></>}
    </svg>
    {Array.from({length:18},(_,i)=><i key={i} style={{rotate:i*20+'deg',animationDelay:(i%4)*.05+'s'}}/>)}
  </span>;
}

export function Globe({name,kind,leader,tile,still}: {name?:string;kind?:string;leader?:string;tile?:boolean;still?:boolean}) {
  const tone=(kind&&tints[kind]) || (leader==='theirs'?'#ff7955':leader==='mine'?'#61ffd8':name==='京都'?'#ffbbd4':name==='莫斯科'?'#deefff':name==='沉没的废墟'?'#92fff9':'#ffe394');
  if(typeof ResizeObserver==='undefined'||typeof IntersectionObserver==='undefined'||typeof matchMedia!=='function')return null;
  return <Suspense fallback={null}><Orrery tile={tile} still={still} city={name&&isCity(name)?name:undefined} tone={tone} active={!!kind}/></Suspense>;
}

export function MiniCity({name,kind,leader,still}: {still?:boolean;name:string;kind?:string;leader?:string}){
  const [flat,setFlat]=useState(false);
  return <>{!flat&&<div className="st-mini"><Globe still={still} name={name} kind={kind} leader={leader}/></div>}
    <button type="button" className="st-toggle" onClick={()=>setFlat(!flat)}>{flat?'立体模型':'全景图'}</button></>;
}

const moves = ['调查','战斗','势力','秘密','响应'];
export function Theatre({city}: {city:string}) {
  const [act,setAct]=useState({kind:'',id:0});
  const [side,setSide]=useState('');
  function perform(kind:string){
    setAct(prev=>({kind,id:prev.id+1}));
    setSide(kind==='势力'?'mine':'');
    cue(kind==='秘密'?'flip':kind==='战斗'?'burn':kind==='势力'?'score':'play');
  }
  return <div className="st-stage" data-leader={side||undefined} data-move={act.kind}>
    <Globe name={city} kind={act.kind} leader={side} />
    <div className="st-caption"><small>星仪剧场 · 世界苏醒</small><h1>{city}</h1><p>拖动旋转 · 双击复位</p></div>
    <div className="st-moves" aria-label="预演效果">
      {moves.map((m,i)=><button key={m} type="button" aria-pressed={act.kind===m} onClick={()=>perform(m)}>
        <span aria-hidden="true" style={{color:tints[m]}}>{['◉','✦','◇','☾','✧'][i]}</span>{m}
      </button>)}
    </div>
    {act.kind && <div className="st-show" key={act.id} onAnimationEnd={e=>{
      if(e.animationName==='st-end')setAct({kind:'',id:act.id});
    }}>
      <Sigil kind={act.kind}/>
      {act.kind==='战斗'&&<><img src={cardScanUrl('JC042')} alt=""/><img src={cardScanUrl('BQ046')} alt=""/></>}
      {act.kind==='秘密'&&<div className="st-stealth"><img alt="" src={cardScanUrl('JZ31')}/><span>✧</span></div>}
    </div>}
  </div>;
}
