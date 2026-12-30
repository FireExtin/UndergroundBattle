import { useEffect, useRef } from 'react';

export function usePressToRead<T extends HTMLElement>(read?: (target: T) => void) {
  const start = useRef<{ x: number; y: number; timer: number } | null>(null);
  const readOnHold = useRef(false);
  const cancel = () => { clearTimeout(start.current?.timer); start.current = null; };
  useEffect(() => cancel, []);
  return {
    onPointerDown(event: React.PointerEvent<T>) {
      readOnHold.current = false;
      if (!read || event.pointerType !== 'touch' || event.isPrimary === false || event.button !== 0) return;
      cancel();
      const target = event.currentTarget;
      start.current = { x: event.clientX, y: event.clientY, timer: window.setTimeout(() => {
        readOnHold.current = true;
        read(target);
      }, 500) };
    },
    onPointerMove(event: React.PointerEvent<T>) {
      if (start.current && Math.hypot(event.clientX - start.current.x, event.clientY - start.current.y) >= 9) cancel();
    },
    onPointerUp: cancel,
    onPointerCancel: cancel,
    onContextMenu(event: React.MouseEvent<T>) { if (read) event.preventDefault(); },
    onClickCapture(event: React.MouseEvent<T>) {
      if (readOnHold.current && event.detail) {
        event.stopPropagation();
        readOnHold.current = false;
      }
    },
  };
}

export function StackCardLabel({ label, onRead }: { label: string; onRead?: () => void }) {
  const press = usePressToRead<HTMLButtonElement>(onRead);
  return onRead ? <button type="button" className="hg-stack-read" aria-label={`放大阅读堆叠中的${label}`} title={label} onClick={onRead} {...press}>{label}</button> : <strong title={label}>{label}</strong>;
}
