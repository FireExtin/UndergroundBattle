import { useEffect, useMemo, useRef, useState } from 'react';
import type { Action, CardDefinition, View } from './types';
import { continuousPassAction, passModes, passRunStop, topTargetsMe } from './continuousPass';
import type { PassMode, PassRun } from './continuousPass';
import { instanceTag } from './CardTile';

type Preferences = { seatTurn: string; muted: Map<string, string>; opponents: boolean; reserve?: string };
const defaults = (seatTurn: string): Preferences => ({seatTurn, muted: new Map(), opponents: false});
const isSenator = (a: Action) => a.kind === 'activate' && a.abilityId === 'batch3-xq22-orient';
const abilityKey = (a: Action) => JSON.stringify([a.cardId, a.abilityId]);

const noop = () => {};

/** Opt-in convenience for empty windows; every submission still follows the command pipeline. */
export function AutoPass({ definitions, view, busy, uncertain, connection, onAction, enabled, onEnabledChange, interacting = false, manualEpoch = 0, inspecting = false, onActivityChange = noop }: {
  definitions?: Map<string, CardDefinition>; view: View; busy: boolean; uncertain: boolean;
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
  // Settings are local to this seat and turn. Never issue a command to discover an ability.
  const [saved, save] = useState(() => defaults(seatTurn));
  const prefs = saved.seatTurn === seatTurn ? saved : defaults(seatTurn);
  const choices = new Map(prefs.muted);
  const visible = [...view.hand, ...view.assets, ...view.regions.flatMap(r => r.characters), ...(view.attachments ?? [])];
  for (const action of sources) {
    if (action.kind !== 'activate' || !action.abilityId || isSenator(action)) continue;
    const card = visible.find(c => c.instanceId === action.cardId && !c.faceDown);
    if (!card) continue;
    const label = view.legalActions.find(a => a.kind === 'activate' && abilityKey(a) === abilityKey(action))?.label.split('→')[0].trim();
    const ability = definitions?.get(card.cardId || '')?.abilities?.find(a => a.key === action.abilityId);
    const detail = ability?.label || label || action.abilityId;
    choices.set(abilityKey(action), (detail.includes(card.name) ? detail : card.name + ' · ' + detail) + ' #' + instanceTag(card.instanceId));
  }
  const windowId = view.responseWindow?.id;
  const opportunity = windowId && view.responseWindow?.canBegin && member?.status === 'undecided'
    && view.responseWindow.stackTopId === view.stack.at(-1)?.id && (remaining() ?? 0) > 0 ? windowId : undefined;
  const reserved = prefs.reserve !== undefined && (prefs.reserve === '' ? !!view.responseWindow?.canBegin : prefs.reserve === windowId);
  useEffect(() => {
    if (saved.seatTurn !== seatTurn) save(defaults(seatTurn));
    else if (saved.reserve === '' && opportunity) save({...saved, reserve: opportunity});
    else if (saved.reserve && saved.reserve !== windowId) save({...saved, reserve: undefined});
  }, [opportunity, windowId, saved, seatTurn]);
  const custom = !run && (prefs.opponents || prefs.muted.size > 0);
  const topPlayer = view.players.find(p => p.id === view.stack.at(-1)?.controller);
  const ownTeam = view.players.find(p => p.id === view.you)?.team;
  const skipFriendly = prefs.opponents && !!view.responseWindow && !!topPlayer && topPlayer.team === ownTeam;
  const onlySenator = quiet && sources.length > 0 && sources.every(isSenator);
  const ownStep = !view.responseWindow && view.phase === 'action' && view.activeTeam === ownTeam;
  const allMuted = sources.length > 0 && sources.every(a => isSenator(a) ? quiet :
    !ownStep && a.kind === 'activate' && prefs.muted.has(abilityKey(a)));
  const keepOpen = topTargetsMe(view) || inspecting || (view.responseWindow?.canBegin && !sources.length);
  const pass = reserved ? null : active ? continuousPassAction(view, remaining())
    : (quiet || custom) && (keepOpen || view.stack.at(-1)?.resolutionState === 'resolving') ? null
    : (quiet || custom) && (allMuted || skipFriendly) ? continuousPassAction(view, remaining())
    : (quiet || custom) && sources.length ? null : legacyPass;
  const key = pass ? JSON.stringify([view.roomId, view.you, view.version, pass.kind, pass.windowId]) : '';
  const canPass = (active || quiet || custom || enabled && !run) && !view.pause && view.status === 'playing' && !view.pendingChoice && !view.waitingChoice
    && !interacting && !!pass && !busy && !uncertain && connection === 'online';
  const latest = useRef({ canPass, key, pass, active: active || quiet || custom, remaining });
  latest.current = { canPass, key, pass, active: active || quiet || custom, remaining };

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

  const status = reserved ? '本次响应由你决定'
    : custom && canPass ? '响应偏好生效，本次让过'
    : active ? '连续模式已开启'
    : quiet && onlySenator && canPass ? '仅议员可发动，本回合自动让过'
    : !enabled ? '关闭 · 由你手动让过'
    : interacting ? '正在查看或选择，自动让过已暂停'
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
  const start = (mode: PassMode) => { if (busy || startBlocked) return; setNotice(''); setQuietTurn(''); save(defaults(seatTurn)); setRun(proposed(mode)); };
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
    {view.status === 'playing' && <details className="world-prefs" onToggle={e => {
      const panel = e.currentTarget, dock = panel.closest('.hg-dock-action');
      if (!dock) return;
      dock.scrollTop = panel.open ? dock.scrollTop + panel.getBoundingClientRect().top - dock.getBoundingClientRect().top - 4 : 0;
    }}>
      <summary>响应偏好{prefs.reserve !== undefined ? (reserved ? ' · 等你决定' : ' · 已保留下一次') :
        custom ? ' · 本回合生效' : ''}</summary>
      <label><input type="checkbox" disabled={!!run} checked={prefs.reserve !== undefined}
        onChange={e => save({...prefs, reserve: e.target.checked ? opportunity ?? '' : undefined})}/>
        保留下一次响应</label>
      <label><input type="checkbox" disabled={!!run} checked={prefs.opponents}
        onChange={e => save({...prefs, opponents: e.target.checked})}/>
        只在对手行动时提醒</label>
      <small>仅本回合。我方玩家或牌被指定时停下。保留只阻止自动让过，倒计时照常。</small>
      {!!choices.size && <strong>忽略下列能力</strong>}
      {[...choices].map(([key, name]) => <label key={key}><input type="checkbox" disabled={!!run}
        checked={prefs.muted.has(key)} onChange={e => {
          const muted = new Map(prefs.muted);
          if (e.target.checked) muted.set(key, name); else muted.delete(key);
          save({...prefs, muted});
        }}/>{name}</label>)}
      <small>{choices.size ? '仅剩勾选的能力时让过。' : '出现可忽略的能力时，可在这里逐张勾选。'}开启连续让过会清空偏好。</small>
    </details>}
  </div>;
}
