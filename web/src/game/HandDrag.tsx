import { useEffect, useRef, useState } from 'react';
import type { PointerEvent } from 'react';
import type { Card, Icons, LegalAction, View } from './types';
import { trail } from './cardMotion';
import { cue } from './sound';
import { cardScanUrl } from './cardScans';

export type Drop = { kind: 'deploy' | 'conceal' | 'asset' | 'play'; region?: number };
export type Drag = { card: Card; actions: LegalAction[]; drop?: Drop };

export function regionModes(actions: LegalAction[], index: number) {
  return (['deploy', 'conceal', 'play'] as const).filter(kind => actions.some(a => a.region === index && a.kind === kind));
}

export function DropZones({ drag, index, icons }: { drag: Drag; index: number; icons?: Icons }) {
  const modes = regionModes(drag.actions, index);
  if (!modes.length) return null;
  const preview = drag.drop?.region === index && drag.drop.kind === 'deploy' && icons;
  return <div className="veil-zones" aria-hidden="true">
    {modes.map(kind => <span key={kind} data-hot={drag.drop?.region === index && drag.drop.kind === kind}>
      {kind === 'deploy' ? '正面' : kind === 'play' ? '施放' : '秘密'}
    </span>)}
    {preview && <small>牌面增量　◈ +{preview.investigation}　⚔ +{preview.combat}　⚑ +{preview.influence}</small>}
  </div>;
}

export function FloatingCard({ drag }: { drag: Drag }) {
  return <div aria-hidden="true" className="veil-flying" data-secret={drag.drop?.kind === 'conceal'}>
    <i className="st-float-ring" />
    <div><img alt="" src={cardScanUrl(drag.card.cardId)} /><span>✧</span></div>
  </div>;
}

function destination(container: HTMLElement, actions: LegalAction[], x: number, y: number): Drop | undefined {
  const hit = document.elementFromPoint(x, y);
  if (!hit || !container.contains(hit)) return;
  if (hit.closest('.hg-mine-edge') && actions.some(a => a.kind === 'asset')) return { kind: 'asset' };
  const tile = hit.closest<HTMLElement>('.hg-region');
  if (!tile) return;
  const region = Number(tile.querySelector<HTMLElement>('[data-region-index]')?.dataset.regionIndex);
  const modes = regionModes(actions, region);
  if (!modes.length) return;
  const box = tile.getBoundingClientRect();
  return { region, kind: modes[Math.min(modes.length - 1,Math.max(0,Math.floor((x-box.left)/box.width*modes.length)))] };
}

// Dragging composes a local selection. Only an explicit action button may submit it.
export function useHandDrag(view: View, disabled: boolean, pick: (card: Card, drop: Drop) => void, read: (card: Card) => void) {
  const [drag, setDrag] = useState<Drag>();
  const start = useRef<{ pointer: number; x: number; y: number; card: Card; actions: LegalAction[]; moving: boolean } | null>(null);
  const last = useRef({x:0,y:0,time:0});
  const suppressClick = useRef(false);
  const timer = useRef<number>(undefined);
  const cancel = () => {
    clearTimeout(timer.current);
    start.current = null; setDrag(undefined);
  };
  useEffect(() => {
    cancel();
    const escape = (event: KeyboardEvent) => { if (event.key === 'Escape') cancel(); };
    window.addEventListener('keydown', escape);
    return () => { clearTimeout(timer.current); window.removeEventListener('keydown', escape); };
  }, [view.version, disabled]);
  const handlers = {
    onPointerDown(event: PointerEvent<HTMLDivElement>) {
      if (event.button !== 0 || event.isPrimary === false) return;
      suppressClick.current = false;
      const node = (event.target as Element).closest<HTMLElement>('[data-card-instance]');
      const card = view.hand.find(item => item.instanceId === node?.dataset.cardInstance);
      if (!node || !card || disabled) return;
      const actions = view.legalActions.filter(action => action.cardId === card.instanceId && !action.targetId && (['asset', 'deploy', 'conceal'].includes(action.kind) || action.kind === 'play' && action.region !== undefined));
      node.setPointerCapture?.(event.pointerId);
      start.current = { pointer: event.pointerId, x: event.clientX, y: event.clientY, card, actions, moving: false };
      if (event.pointerType === 'touch') timer.current = window.setTimeout(() => {
        suppressClick.current = true;
        cancel(); read(card);
      }, 500);
    },
    onPointerMove(event: PointerEvent<HTMLDivElement>) {
      const from = start.current;
      if (!from && event.pointerType==='mouse') {
        const card=(event.target as Element).closest<HTMLElement>('.hg-card');
        if (card) {
          const b=card.getBoundingClientRect();
          card.style.setProperty('--lean',String((event.clientX-b.left)/b.width-.5));
          card.style.setProperty('--lift',String((event.clientY-b.top)/b.height-.5));
        }
      }
      if (!from || event.pointerId !== from.pointer) return;
      const { clientX: x, clientY: y } = event;
      if (!from.moving && Math.hypot(x - from.x, y - from.y) < 9) return;
      clearTimeout(timer.current);
      if (!from.actions.length) return;
      if (!from.moving) cue('lift');
      from.moving = true;
      suppressClick.current = true;
      const table = event.currentTarget.closest('main')!;
      const drop = destination(table, from.actions, x, y);
      const field = table.querySelector<HTMLElement>('.hg-board')!;
      const rect = field.getBoundingClientRect();
      if (y > rect.top && y < rect.bottom && field.scrollWidth > rect.width) {
        if (x < rect.left + 22) field.scrollLeft -= 16;
        else if (x > rect.right - 22) field.scrollLeft += 16;
      }
      const bank=last.current.time && event.timeStamp-last.current.time<100 ? Math.max(-22,Math.min(22,(x-last.current.x)*.67)) : 0;
      table.style.setProperty('--bank',bank+'deg');
      if(event.timeStamp-last.current.time>18) {
        trail(x,y,drop?.kind==='conceal');
        last.current={x,y,time:event.timeStamp};
      }
      table.style.setProperty('--fly-x', x + 'px');
      table.style.setProperty('--fly-y', y + 'px');
      if ((drag?.drop?.kind === 'conceal') !== (drop?.kind === 'conceal')) cue('flip');
      if (!drag || drop?.region !== drag.drop?.region || drop?.kind !== drag.drop?.kind)
        setDrag({ card: from.card, actions: from.actions, drop });
    },
    onPointerUp(event: PointerEvent<HTMLDivElement>) {
      const from = start.current;
      if (!from || event.pointerId !== from.pointer) return;
      cancel();
      if (!from.moving || disabled) return;
      const drop = destination(event.currentTarget.closest('main')!, from.actions, event.clientX, event.clientY);
      if (drop) pick(from.card, drop);
    },
    onPointerCancel: cancel, onLostPointerCapture: cancel,
    onClickCapture(event: React.MouseEvent) {
      if (suppressClick.current && event.detail) { event.stopPropagation(); suppressClick.current = false; }
    },
  };
  return { drag, handlers };
}
