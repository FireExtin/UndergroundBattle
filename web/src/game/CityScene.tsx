import { memo, useEffect, useRef, useState } from 'react';
import type { PointerEvent } from 'react';
import { cities, isCity, paint, type City } from './cityPaint';
import './city.css';
import { Globe, Theatre } from './Theatre';

function Plane({ city, layer, mini = false }: { city: City; layer: number; mini?: boolean }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    if (typeof CanvasRenderingContext2D !== 'undefined') paint(canvas.current!, city, layer);
  }, [city, layer, mini]);
  return <canvas ref={canvas} width={mini ? 300 : 1200} height={mini ? 120 : 480} className={`city-plane plane-${layer}`} />;
}

export function lookAround(event: PointerEvent<HTMLElement>) {
  const host = event.currentTarget;
  const rect = host.getBoundingClientRect();
  host.style.setProperty('--look-x', String((event.clientX - rect.left) / rect.width - .5));
  host.style.setProperty('--look-y', String((event.clientY - rect.top) / rect.height - .5));
}

const Panorama = memo(function Panorama({name}: {name: string}) {
  if (!isCity(name)) return <span className="veil-sky" />;
  return <span className="city-camera" data-city={name}>
    <Plane city={name} layer={0} />
    <span className="city-stars" />
    <span className="city-cloud" />
    <Plane city={name} layer={1} />
    <span className="city-mist" />
    {name === '沉没的废墟' ? <svg className="city-fish" viewBox="0 0 200 90" fill="#021b30">
      {[[0,40,1],[38,18,.6],[72,52,1.1],[93,23,.75],[140,40,.83],[31,72,.48],[120,72,.53]].map(([x,y,s]) =>
        <path key={x} transform={`translate(${x} ${y}) scale(${s})`} d="M0 -9L11 -1Q31 -16 48 0Q33 13 11 1L0 9L3 0Z" />)}
    </svg> : name === '上海' || name === '香港' ? <span className="city-boat">
      <svg viewBox="0 0 140 60"><path fill="#091524" d="M3 43H134L119 56H19ZM30 41V29H44V19H90V29H112V41Z"/><path stroke="#ffe6b6" strokeWidth="5" strokeDasharray="6 3" d="M34 35h72M47 24h40"/><path stroke="#091524" strokeWidth="2" d="M70 19V4"/><circle cx="70" cy="5" r="3" fill="#ff846c"/></svg>
    </span> : <span className="city-birds"><i/><i/><i/><i/><i/></span>}
    <Plane city={name} layer={2} />
    {name === '纽约' ? <span className="city-traffic" /> : <span className="city-beacon" />}
  </span>;
});

export function CityAir({ name, awakened, model }: { name: string; awakened: boolean; model?: {kind?:string;leader?:string;still:boolean} }) {
  const air = name === '沉没的废墟' ? 'bubbles' : /莫斯科|雪|冰|冻原|亚伯拉罕湖/.test(name) ? 'snow'
    : /佛罗伦萨|巴塞罗那|沙漠|死者之城|开罗|劣地/.test(name) ? 'sun'
    : /伦敦|切尔诺贝利|雾|武陵源|海|遗迹|神庙/.test(name) && name !== '上海' ? 'mist'
    : /京都|杭州/.test(name) ? 'petals' : /香港|上海|纽约|巴黎|洛杉矶/.test(name) ? 'rain' : 'night';
  return <span aria-hidden="true" className="veil-air" data-weather={air} data-awake={awakened}>
    {model && isCity(name) ? <span className="world-miniature" data-city={name}>
      <span className="world-sky"><Plane city={name} layer={0} mini/></span>
      <Globe tile name={name} {...model}/>
    </span> : <Panorama name={name} />}
    <span className="veil-haze" />
    {Array.from({ length: air === 'snow' || air === 'rain' ? 34 : 17 }, (_, i) => <i key={i} style={{
      left: `${(i * 47 + 3) % 100}%`, animationDelay: `-${i * 1.71}s`, animationDuration: `${air === 'rain' ? .75 + i%8/10 : 4 + i % 6}s`,
    }} />)}
    {awakened && <svg className="veil-eye" viewBox="-60 -60 120 120" fill="none" stroke="currentColor">
      <circle r="54"/><circle r="49" strokeDasharray="1 4" strokeWidth="5"/>
      <path d="M0-50 43 25H-43Z M0 50 43-25H-43Z M-36 0Q0-34 36 0Q0 34-36 0Z"/>
      <circle r="13"/><path d="M0-11Q9 0 0 11Q-9 0 0-11" fill="currentColor"/>
    </svg>}
  </span>;
}

const accents: Record<City,string> = {
  伦敦:'雾渡泰晤士河', 佛罗伦萨:'穹顶上的余晖', 莫斯科:'雪落金顶', 京都:'暮樱与塔影', 上海:'浦江夜航', 香港:'维港雨幕',
  纽约:'不眠之桥', 切尔诺贝利:'寂静游乐园', 死者之城:'黑日之下', 沉没的废墟:'深海回廊',
};
const states = ['常态','争夺中','我方领先','对方领先'];
const sequence = [0, 3, 1, 2];
export function CityGallery({ initial, theatre }: { initial: string; theatre?:boolean }) {
  const [city, setCity] = useState<City>(isCity(initial) ? initial : cities[0]);
  const [mode, setMode] = useState(0);
  const [playing, setPlaying] = useState(false);
  useEffect(() => {
    if (!playing) return;
    const timer = window.setTimeout(() => {
      const next = sequence[sequence.indexOf(mode) + 1];
      setMode(next);
      if (next === 2) setPlaying(false);
    }, mode === 0 ? 1200 : 2400);
    return () => window.clearTimeout(timer);
  }, [playing, mode]);
  const leader = mode === 2 ? 'mine' : mode === 3 ? 'theirs' : undefined;
  return <main className={theatre?'city-gallery st-gallery':'city-gallery'}>
    <header><span>✧　隐秘世界　／　帷幕之下</span><a href={theatre?'?cities='+city:'?theatre='+city}>{theatre?'城市巡览':'星仪剧场 3D'}</a><a href="/">返回游戏</a></header>
    <section aria-label="城市战场预览">
      {theatre ? <Theatre key={city} city={city}/> : <><div className="city-heading">
        <h1>{city}<small>{accents[city]}</small></h1>
        <button className="city-play" onClick={() => {
          if (!playing) setMode(0);
          setPlaying(!playing);
        }}><span aria-hidden="true">{playing ? 'Ⅱ' : '▶'}</span> {playing ? '停止演示' : '播放争夺'}</button>
        <div className="city-switch">{states.map((label, i) => <button key={label} aria-pressed={i===mode} onClick={() => { setPlaying(false); setMode(i); }}>{label}</button>)}</div>
      </div>
      <div className="city-window" key={city} onPointerMove={lookAround} data-leader={leader}>
        <CityAir name={city} awakened={mode===1}/>
        {mode>0 && <span className="city-badge" role="status" key={mode}>{states[mode]}</span>}
      </div>
      </>}
      <nav aria-label="选择城市">{cities.map(name => <button key={name} aria-pressed={city===name} onClick={() => setCity(name)}>
        <span aria-hidden="true" className="city-mini"><Plane city={name} layer={0} mini/><Plane city={name} layer={1} mini/></span>{name}
      </button>)}</nav>
      <p>{theatre?'选择地区，再点选调查、战斗或秘密等效果进行预演。':'滑动画面可改变视角。巡览中的争夺仅作演示，不影响牌局。'}</p>
    </section>
  </main>;
}
