import { useEffect, useMemo, useRef, useState } from 'react';
import type { Action, View } from './types';
import { continuousPassAction, passModes, passRunStop, topTargetsMe } from './continuousPass';
import type { PassMode, PassRun } from './continuousPass';

const noop = () => {};

/** Opt-in convenience for empty windows; every submission still follows the command pipeline. */
export function AutoPass({ view, busy, uncertain, connection, onAction, enabled, onEnabledChange, interacting = false, manualEpoch = 0, inspecting = false, onActivityChange = noop }: {
  view: View; busy: boolean; uncertain: boolean;
  connection: 'connecting' | 'online' | 'offline'; onAction: (action: Action) => void;
  enabled: boolean; onEnabledChange: (enabled: boolean) => void;
  inspecting?: boolean; interacting?: boolean; manualEpoch?: number; onActivityChange?: (active: boolean) => void;
}) {
  // Deliberately local: refresh, navigation and a changed table/seat never re-arm a run.
  const [run, setRun] = useState<PassRun | null>(null);
  const [noticeState, setNoticeState] = useState({ text: '', turn: view.turn });
  const setNotice = (text: string) => setNoticeState({ text, turn: view.turn });
  // A stop notice stays readable through the end of its turn, then clears once the next turn reaches its action phase.
  const notice = noticeState.turn === view.turn || view.phase !== 'action' ? noticeState.text : '';
  const [lastAutoKey, setLastAutoKey] = useState('');
  const sent = useRef('');
  const submit = useRef(onAction);
  submit.current = onAction;
  const context = { uncertain, connection, interacting, manualEpoch };
  const stopReason = run ? passRunStop(view, run, context) : '';
  const active = !!run && !stopReason;
  const member = view.responseWindow?.members.find(item => item.playerId === view.you);
  const clock = useMemo(() => member?.deadlineMs !== undefined && view.serverNowMs !== undefined
    ? { remaining: member.deadlineMs - view.serverNowMs, at: performance.now() } : null,
  [view.responseWindow?.id, member?.deadlineMs, view.serverNowMs]);
  const remaining = () => clock ? Math.max(0, clock.remaining - (performance.now() - clock.at)) : null;
  // 跳过无关 also skips responding to what you just did yourself, and the quiet start/end windows.
  const ownTop = view.stack.at(-1)?.controller === view.you;
  const idleResponse = view.responseWindow && member?.status === 'undecided' && (!view.responseWindow.canBegin || ownTop)
    ? { kind: 'passResponse', windowId: view.responseWindow.id } as Action : null;
  const passes = view.legalActions.filter(action => action.kind === 'pass');
  const quietStep = (view.phase === 'start' || view.phase === 'end') && !view.stack.length && passes.length === 1;
  const legacyPass = !enabled || run ? null
    : view.responseWindow ? idleResponse
    : view.legalActions.length === 1 && view.legalActions[0].kind === 'pass' ? view.legalActions[0]
    : quietStep ? passes[0] : null;
  const seatTurn = JSON.stringify([view.roomId, view.you, view.turn]);
  const [quietTurn, setQuietTurn] = useState('');
  const senator = view.regions.some(r => r.characters.some(c => c.cardId === 'XQ22' && !c.faceDown));
  const quiet = senator && quietTurn === seatTurn && !run;
  // The room exposes source hints, not legal response payloads, before a player begins composing.
  const sources = view.responseWindow
    ? view.responseWindow.previewSources || []
    : view.legalActions.filter(a => a.kind !== 'pass' && a.kind !== 'inspect-hidden');
  const onlySenator = sources.length > 0 && sources.every(a => a.kind === 'activate' && a.abilityId === 'batch3-xq22-orient');
  const keepOpen = topTargetsMe(view) || inspecting || (view.responseWindow?.canBegin && !sources.length);
  const pass = active ? continuousPassAction(view, remaining())
    : quiet && keepOpen ? null
    : quiet && onlySenator ? continuousPassAction(view, remaining())
    : quiet && sources.length ? null : legacyPass;
  const key = pass ? JSON.stringify([view.roomId, view.you, view.version, pass.kind, pass.windowId]) : '';
  const canPass = (active || quiet || enabled && !run) && !view.pause && view.status === 'playing' && !view.pendingChoice && !view.waitingChoice
    && !interacting && !!pass && !busy && !uncertain && connection === 'online';
  const latest = useRef({ canPass, key, pass, active: active || quiet, remaining });
  latest.current = { canPass, key, pass, active: active || quiet, remaining };

  useEffect(() => {
    if (run && stopReason) { setRun(null); setNotice(stopReason); }
  }, [run, stopReason]);
  useEffect(() => { onActivityChange(active); return () => onActivityChange(false); }, [active, onActivityChange]);

  useEffect(() => {
    if (!canPass || !pass || sent.current === key) return;
    const timer = setTimeout(() => {
      const current = latest.current;
      if (!current.canPass || current.key !== key || !current.pass || sent.current === key) return;
      if (current.active && current.pass.kind === 'passResponse' && !((current.remaining() ?? 0) > 0)) return;
      sent.current = key; setLastAutoKey(key);
      submit.current(current.pass);
    }, 550);
    return () => clearTimeout(timer);
    // New versions or changed eligibility cancel the pending window before a submission.
  }, [canPass, key]);

  const status = active ? '连续模式已开启'
    : quiet && onlySenator && canPass ? '仅议员可发动，本回合自动让过'
    : !enabled ? '关闭 · 由你手动让过'
    : view.pause ? '牌桌已暂停，自动让过已暂停'
    : view.status !== 'playing' ? '对局已结束，自动让过已暂停'
    : view.pendingChoice || view.waitingChoice ? '正在等待选择，自动让过已暂停'
    : view.responseWindow && !idleResponse ? '连锁决定期间，自动让过已暂停'
    : uncertain || busy ? '等待上一行动确认'
    : connection !== 'online' ? '连接恢复后继续'
    : !pass ? '有可用行动或等待他人，自动让过已暂停'
    : lastAutoKey === key ? '已自动让过，等待牌桌同步'
    : '当前仅能让过，将自动继续';

  const proposed = (mode: PassMode): PassRun => ({ roomId: view.roomId, you: view.you, turn: view.turn, mode, manualEpoch });
  const startBlocked = passRunStop(view, proposed('turn'), context);
  const start = (mode: PassMode) => { if (busy || startBlocked) return; setNotice(''); setQuietTurn(''); setRun(proposed(mode)); };
  const runLabel = passModes.find(option => option.value === run?.mode)?.label;
  const continuousNotice = view.status !== 'playing' ? startBlocked : notice || startBlocked || '未开启';
  const cancel = () => { setRun(null); setNotice('已取消连续让过'); onActivityChange(false); };

  return <div className={`hg-auto-pass ${enabled ? 'hg-auto-pass-enabled' : ''}`}>
    {active && <div className="hg-pass-banner" role="status" aria-label="连续让过横幅">{runLabel} · 进行中<button type="button" className="hg-button hg-button-primary" onClick={cancel}>点此取消</button></div>}
    <label><input type="checkbox" role="switch" aria-label="跳过无关" checked={enabled} onChange={event => { if (run) cancel(); onEnabledChange(event.target.checked); }} /><span>跳过无关</span></label>
    <span role="status">{status}</span><small>跳过你做不了事的窗口、对你自己动作的响应，以及开始/结束阶段；对手出牌时仍停下给你响应。</small>
    {senator && view.status==='playing' && <label className="st-senator" title="仅剩州议员的横置或重置时让过。其他行动、指定我方的效果和选择仍会停下。">
      <input type="checkbox" role="switch" aria-label="本回合忽略议员" checked={quiet} disabled={!!run}
        onChange={event=>setQuietTurn(event.target.checked?seatTurn:'')}/>
      <span>本回合忽略议员</span><small>仅剩议员可发动时让过</small>
    </label>}
    <section className="hg-continuous-pass" aria-label="连续让过" data-continuous-pass={active ? run?.mode : 'off'}>
      <div className="hg-pass-modes">{passModes.map(option => run?.mode === option.value
        ? <button key={option.value} type="button" className="hg-button hg-button-primary" aria-pressed="true" onClick={cancel}>取消{option.label}</button>
        : <button key={option.value} type="button" className="hg-button hg-button-quiet" title={option.hint} disabled={busy || !!startBlocked || !!run} onClick={() => start(option.value)}>{option.label}</button>)}</div>
      <span role="status" aria-label="连续让过状态">{active ? `${runLabel}已开启${busy || uncertain ? ' · 等待上一行动确认' : topTargetsMe(view) ? ' · 对方指定了你的牌，请你决定' : !pass ? ' · 等待你的合法窗口' : lastAutoKey === key ? ' · 已提交让过，等待同步' : ''}` : continuousNotice}</span>
      <small>只管本回合；遇到选择、暂停、断线或你手动操作时停止。</small>
    </section>
  </div>;
}
