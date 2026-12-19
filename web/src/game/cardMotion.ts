import { useEffect, useLayoutEffect, useRef, type RefObject } from 'react';
import { cardScanUrl } from './cardScans';
import { cue } from './sound';
import type { Card, View } from './types';

// Transient props are painted outside the scrolling wells and never receive input.
function prop(cls:string,x:number,y:number) {
  const el=document.createElement('div');
  el.className=cls;el.setAttribute('aria-hidden','true');
  el.style.left=x+'px';el.style.top=y+'px';
  document.body.append(el);
  return el;
}
function fly(el:HTMLElement,frames:Keyframe[],duration:number) {
  const anim=el.animate(frames,{duration,easing:'cubic-bezier(.19,.68,.23,1)'});
  anim.onfinish=anim.oncancel=()=>el.remove();
}

function dealCard(target:HTMLElement,rect:DOMRect,deck:DOMRect,url:string,speed=1) {
  const el=prop('st-deal',rect.x,rect.y);
  el.style.width=rect.width+'px';el.style.height=rect.height+'px';
  const art=document.createElement('img'), back=document.createElement('span');
  art.alt='';art.src=url;back.className='st-card-back';back.textContent='✧';
  el.append(art,back);
  const x=deck.x+deck.width/2-rect.x-rect.width/2, y=deck.y+deck.height/2-rect.y-rect.height/2;
  fly(el,[
    {transform:`perspective(900px) translate(${x}px,${y}px) rotateY(180deg) rotateZ(16deg) scale(.37)`},
    {transform:`perspective(900px) translate(${.52*x}px,${.5*y-64}px) rotateY(99deg) rotateZ(8deg) scale(.99)`,offset:.38},
    {transform:'perspective(900px) translateY(-12px) scale(1.09)',offset:.82},
    {transform:'perspective(900px)'}
  ],570*speed);
  target.animate([{opacity:0},{opacity:0,offset:.8},{opacity:1}],570*speed);
}

function impact(rect:DOMRect,kind:'burn'|'land'|'secret',tint?:string,speed=1) {
  if(!rect.width||!rect.height||!Element.prototype.animate)return;
  const el=prop('st-impact',rect.x+rect.width/2,rect.y+rect.height/2);
  el.style.color=kind==='burn'?'#ff8837':kind==='secret'?'#cd87ff':tint||'#ffe493';
  const n=kind==='burn'?27:17;
  for(let i=0;i<n;i++){
    const t=i*2*Math.PI/n, x=Math.cos(t)*rect.width,y=Math.sin(t)*rect.height*.67;
    const dot=document.createElement('i');
    el.append(dot);
    dot.animate([
      {transform:`translate(${x*.25}px,${y*.25}px)`,opacity:1},
      {transform:`translate(${x}px,${y-(kind==='burn'?55:0)}px) rotate(${i*67}deg) scale(0)`,opacity:0}
    ],{duration:(510+i%4*95)*speed,easing:'ease-out'});
  }
  const ring=document.createElement('b');
  el.append(ring);
  ring.animate([{transform:'translate(-50%,-50%) rotateX(64deg) scale(.12)'},{transform:'translate(-50%,-50%) rotateX(64deg) scale(1.5)',opacity:0}],650*speed);
  fly(el,[{opacity:1},{opacity:0}],840*speed);
}

export function trail(x:number,y:number,secret:boolean,tint?:string) {
  if(!Element.prototype.animate||window.matchMedia?.('(prefers-reduced-motion: reduce)').matches)return;
  const dot=prop('st-trail',x,y);
  dot.style.color=secret?'#d598ff':tint||'#ffd282';
  fly(dot,[{opacity:.95},{opacity:0,transform:'translateY(21px) scale(.2)'}],330);
}

export function useCardMotion(tableRoot: RefObject<HTMLElement | null>, view: View, headquartersCards: Card[], astral: boolean, motion: string) {
  // Warm the browser cache with every face in your own deck, so a freshly drawn card shows its art at once.
  const deckFaces = view.yourDeck?.cards.map(item => item.cardId).join(',');
  useEffect(() => {
    for (const cardId of new Set(deckFaces?.split(',') || [])) {
      const url = cardScanUrl(cardId);
      if (url) new Image().src = url;
    }
  }, [deckFaces]);
  // New arrivals drop in from their side, reveals flip over, and cards that leave the board burn away where they stood.
  const cardSpots = useRef(new Map<string, { zone: string; rect: DOMRect; down?: boolean; art?: string | null }>());
  useLayoutEffect(() => {
    cardSpots.current.clear();
  }, [view.practice?.branch]);
  useLayoutEffect(() => {
    const zones = new Map<string, string>(), downs = new Map<string, boolean>();
    for (const region of view.regions) for (const item of region.characters) { zones.set(item.instanceId, `region-${region.index}-${item.faceDown}-${item.exhausted}`); downs.set(item.instanceId, item.faceDown); }
    for (const [zone, list] of [['hand', view.hand], ['asset', view.assets], ['grave', view.graveyard], ['score', view.scoreCards], ['hq', headquartersCards]] as const) for (const item of list) zones.set(item.instanceId, `${zone}-${item.exhausted}`);
    const previous = cardSpots.current, next = new Map<string, { zone: string; rect: DOMRect; down?: boolean; art?: string | null }>();
    const speed = motion === 'fast' ? .45 : 1;
    const calm = astral || motion === 'off' || !!window.matchMedia?.('(prefers-reduced-motion: reduce)')?.matches;
    const deck = tableRoot.current!.querySelector('.hg-player-you .hg-deck-pile')?.getBoundingClientRect();
    let played = false, flipped = false;
    for (const element of tableRoot.current!.querySelectorAll<HTMLElement>('[data-card-instance]')) {
      const id = element.dataset.cardInstance!, zone = zones.get(id);
      if (!zone || next.has(id)) continue;
      const rect = element.getBoundingClientRect(), before = previous.get(id), down = downs.get(id);
      next.set(id, { zone, rect, down, art: element.querySelector('img')?.getAttribute('src') });
      if (!previous.size || before?.zone === zone) continue;
      element.classList.remove('hg-fresh'); void element.offsetWidth; element.classList.add('hg-fresh');
      const arrived = zone.startsWith('region-') && !before?.zone.startsWith('region-');
      if (arrived) played = true;
      if (before?.down !== undefined && before.down !== down) flipped = true;
      if (calm) continue;
      if (arrived || before?.down && down === false) impact(rect,down?'secret':'land',getComputedStyle(element).getPropertyValue('--faction'),speed);
      if (!before && zone.startsWith('hand-') && deck?.width && rect.width && typeof element.animate === "function") {
        const art = cardScanUrl(view.hand.find(c=>c.instanceId===id)?.cardId);
        if(art)dealCard(element,rect,deck,art,speed);
      }
      const dx = before ? before.rect.left - rect.left : 0, dy = before ? before.rect.top - rect.top : 0;
      if (before && Math.hypot(dx, dy) > 8) element.animate?.([{ transform: `translate(${dx}px, ${dy}px) rotate(${dx > 0 ? 8 : -8}deg)` }, { transform: `perspective(700px) translate(${dx * .45}px, ${dy * .45 - 24}px) translateZ(65px) rotateY(${down ? 78 : 14}deg)` }, { transform: 'none' }], { duration: 520 * speed, easing: 'cubic-bezier(.2,.7,.2,1)' });
      else if (before && before.down !== undefined && before.down !== down) element.animate?.([{ transform: 'perspective(600px) rotateY(90deg)', filter: 'brightness(1.8)' }, { transform: 'none', filter: 'none' }], { duration: 480 * speed, easing: 'cubic-bezier(.3,.7,.3,1)' });
      else if (!before && zone.startsWith('region-')) {
        const theirs = !!element.closest('[data-side="opponent"]');
        element.animate?.([{ opacity: 0, transform: `translateY(${theirs ? -56 : 56}px) scale(1.25)`, filter: 'brightness(2)' }, { opacity: 1, transform: 'none', filter: 'none' }], { duration: 560, easing: 'cubic-bezier(.2,.8,.2,1)' });
      }
    }
    const gone = previous.size ? [...previous].filter(([id, spot]) => !next.has(id) && spot.zone.startsWith('region-')) : [];
    if (gone.length && gone.length <= 6) cue('burn'); else if (played) cue('play'); else if (flipped) cue('flip');
    if (!calm && gone.length <= 6) for (const [, spot] of gone) {
      impact(spot.rect,'burn',undefined,speed);
      const ghost = document.createElement('div');
      ghost.className = 'hg-card-ghost';
      Object.assign(ghost.style, { left: `${spot.rect.left}px`, top: `${spot.rect.top}px`, width: `${spot.rect.width}px`, height: `${spot.rect.height}px`, backgroundImage: spot.art ? `url("${spot.art}")` : '' });
      document.body.append(ghost);
      const burn = ghost.animate?.([
        { opacity: 1, transform: 'none', filter: 'none' },
        { offset: .3, opacity: 1, transform: 'scale(1.04)', filter: 'sepia(1) saturate(4) hue-rotate(-25deg) brightness(1.4)' },
        { opacity: 0, transform: 'translateY(-24px) scale(.86) rotate(-5deg)', filter: 'sepia(1) brightness(.3) blur(3px)' },
      ], { duration: 900 * speed, easing: 'ease-in' });
      if (burn) burn.onfinish = () => ghost.remove(); else ghost.remove();
    }
    cardSpots.current = next;
  }, [view.version]);
}
