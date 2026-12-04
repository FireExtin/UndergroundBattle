import { useState } from 'react';
import type { ReactNode } from 'react';
import type { Action, Choice, LegalAction } from './types';

/** Numeric Pending remains tied to the server's original choice and bounds. */
export function NumericChoicePanel({ choice, action, busy, onSubmit, docked = false, onPauseRoom, recoveryNotices }: {
  choice: Choice; action?: LegalAction; busy: boolean; onSubmit: (a: Action) => void;
  docked?: boolean; onPauseRoom?: () => void; recoveryNotices?: ReactNode;
}) {
  const [text, setText] = useState('');
  const guess = choice.kind === 'guessCost';
  const amount = Number(text);
  const range = action?.amountRange;
  const valid = guess ? /^[0-9]+$/.test(text) : text.trim() !== '' && Number.isSafeInteger(amount) && !!range && amount >= range.min && amount <= range.max;
  return <section className="hg-choice" data-choice-id={choice.id} role={docked ? 'dialog' : undefined} aria-label="待完成的选择" tabIndex={-1}>
    <div className="hg-choice-body">
      {recoveryNotices}
      <div className="hg-choice-heading"><h2>{choice.title}</h2><p>{guess ? '先公布所猜费用，再展示牌库顶牌。' : '输入要限制的印刷费用，包括0。此选择结算前，禁令尚未开始限制该费用。'}</p></div>
      <label className="hg-field">印刷费用<input type={guess ? 'text' : 'number'} inputMode="numeric" aria-label={guess ? '猜测印刷费用' : '禁令印刷费用'} min={range?.min} max={range?.max} step={1} value={text} disabled={busy} onChange={e => setText(e.target.value)} /></label>
    </div>
    <div className="hg-choice-footer"><button type="button" className="hg-button hg-button-primary" disabled={busy || !valid || !action}
      onClick={() => { if (valid && action && !busy) onSubmit({ ...action, choiceId: choice.id, selected: [], ...(guess ? { option: text } : { amount }) }); }}>确认费用</button>
      {onPauseRoom && <button type="button" className="hg-small-read hg-choice-pause" disabled={busy} onClick={onPauseRoom}>暂停并保存此桌</button>}
    </div>
  </section>;
}
