import { useLayoutEffect, useState } from 'react';
import type { RefObject } from 'react';
import type { StackEffect } from './types';

type Box = { x: number; y: number; w: number; h: number };
type Geometry = { source: Box | null; targets: Box[]; width: number; height: number };

const boxOf = (element: Element | null): Box | null => {
  const rect = element?.getBoundingClientRect();
  return rect?.width ? { x: rect.left, y: rect.top, w: rect.width, h: rect.height } : null;
};

const targetElement = (root: HTMLElement, id: string) => {
  const region = /^region:(\d+)$/.exec(id);
  if (region) return root.querySelector(`#hg-region-${region[1]} .hg-region-center`);
  const quoted = JSON.stringify(id);
  return root.querySelector(`[data-card-instance=${quoted}], [data-attachment-instance=${quoted}], [data-player-target=${quoted}], [data-zone-target=${quoted}]`)
    ?? root.querySelector(`[data-player-zone=${quoted}]`);
};

// Point where the ray from the box centre towards (tx, ty) leaves the box.
const edge = (box: Box, tx: number, ty: number, gap: number) => {
  const cx = box.x + box.w / 2, cy = box.y + box.h / 2, dx = tx - cx, dy = ty - cy;
  const scale = Math.min(Math.abs(dx) ? box.w / 2 / Math.abs(dx) : Infinity, Math.abs(dy) ? box.h / 2 / Math.abs(dy) : Infinity);
  const length = Math.hypot(dx, dy) || 1;
  return { x: cx + dx * scale + dx / length * gap, y: cy + dy * scale + dy / length * gap };
};

const curve = (source: Box, target: Box) => {
  const tc = { x: target.x + target.w / 2, y: target.y + target.h / 2 }, sc = { x: source.x + source.w / 2, y: source.y + source.h / 2 };
  const start = edge(source, tc.x, tc.y, 4), end = edge(target, sc.x, sc.y, 8);
  const mx = (start.x + end.x) / 2, my = (start.y + end.y) / 2, dx = end.x - start.x, dy = end.y - start.y;
  return `M${start.x},${start.y} Q${mx - dy * .22},${my + dx * .22} ${end.x},${end.y}`;
};

// The top stack effect points at its targets: a dashed arrow from the spotlight (or the response panel)
// to every live target, and while the spotlight is up the board dims except for those targets.
export function TargetArrows({ root, effect, spotlight, version, route, side }: { route?: { from: string; to: string }; side?: string; root: RefObject<HTMLElement | null>; effect?: StackEffect; spotlight: boolean; version: number }) {
  const [geometry, setGeometry] = useState<Geometry | null>(null);
  useLayoutEffect(() => {
    if (!effect && !route) { setGeometry(null); return; }
    const measure = () => {
      const host = root.current;
      if (!host) return;
      setGeometry({
        source: boxOf(route ? targetElement(host, route.from) : host.querySelector(spotlight ? '.hg-spotlight-card, .hg-response-layer.hg-spotlight' : '.hg-response-layer-active')),
        targets: (route ? [route.to] : [...(effect?.targetSummaries || []).filter(target => target.status !== 'missing').map(target => target.instanceId), ...(effect?.region === undefined ? [] : [`region:${effect.region}`])])
          .filter((id, index, ids) => ids.indexOf(id) === index).map(id => boxOf(targetElement(host, id))).filter(box => box !== null),
        width: window.innerWidth, height: window.innerHeight,
      });
    };
    measure();
    const settled = setTimeout(measure, 280);
    window.addEventListener('resize', measure);
    window.addEventListener('scroll', measure, true);
    return () => { clearTimeout(settled); window.removeEventListener('resize', measure); window.removeEventListener('scroll', measure, true); };
  }, [effect?.id, spotlight, version, route?.from, route?.to]);
  if ((!effect && !route) || !geometry || (!spotlight && !geometry.targets.length)) return null;
  const { source, targets, width, height } = geometry;
  const pad = 6;
  return <svg className="hg-target-arrows" data-side={route ? "route" : side} data-spotlight={spotlight || undefined} width={width} height={height} viewBox={`0 0 ${width} ${height}`} aria-hidden="true">
    <defs>
      <mask id="hg-spot-mask"><rect width={width} height={height} fill="white" />{targets.map((box, index) => <rect key={index} x={box.x - pad} y={box.y - pad} width={box.w + pad * 2} height={box.h + pad * 2} rx={10} fill="black" />)}</mask>
      <marker id="hg-arrow-head" viewBox="0 0 10 10" refX="7" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse"><path d="M0,0 L10,5 L0,10 z" /></marker>
    </defs>
    {spotlight && <rect className="hg-spot-dim" width={width} height={height} mask="url(#hg-spot-mask)" />}
    {targets.map((box, index) => <g key={index}>
      <rect className="hg-target-frame" x={box.x - pad} y={box.y - pad} width={box.w + pad * 2} height={box.h + pad * 2} rx={10} />
      {source && <path className="hg-target-arrow" d={curve(source, box)} markerEnd="url(#hg-arrow-head)" />}
    </g>)}
  </svg>;
}
