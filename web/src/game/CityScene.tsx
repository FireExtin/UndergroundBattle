import { memo, useEffect, useRef, useState } from 'react';
import type { PointerEvent } from 'react';
import { cities, isCity, paint, type City } from './cityPaint';
import './city.css';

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
  return <span className="city-camera">
    <Plane city={name} layer={0} />
    <span className="city-stars" />
    <span className="city-cloud" />
    <Plane city={name} layer={1} />
    <span className="city-mist" />
    {name === '上海' || name === '香港' ? <span className="city-boat">
      <svg viewBox="0 0 140 60"><path fill="#091524" d="M3 43H134L119 56H19ZM30 41V29H44V19H90V29H112V41Z"/><path stroke="#ffe6b6" strokeWidth="5" strokeDasharray="6 3" d="M34 35h72M47 24h40"/><path stroke="#091524" strokeWidth="2" d="M70 19V4"/><circle cx="70" cy="5" r="3" fill="#ff846c"/></svg>
    </span> : <span className="city-birds"><i/><i/><i/><i/><i/></span>}
    <Plane city={name} layer={2} />
    <span className="city-beacon" />
  </span>;
});

export function CityAir({ name, awakened }: { name: string; awakened: boolean }) {
  const air = /莫斯科|雪|冰|冻原|亚伯拉罕湖/.test(name) ? 'snow'
    : /佛罗伦萨|巴塞罗那|沙漠|死者之城|开罗|劣地/.test(name) ? 'sun'
    : /伦敦|雾|武陵源|海|遗迹|神庙/.test(name) && name !== '上海' ? 'mist'
    : /京都|杭州/.test(name) ? 'petals' : /香港|上海|纽约|巴黎|洛杉矶/.test(name) ? 'rain' : 'night';
  return <span aria-hidden="true" className="veil-air" data-weather={air} data-awake={awakened}>
    <Panorama name={name} />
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
};
const states = ['常态','争夺中','我方领先','对方领先'];
export function CityGallery({ initial }: { initial: string }) {
  const [city, setCity] = useState<City>(isCity(initial) ? initial : cities[0]);
  const [mode, setMode] = useState(0);
  const leader = mode === 2 ? 'mine' : mode === 3 ? 'theirs' : undefined;
  return <main className="city-gallery">
    <header><span>✧　隐秘世界　／　帷幕之下</span><a href="/">返回游戏</a></header>
    <section aria-label="城市战场预览">
      <div className="city-heading">
        <h1>{city}<small>{accents[city]}</small></h1>
        <div className="city-switch">{states.map((label, i) => <button key={label} aria-pressed={i===mode} onClick={() => setMode(i)}>{label}</button>)}</div>
      </div>
      <div className="city-window" key={city} onPointerMove={lookAround} data-leader={leader}>
        <CityAir name={city} awakened={mode===1}/>
        {mode>0 && <span className="city-badge" key={mode}>{states[mode]}</span>}
      </div>
      <nav aria-label="选择城市">{cities.map(name => <button key={name} aria-pressed={city===name} onClick={() => setCity(name)}>
        <span aria-hidden="true" className="city-mini"><Plane city={name} layer={0} mini/><Plane city={name} layer={1} mini/></span>{name}
      </button>)}</nav>
      <p>在画面上滑动，感受远近景变化。这里的局势只作演示，不影响牌桌。</p>
    </section>
  </main>;
}
