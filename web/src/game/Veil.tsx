import { lazy, Suspense } from 'react';
import type { CSSProperties } from 'react';

const Astrolabe = lazy(() => import('./Astrolabe'));
export const Dial = () => typeof ResizeObserver !== 'undefined' && typeof matchMedia === 'function' &&
  <Suspense fallback={null}><Astrolabe /></Suspense>;

export function CityAir({ name, awakened }: { name: string; awakened: boolean }) {
  const air = /莫斯科|雪|冰/.test(name) ? 'snow' : /佛罗伦萨|沙漠|埃及|开罗/.test(name) ? 'sun' : /伦敦|雾/.test(name) ? 'mist' : 'night';
  return <span aria-hidden="true" className="veil-air" data-weather={air} data-awake={awakened}>
    <span className="veil-sky" />
    <span className="veil-haze" />
    {Array.from({ length: 17 }, (_, i) => <i key={i} style={{
      left: `${(i * 47 + 3) % 100}%`, animationDelay: `-${i * 1.71}s`, animationDuration: `${4 + i % 6}s`,
    } as CSSProperties} />)}
    {awakened && <svg className="veil-eye" viewBox="-60 -60 120 120" fill="none" stroke="currentColor">
      <circle r="54"/><circle r="49" strokeDasharray="1 4" strokeWidth="5"/>
      <path d="M0-50 43 25H-43Z M0 50 43-25H-43Z M-36 0Q0-34 36 0Q0 34-36 0Z"/>
      <circle r="13"/><path d="M0-11Q9 0 0 11Q-9 0 0-11" fill="currentColor"/>
    </svg>}
  </span>;
}
