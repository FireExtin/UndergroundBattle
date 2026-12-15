import { useLayoutEffect, useRef, type ReactNode } from 'react';

type Box = Pick<DOMRect, 'left' | 'right' | 'top' | 'bottom'>;
type Size = Pick<DOMRect, 'width' | 'height'>;
export type PlayAnchor = { id?: string; district?: number; stack?: boolean };

// Try all four sides, then the open lanes between legal targets. Prefer short pointer travel.
export function placeBar(arena: Box, source: Box, bar: Size, targets: Box[], reserved: Box[] = []) {
  const gap = 9;
  const { width: w, height: h } = bar;
  const cx = (source.left + source.right) / 2, cy = (source.top + source.bottom) / 2;
  const left = (x: number) => Math.max(arena.left, Math.min(x, arena.right - w));
  const top = (y: number) => Math.max(arena.top, Math.min(y, arena.bottom - h));
  const avoid = [source, ...targets, ...reserved];
  const xs = new Set([left(cx - w / 2), arena.left, left(arena.right)]);
  const ys = new Set([top(cy - h / 2), arena.top, top(arena.bottom)]);
  for (const r of avoid) {
    xs.add(left(r.left - w - gap)); xs.add(left(r.right + gap));
    ys.add(top(r.top - h - gap)); ys.add(top(r.bottom + gap));
  }
  let score = Infinity, best = { x: 0, y: 0 };
  for (const x of xs) for (const y of ys) {
    let cost = Math.hypot(x + w / 2 - cx, y + h / 2 - cy);
    for (let i = 0; i < avoid.length && cost < score; i++) {
      const r = avoid[i];
      const dx = Math.min(x + w, r.right + 5) - Math.max(x, r.left - 5);
      const dy = Math.min(y + h, r.bottom + 5) - Math.max(y, r.top - 5);
      // In tight spaces protecting a pick always comes before keeping the hand in view.
      if (dx > 0 && dy > 0) cost += i > targets.length ? 750 + dx * dy / 50 : 100000 + dx * dy;
    }
    if (cost < score) { score = cost; best = { x, y }; }
  }
  return best;
}

function findAnchor(root: HTMLElement, anchor: PlayAnchor) {
  if (anchor.id) {
    const id = CSS.escape(anchor.id);
    const node = root.querySelector<HTMLElement>(`[data-card-instance="${id}"],[data-attachment-instance="${id}"],[data-player-target="${id}"],[data-zone-target="${id}"]`);
    if (node) return node;
  }
  if (anchor.district !== undefined) return root.querySelector<HTMLElement>(`[data-region-index="${anchor.district}"]`);
  return root.querySelector<HTMLElement>(anchor.stack ? '.astral-spell, .hg-incoming-badge' : '.hg-mine-edge');
}

export function PlayBar({ anchor, title, children, onClose, onDetails }: {
  anchor: PlayAnchor; title: string; children: ReactNode;
  onDetails: () => void; onClose?: () => void;
}) {
  const panel = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    // A restored response can mount with the table, before its parent ref is attached.
    const node = panel.current!, table = node.closest('.hg-table')!;
    const arena = table.querySelector<HTMLElement>('.hg-arena')!;
    const source = findAnchor(arena, anchor);
    let frame = 0;
    const move = () => {
      const box = arena.getBoundingClientRect();
      // The flat board uses display:contents and puts the hand in a separate grid row.
      const area = box.width ? box : arena.querySelector('.hg-play-area')!.getBoundingClientRect();
      const bottom = box.width ? box.bottom : arena.querySelector('.hg-hand-dock')!.getBoundingClientRect().bottom;
      const edges = { left: Math.max(0, area.left) + 5, right: Math.min(window.innerWidth, area.right) - 5,
        top: Math.max(0, area.top) + 5, bottom: Math.min(window.innerHeight, bottom) - 5 };
      const r = source?.getBoundingClientRect();
      const visible = (b: Box) => b.right > b.left && b.bottom > b.top && b.right > edges.left && b.left < edges.right && b.bottom > edges.top && b.top < edges.bottom;
      const origin = r && visible(r) ? r : { ...edges, top: edges.bottom - 1 };
      const avoid = Array.from(arena.querySelectorAll('[data-card-targeted=true], [data-region-targeted=true] .hg-region-center, [data-player-target], [data-zone-target]'))
        .filter(item => item !== source).map(item => item.getBoundingClientRect()).filter(visible);
      const reserved = Array.from(arena.querySelectorAll('.hg-team-edge, .hg-hand-dock, .hg-region-center, .hg-region-piece > [data-card-instance]'))
        .map(item => item.getBoundingClientRect()).filter(visible);
      node.style.maxWidth = Math.min(390, edges.right - edges.left) + 'px';
      node.style.maxHeight = (edges.bottom - edges.top) + 'px';
      const { x, y } = placeBar(edges, origin, node.getBoundingClientRect(), avoid, reserved);
      node.style.left = Math.round(x) + 'px';
      node.style.top = Math.round(y) + 'px';
    };
    const schedule = () => { cancelAnimationFrame(frame); frame = requestAnimationFrame(move); };
    move();
    const resize = new ResizeObserver(schedule);
    resize.observe(arena); resize.observe(node);
    if (source) resize.observe(source);
    arena.addEventListener('transitionend', schedule);
    window.addEventListener('resize', schedule);
    document.addEventListener('scroll', schedule, true);
    return () => {
      resize.disconnect(); cancelAnimationFrame(frame);
      arena.removeEventListener('transitionend', schedule);
      window.removeEventListener('resize', schedule);
      document.removeEventListener('scroll', schedule, true);
    };
  }, [anchor.id, anchor.district, anchor.stack, title, children]);
  return <aside className="play-bar" aria-label="就近操作" ref={panel}>
    <header><strong>{title}</strong>
      <button type="button" className="bar-more" onClick={onDetails}>详情</button>
      {onClose && <button type="button" aria-label="收起就近操作" className="bar-close" onClick={onClose}>×</button>}
    </header>
    {children}
  </aside>;
}
