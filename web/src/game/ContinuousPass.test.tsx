import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { AutoPass } from './AutoPass';
import { Table } from './Table';
import { testCard, testChoice, testView } from './testFixtures';
import type { View } from './types';

const pass = { id: 'pass', kind: 'pass', label: '让过' };
const optional = { id: 'asset', kind: 'asset', cardId: 'instance-a', label: '建立资产' };
// Opponent's action step: optional fast opportunities are skippable; your own action step is not.
const base: View = { ...testView, status: 'playing', activeTeam: 1, legalActions: [pass, optional] };
const start = () => fireEvent.click(screen.getByRole('button', { name: '这回合不打了' }));
const cancel = () => fireEvent.click(screen.getByRole('button', { name: '取消这回合不打了' }));
const advance = (ms = 550) => act(() => vi.advanceTimersByTime(ms));
const status = () => screen.getByLabelText('连续让过状态');
const props = () => ({ enabled: false, onEnabledChange: vi.fn(), busy: false, uncertain: false, connection: 'online' as const, onAction: vi.fn(), onActivityChange: vi.fn() });
beforeEach(() => vi.useFakeTimers());
afterEach(() => { cleanup(); vi.useRealTimers(); });

describe('pass until the selected phase, only in this turn', () => {
  it('stops at your own action step when you still have something to play', () => {
    const p = props(); const app = render(<AutoPass {...p} view={base} />);
    fireEvent.click(screen.getByRole('button', { name: '盯着点' })); advance(); expect(p.onAction).toHaveBeenCalledExactlyOnceWith(pass);
    app.rerender(<AutoPass {...p} view={{ ...base, version: 2, activeTeam: 0 }} />);
    advance(10_000); expect(p.onAction).toHaveBeenCalledTimes(1);
    expect(status()).toHaveTextContent('轮到你的行动步骤');
  });

  it('跳过无关 passes responses to your own action, but not to the opponent\'s', () => {
    const p = { ...props(), enabled: true };
    const window = { id: 'w1', stackTopId: 'e1', holderTeam: 0, canBegin: true, members: [{ playerId: 'p0', status: 'undecided', deadlineMs: 15_000 }] };
    const mine = { ...base, legalActions: [pass], responseWindow: window, stack: [{ id: 'e1', label: '派遣', controller: 'p0' }] } as View;
    const app = render(<AutoPass {...p} view={mine} />);
    advance(); expect(p.onAction).toHaveBeenCalledExactlyOnceWith({ kind: 'passResponse', windowId: 'w1' });
    app.rerender(<AutoPass {...p} view={{ ...mine, version: 2, responseWindow: { ...window, id: 'w2', stackTopId: 'e2' }, stack: [{ id: 'e2', label: '谋杀', controller: 'p1' }] } as View} />);
    advance(5000); expect(p.onAction).toHaveBeenCalledTimes(1);
  });

  it('跳过无关 passes quiet start/end windows even with a quick card in hand', () => {
    const p = { ...props(), enabled: true };
    const quick = { id: 'q', kind: 'play', label: '调查档案' };
    const app = render(<AutoPass {...p} view={{ ...base, phase: 'start', step: 'draw', legalActions: [quick, pass] } as View} />);
    advance(); expect(p.onAction).toHaveBeenCalledExactlyOnceWith(pass);
    app.rerender(<AutoPass {...p} view={{ ...base, version: 2, phase: 'action', legalActions: [quick, pass] } as View} />);
    advance(5000); expect(p.onAction).toHaveBeenCalledTimes(1);
  });

  it('auto-pass skips a response window only when you cannot chain', () => {
    const p = { ...props(), enabled: true };
    const window = { id: 'w1', stackTopId: 'e1', holderTeam: 0, canBegin: false, members: [{ playerId: 'p0', status: 'undecided', deadlineMs: 15_000 }] };
    const view = { ...base, legalActions: [pass], responseWindow: window } as View;
    const app = render(<AutoPass {...p} view={view} />);
    advance(); expect(p.onAction).toHaveBeenCalledExactlyOnceWith({ kind: 'passResponse', windowId: 'w1' });
    app.rerender(<AutoPass {...p} view={{ ...view, version: 2, responseWindow: { ...window, id: 'w2', canBegin: true } } as View} />);
    advance(5000); expect(p.onAction).toHaveBeenCalledTimes(1);
  });

  it('waits through another player\'s choice and keeps running afterwards', () => {
    const p = props(); const app = render(<AutoPass {...p} view={base} />);
    start(); advance(); expect(p.onAction).toHaveBeenCalledTimes(1);
    app.rerender(<AutoPass {...p} view={{ ...base, version: 2, legalActions: [], waitingChoice: { playerId: 'p1', kind: 'payment', title: '必须支付' } }} />);
    advance(2000); expect(p.onAction).toHaveBeenCalledTimes(1);
    app.rerender(<AutoPass {...p} view={{ ...base, version: 3 }} />);
    advance(); expect(p.onAction).toHaveBeenCalledTimes(2);
    expect(screen.getByRole('button', { name: '取消这回合不打了' })).toBeInTheDocument();
  });

  it('盯着点 passes opponent windows but stops at your own action step', () => {
    const p = props(); const app = render(<AutoPass {...p} view={base} />);
    fireEvent.click(screen.getByRole('button', { name: '盯着点' })); expect(p.onEnabledChange).not.toHaveBeenCalled();
    advance(); expect(p.onAction).toHaveBeenCalledExactlyOnceWith(pass);
    app.rerender(<AutoPass {...p} view={{ ...base, version: 2, activeTeam: 0 }} />);
    advance(10_000); expect(p.onAction).toHaveBeenCalledTimes(1);
    expect(status()).toHaveTextContent('轮到你的行动步骤');
  });

  it('这回合不打了 also passes your own action step, but leaves an effect aimed at you to you', () => {
    const p = props(); const app = render(<AutoPass {...p} view={{ ...base, activeTeam: 0 }} />);
    start(); advance(); expect(p.onAction).toHaveBeenCalledExactlyOnceWith(pass);
    const aimed = { ...base, version: 2, stack: [{ id: 'e1', label: '谋杀', controller: 'p1', targetSummaries: [{ instanceId: 'c1', label: '大哥', kind: 'character', controller: 'p0', valid: true, status: 'valid' as const }] }] };
    app.rerender(<AutoPass {...p} view={aimed} />);
    advance(10_000); expect(p.onAction).toHaveBeenCalledTimes(1);
    expect(status()).toHaveTextContent('对方指定了你的牌');
    expect(screen.getByLabelText('连续让过横幅')).toHaveTextContent('这回合不打了');
  });

  it('includes end windows and cleanup, then sends nothing in the new turn', () => {
    const p = props(); const app = render(<AutoPass {...p} view={base} />);
    start(); advance();
    app.rerender(<AutoPass {...p} view={{ ...base, version: 2, phase: 'end', step: 'end' }} />);
    advance(); expect(p.onAction).toHaveBeenCalledTimes(2);
    expect(status()).toHaveTextContent('这回合不打了已开启');
    app.rerender(<AutoPass {...p} view={{ ...base, version: 3, turn: base.turn + 1, phase: 'start', step: 'prepare' }} />);
    advance(10_000); expect(p.onAction).toHaveBeenCalledTimes(2);
    expect(status()).toHaveTextContent('本回合已结束');
  });

  it('cancels repeated clicks and pending timers, and submits once per authoritative version', () => {
    const p = props(); const app = render(<AutoPass {...p} view={base} />);
    start(); cancel(); advance(1000); expect(p.onAction).not.toHaveBeenCalled();
    start(); advance(300); cancel(); advance(1000); expect(p.onAction).not.toHaveBeenCalled();
    start(); advance(); expect(p.onAction).toHaveBeenCalledTimes(1);
    app.rerender(<AutoPass {...p} view={{ ...base }} />); advance(2000);
    expect(p.onAction).toHaveBeenCalledTimes(1);
    app.rerender(<AutoPass {...p} busy view={{ ...base, version: 2 }} />);
    expect(screen.getByRole('button', { name: '取消这回合不打了' })).toBeEnabled();
    cancel(); app.rerender(<AutoPass {...p} view={{ ...base, version: 2 }} />);
    advance(2000); expect(p.onAction).toHaveBeenCalledTimes(1);
  });

  it.each([
    { label: 'own mandatory payment/selection', view: { ...base, pendingChoice: testChoice } },
    { label: 'paused table', view: { ...base, pause: { pausedAtMs: 1000, pausedBy: 0 } } },
    { label: 'finished game', view: { ...base, status: 'finished' as const } },
    { label: 'different room', view: { ...base, roomId: 'other-room' } },
    { label: 'different actor', view: { ...base, you: 'p1' } },
    { label: 'offline', connection: 'offline' as const },
    { label: 'unconfirmed receipt', uncertain: true },
    { label: 'manual selection/reader', interacting: true },
    { label: 'manual action', manualEpoch: 1 },
  ])('stops on $label and stays stopped after the blocker clears', ({ label: _label, ...blocker }) => {
    const p = props(); const app = render(<AutoPass {...p} view={base} />);
    start(); advance(300);
    app.rerender(<AutoPass {...p} view={base} {...blocker} />); advance(1000);
    expect(p.onAction).not.toHaveBeenCalled();
    app.rerender(<AutoPass {...p} view={{ ...base, version: 2 }} />); advance(2000);
    expect(p.onAction).not.toHaveBeenCalled();
    expect(screen.queryByRole('button', { name: '取消这回合不打了' })).not.toBeInTheDocument();
  });

  it('does not stop during a normal in-flight acknowledgement, but stops if it remains uncertain afterwards', () => {
    const p = props(); const app = render(<AutoPass {...p} view={base} />);
    start(); advance();
    app.rerender(<AutoPass {...p} busy view={base} />); advance(2000);
    expect(screen.getByRole('button', { name: '取消这回合不打了' })).toBeInTheDocument();
    app.rerender(<AutoPass {...p} view={{ ...base, version: 2 }} />); advance();
    expect(p.onAction).toHaveBeenCalledTimes(2);
    app.rerender(<AutoPass {...p} uncertain view={{ ...base, version: 2 }} />);
    expect(status()).toHaveTextContent('尚未确认');
    app.rerender(<AutoPass {...p} view={{ ...base, version: 3 }} />); advance(2000);
    expect(p.onAction).toHaveBeenCalledTimes(2);
  });

  it('starts off after refresh and unregisters its polling activity when unmounted', () => {
    const p = props(); const app = render(<AutoPass {...p} view={base} />);
    start(); advance(300); expect(p.onActivityChange).toHaveBeenLastCalledWith(true);
    app.unmount(); expect(p.onActivityChange).toHaveBeenLastCalledWith(false);
    render(<AutoPass {...p} view={base} />); advance(2000);
    expect(p.onAction).not.toHaveBeenCalled(); expect(status()).toHaveTextContent('未开启');
  });

  it.each([
    { label: 'own choice', blocker: { pendingChoice: testChoice } },
  ])('replaces a stopped $label notice with the authoritative terminal status without refresh', ({ blocker }) => {
    const p = props(); const app = render(<AutoPass {...p} view={base} />);
    start(); advance(300);
    app.rerender(<AutoPass {...p} view={{ ...base, version: 2, ...blocker }} />);
    expect(status()).toHaveTextContent('请先完成选择');
    expect(screen.queryByRole('button', { name: '取消这回合不打了' })).not.toBeInTheDocument();
    const finished: View = { ...base, version: 3, status: 'finished', legalActions: [] };
    app.rerender(<AutoPass {...p} view={finished} />);
    expect(status()).toHaveTextContent('对局已结束，连续让过已停止');
    expect(status()).not.toHaveTextContent('请先完成选择');
    expect(screen.getByRole('button', { name: '这回合不打了' })).toBeDisabled();
    advance(10_000); expect(p.onAction).not.toHaveBeenCalled();
    expect(p.onActivityChange).toHaveBeenLastCalledWith(false);
    const beforeRefresh = status().textContent;
    app.unmount(); render(<AutoPass {...p} view={finished} />);
    expect(status().textContent).toBe(beforeRefresh);
    advance(1000); expect(p.onAction).not.toHaveBeenCalled();
  });

  it.each(['hand', 'board', 'region'])('an explicit %s click in the real Table cancels the queued pass before 550ms', location => {
    const submit = vi.fn();
    const view: View = { ...base, regions: [{ id: 'world', index: 0, cardId: 'DQJC112', name: '纽约', threshold: 4, points: 4, influence: [0, 0],
      characters: [{ ...testCard, instanceId: 'board-card', name: '场上角色' }] }] };
    const app = render(<Table view={view} catalog={null} busy={false} connection="online" onAction={submit} />);
    start(); advance(300);
    if (location === 'hand') fireEvent.click(app.container.querySelector('.hg-hand .hg-card')!);
    else fireEvent.click(screen.getByRole('button', { name: location === 'board' ? '查看场上角色' : '查看地区1 纽约' }));
    advance(1000); expect(submit).not.toHaveBeenCalled();
    expect(status()).toHaveTextContent('手动操作');
    expect(screen.queryByRole('button', { name: '取消这回合不打了' })).not.toBeInTheDocument();
  });

  it('hovering a hand card in the real Table keeps the explicitly armed run active', () => {
    const submit = vi.fn(); const app = render(<Table view={base} catalog={null} busy={false} connection="online" onAction={submit} />);
    start(); advance(300); fireEvent.mouseEnter(app.container.querySelector('.hg-hand .hg-card')!);
    advance(250); expect(submit).toHaveBeenCalledExactlyOnceWith(pass);
    expect(screen.getByRole('button', { name: '取消这回合不打了' })).toBeInTheDocument();
  });
});

describe('continuous response decisions', () => {
  const response: View = { ...base, serverNowMs: 1000, stack: [{ id: 'effect', controller: 'p1', label: '对方效果' }],
    responseWindow: { id: 'window', stackTopId: 'effect', holderTeam: 0, canBegin: true, members: [{ playerId: 'p0', status: 'undecided', deadlineMs: 5000 }] } };
  it('declines only the current actor’s undecided response, even when paid optional responses exist', () => {
    const p = props(); const app = render(<AutoPass {...p} view={response} />);
    start(); advance();
    expect(p.onAction).toHaveBeenCalledExactlyOnceWith({ kind: 'passResponse', windowId: 'window' });
    app.rerender(<AutoPass {...p} view={{ ...response, version: 2, responseWindow: { ...response.responseWindow!, members: [{ playerId: 'p1', status: 'undecided', deadlineMs: 5000 }] } }} />);
    advance(2000); expect(p.onAction).toHaveBeenCalledTimes(1);
  });
  it('never submits a response decision after its projected deadline', () => {
    const p = props(); render(<AutoPass {...p} view={{ ...response, responseWindow: { ...response.responseWindow!, members: [{ playerId: 'p0', status: 'undecided', deadlineMs: 1200 }] } }} />);
    start(); advance(1000); expect(p.onAction).not.toHaveBeenCalled();
  });
  it('stops when composing and never converts a paid response into cancelAndPass', () => {
    const p = props(); const app = render(<AutoPass {...p} view={response} />);
    start(); advance(300);
    app.rerender(<AutoPass {...p} view={{ ...response, version: 2, responseWindow: { ...response.responseWindow!, myIntentId: 'intent', members: [{ playerId: 'p0', status: 'composing' }] } }} />);
    advance(1000); expect(p.onAction).not.toHaveBeenCalled();
    expect(status()).toHaveTextContent('正在编写响应');
  });
  it('cancels when a real manual response starts through the table', () => {
    const submit = vi.fn(); render(<Table view={response} catalog={null} busy={false} connection="online" onAction={submit} />);
    start(); advance(300); fireEvent.click(screen.getByRole('button', { name: '连锁' }));
    expect(submit).toHaveBeenCalledWith(expect.objectContaining({ kind: 'beginResponse', windowId: 'window' }));
    advance(2000); expect(submit).toHaveBeenCalledTimes(1);
    expect(status()).toHaveTextContent('手动操作');
  });
});
