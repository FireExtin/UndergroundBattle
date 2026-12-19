import { useLayoutEffect, useRef, useState } from 'react';
import { rewindableSteps, seatLabel } from './PassHistory';
import { useDialogFocus } from './useDialogFocus';
import type { View } from './types';

export function PracticeHistory({ view, disabled, initialStep, onClose, onRewind }: {
  view: View; disabled: boolean; initialStep?: number; onClose: () => void; onRewind: (step: number) => void;
}) {
  const dialog = useRef<HTMLElement>(null);
  useDialogFocus(dialog, true, onClose);
  const [selection, setSelection] = useState(() =>
    initialStep === undefined ? undefined : { step: initialStep, version: view.version });
  useLayoutEffect(() => {
    dialog.current?.querySelector('li [aria-pressed=true]')?.scrollIntoView?.({ block: 'nearest' });
  }, []);
  const steps = view.practice!.steps;
  const passes = steps.filter(s => s.passed).length;
  const available = new Set(rewindableSteps(view));
  const [hidePasses, setHidePasses] = useState(false);
  const index = selection?.version === view.version ? steps.findIndex(s => s.version === selection.step) : -1;
  const selected = steps[index];
  return <div className="practice-shade">
    <section ref={dialog} className="practice-history" role="dialog" aria-modal="true" aria-label="练习行动记录" tabIndex={-1}>
      <header><div><small>人机陪练 · 第 {view.turn} 回合</small><h2>回到哪一步？</h2></div>
        <button type="button" className="hg-button hg-button-quiet" onClick={onClose}>返回牌桌</button>
      </header>
      <p>最多保留最近 60 次非让过决定。回退到所选行动之前，对手的后续行动也会撤销。</p>
      {passes > 0 && passes < steps.length && <label className="filter-passes">
        <input type="checkbox" checked={hidePasses} onChange={event => setHidePasses(event.target.checked)}/>
        隐藏让过（{passes}）<small>共 {steps.length} 步</small>
      </label>}
      <ol reversed aria-label="练习决定">{steps.slice().reverse().map((step, i) =>
        hidePasses && step.passed ? null : <li key={step.version}>
          <button type="button" aria-pressed={selected === step} disabled={!available.has(step)}
            onClick={() => setSelection({ step: step.version, version: view.version })}>
            <span>{steps.length - i}</span><small>第 {step.turn} 回合</small><b>{seatLabel(step.label)}</b>
            <span aria-hidden="true">{selected === step ? '✓' : available.has(step) ? '↶' : '–'}</span>
          </button>
        </li>)}</ol>
      <footer>
        {selected ? <p role="status">将撤销你最近的 <b>{steps.length - index}</b> 次决定，关闭自动让过。回退后无法重做。</p>
          : <p role="status">{selection ? '牌桌已变化，请重新选择。' : '最近的行动排在最上面。'}</p>}
        <button type="button" className="hg-button hg-button-primary" disabled={disabled || !selected}
          onClick={() => onRewind(selected.version)}>确认回到{selected ? `第 ${index + 1} 步` : '这步'}之前</button>
      </footer>
    </section>
  </div>;
}
