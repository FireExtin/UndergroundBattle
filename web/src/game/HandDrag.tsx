import { useEffect, useRef, useState } from 'react';
import type { PointerEvent } from 'react';
import type { Card, CardDefinition, Icons, LegalAction, View } from './types';
import { trail } from './cardMotion';
import { visibleCard } from './CardTile';
import { cue } from './sound';
import { cardScanUrl } from './cardScans';

export type Drop = { kind: 'deploy' | 'conceal' | 'asset' | 'play' | 'activate'; targetId?: string; region?: number };
export type Drag = { card: Card; actions: LegalAction[]; drop?: Drop };

export function regionModes(actions: LegalAction[], index: number) {
  return (['deploy', 'conceal', 'play'] as const).filter(kind => actions.some(a => !a.targetId && a.region === index && a.kind === kind));
}

export function DropZones({ drag, index }: { drag: Drag; index: number }) {
  const modes = regionModes(drag.actions, index);
  if (!modes.length) return null;
  return <div className="veil-zones" aria-hidden="true">
    {modes.map(kind => <span key={kind} data-hot={drag.drop?.region === index && drag.drop.kind === kind}>
      {kind === 'deploy' ? '正面' : kind === 'play' ? '施放' : '秘密'}
    </span>)}
  </div>;
}

export function Matchup({ totals, team, bonus }: { totals?: [Icons, Icons]; team: number; bonus: Icons }) {
  return <div className="world-matchup">{([['调查','investigation'], ['战斗','combat'], ['势力','influence']] as const).map(([name, key]) => {
    const ours = totals?.[team][key], theirs = totals?.[1-team][key];
    const after = (ours ?? 0) + bonus[key];
    return <span key={key}>{name} {ours === undefined || theirs === undefined ? '+' + bonus[key] :
      <>{ours}:{theirs} → <b data-gain={after > theirs && ours <= theirs}>{after}:{theirs}</b></>}</span>;
  })}</div>;
}

export function BattleForecast({ drag, view, team, definition, resources }: {
  drag: Drag; view: View; team: number; definition?: CardDefinition; resources: number;
}) {
  const { card, actions, drop } = drag;
  if (!drop) return null;
  const region = view.regions.find(r => r.index === drop.region);
  const player = view.players.find(p => p.id === drop.targetId);
  const target = view.regions.flatMap(r => r.characters).find(c => c.instanceId === drop.targetId);
  const selected = actions.filter(a => (drop.targetId || a.kind === drop.kind) && a.region === drop.region && a.targetId === drop.targetId);
  const icons = drop.kind === 'deploy' && (definition?.icons?.permanent ?? definition?.permanentIcons ?? card.icons);
  const price = card.effectiveCost ?? card.cost ?? definition?.cost;
  const estimate = (drop.kind === 'deploy' || drop.kind === 'play') && selected.length === 1 &&
    !selected[0].option && !selected[0].costSelected && !selected[0].amountRange && selected[0].amount === undefined &&
    !card.costAppearance && !definition?.costAppearance && price !== undefined && price >= 0 && price <= resources;
  const destination = region?.name ?? player?.name ?? (target && visibleCard(target,view.you).name);
  return <div className="world-forecast" aria-label="拖牌预演">
    <strong>{drop.kind === 'asset' ? '建立资产' : drop.kind === 'conceal' ? '秘密派遣' : card.name}
      {destination && ' → ' + destination}</strong>
    {estimate && <span>预计耗费 {price} · 剩余 {resources - price}</span>}
    {icons && <Matchup totals={region?.iconsByTeam} team={team} bonus={icons}/>}
    <small>{selected.length > 1 ? '松手后选择行动与费用' : icons ? '牌面增量 · 左为我方，未计额外效果' :
      drop.kind === 'conceal' ? '背面入场，暂不计入正面图标' : '松开后确认 · 拖回取消'}</small>
  </div>;
}

export function FloatingCard({ drag, color }: { drag: Drag; color?: string }) {
  return <div aria-hidden="true" className="veil-flying" data-faction={color?.replace(/色$/, "")} data-secret={drag.drop?.kind === 'conceal'}>
    <i className="st-float-ring" />
    <div><img alt="" src={cardScanUrl(drag.card.cardId)} /><span>✧</span></div>
  </div>;
}

function destination(container: HTMLElement, actions: LegalAction[], x: number, y: number): Drop | undefined {
  const hit = document.elementFromPoint(x, y);
  if (!hit || !container.contains(hit)) return;
  const bank = hit.closest<HTMLElement>('.hg-mine-edge');
  if (bank && actions.some(a => a.kind === 'asset')) {
    const box = bank.getBoundingClientRect();
    const alsoPlayer = [...bank.querySelectorAll<HTMLElement>('[data-player-zone]')].some(zone =>
      actions.some(a => a.targetId === zone.dataset.playerZone));
    if (!alsoPlayer || x >= box.left + box.width * .68) return { kind: 'asset' };
  }
  const piece = hit.closest<HTMLElement>('.hg-region-piece [data-card-instance]');
  const zone = hit.closest<HTMLElement>('[data-player-zone]');
  const targetId = piece?.dataset.cardInstance ?? (!hit.closest('[data-card-instance]') ? zone?.dataset.playerZone : undefined);
  if (targetId) {
    const match = actions.find(a => a.targetId === targetId);
    if (match && (match.kind === 'play' || match.kind === 'activate')) return { kind: match.kind, targetId };
  }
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
  const start = useRef<{ pointer: number; x: number; y: number; card: Card; actions: LegalAction[]; moving: boolean; tint: string } | null>(null);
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
      if (!node || !card || (disabled && event.pointerType !== 'touch')) return;
      const actions = disabled ? [] : view.legalActions.filter(action => action.cardId === card.instanceId && (action.targetId
        ? (action.kind === 'play' || action.kind === 'activate') && action.region === undefined && !action.selected && !action.allocations &&
          (view.players.some(p => p.id === action.targetId) || view.regions.some(r => r.characters.some(c => c.instanceId === action.targetId)))
        : ['asset', 'deploy', 'conceal'].includes(action.kind) || action.kind === 'play' && action.region !== undefined));
      node.setPointerCapture?.(event.pointerId);
      start.current = { pointer: event.pointerId, x: event.clientX, y: event.clientY, card, actions, moving: false, tint: getComputedStyle(node).getPropertyValue('--faction') };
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
        if (table.dataset.astral !== 'true' && table.dataset.motion !== 'off') trail(x,y,drop?.kind==='conceal',from.tint);
        last.current={x,y,time:event.timeStamp};
      }
      table.style.setProperty('--fly-x', x + 'px');
      table.style.setProperty('--fly-y', y + 'px');
      if ((drag?.drop?.kind === 'conceal') !== (drop?.kind === 'conceal')) cue('flip');
      if (!drag || drop?.region !== drag.drop?.region || drop?.kind !== drag.drop?.kind || drop?.targetId !== drag.drop?.targetId)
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
    onContextMenu(event: React.MouseEvent) {
      if (start.current || suppressClick.current) event.preventDefault();
    },
    onClickCapture(event: React.MouseEvent) {
      if (suppressClick.current && event.detail) { event.stopPropagation(); suppressClick.current = false; }
    },
  };
  return { drag, handlers };
}
