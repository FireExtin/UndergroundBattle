import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { Table } from './Table';
import { ReadModal } from './ReadModal';
import { testCard, testCatalog, testChoice, testView } from './testFixtures';
import type { View } from './types';

const pass = { id: 'pass', kind: 'pass', label: '让过' };
const view: View = { ...testView, status: 'playing', step: 'team:0', legalActions: [pass] };
const props = { catalog: testCatalog, busy: false, connection: 'online' as const };
afterEach(() => vi.useRealTimers());

function touchDown(element: HTMLElement) {
  const event = new MouseEvent('pointerdown', { bubbles: true, button: 0 });
  Object.defineProperty(event, 'pointerType', { value: 'touch' });
  fireEvent(element, event);
}

it('puts the six mobile counts in order, then society details, and lights region control pips', () => {
  const { container } = render(<Table {...props} view={{ ...view, regions: [{
    id: 'region:0', index: 0, cardId: 'DQJC112', name: '纽约', threshold: 4, points: 2,
    influence: [3, 1], characters: [],
  }], societyZones: [{ id: 'society:p0', playerId: 'p0', card: null, handLimit: 7 }],
    coreZones: [{ playerId: 'p0', definition: 'JC125', card: null, rest: 0 }],
  }} onAction={vi.fn()} />);
  const counts = container.querySelector('.hg-seat-counts')!;
  expect([...counts.children].map(child => child.className.split(' ')[0])).toEqual([
    'hg-other-hand', 'hg-mat-resource', 'hg-mat-assets', 'hg-table-pile', 'hg-public-zones', 'hg-public-zones',
  ]);
  expect(container.querySelector('.hg-seat-society')?.textContent).toMatch(/^秘社.*手牌上限 7.*核心区/);
  expect(screen.getByRole('img', { name: '我方势力标志 3，控制阈值 4' }).querySelectorAll('[data-lit=true]')).toHaveLength(3);
  expect(screen.getByRole('img', { name: '对方势力标志 1，控制阈值 4' }).querySelectorAll('[data-lit=true]')).toHaveLength(1);
});

it('shows first or second and confirms passing with the unplayed asset warning when appropriate', () => {
  const submit = vi.fn();
  const { rerender } = render(<Table {...props} view={view} onAction={submit} />);
  expect(screen.getByText('轮到你参与行动（先手）')).toBeInTheDocument();
  fireEvent.click(screen.getByRole('button', { name: '让过' }));
  expect(submit).not.toHaveBeenCalled();
  expect(screen.getByRole('dialog')).toHaveTextContent('本回合尚未下费');
  fireEvent.click(screen.getByRole('button', { name: '继续行动' }));
  expect(submit).not.toHaveBeenCalled();
  rerender(<Table {...props} view={{ ...view, version: 2, firstTeam: 1, players: [{ ...view.players[0], assetUsed: true }] }} onAction={submit} />);
  expect(screen.getByText('轮到你参与行动（后手）')).toBeInTheDocument();
  fireEvent.click(screen.getByRole('button', { name: '让过' }));
  expect(screen.getByRole('dialog')).not.toHaveTextContent('尚未下费');
  fireEvent.click(screen.getByRole('button', { name: '确认让过' }));
  expect(submit).toHaveBeenCalledExactlyOnceWith(pass);
});

it('reads the live stack with a click or touch hold and closes when its entry leaves', () => {
  vi.useFakeTimers();
  const withStack = { ...view, stack: [{ id: 'stack:1', label: '无知路人的效果', cardId: 'JC125', controller: 'p0' }] };
  const { rerender } = render(<Table {...props} view={withStack} onAction={vi.fn()} />);
  const stack = screen.getByRole('button', { name: '放大阅读堆叠中的无知路人的效果' });
  fireEvent.click(stack);
  expect(screen.getByRole('dialog')).toHaveTextContent('堆叠区');
  fireEvent.click(screen.getByRole('button', { name: '关闭放大阅读' }));
  touchDown(stack);
  act(() => vi.advanceTimersByTime(510));
  expect(screen.getByRole('dialog')).toBeInTheDocument();
  rerender(<Table {...props} view={view} onAction={vi.fn()} />);
  expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
});

it('long-presses a mulligan option without marking it to be replaced', () => {
  vi.useFakeTimers();
  const choice = { ...testChoice, kind: 'mulligan', title: '起手换牌', min: 0, max: 1,
    options: [{ id: testCard.instanceId, label: testCard.name, card: testCard }], allowDecline: true };
  const { container } = render(<Table {...props} view={{ ...view, pendingChoice: choice,
    legalActions: [{ id: 'choose', kind: 'choose', label: '确认', choiceId: choice.id }] }} onAction={vi.fn()} />);
  const option = container.querySelector<HTMLButtonElement>('.hg-choice-option')!;
  touchDown(option);
  act(() => vi.advanceTimersByTime(510));
  expect(screen.getByRole('dialog', { name: '放大阅读无知路人' })).toBeInTheDocument();
  fireEvent.click(option, { detail: 1 });
  expect(option).toHaveAttribute('aria-pressed', 'false');
});

it('shows the printed scan immediately and preserves concise state and parsed text', () => {
  render(<ReadModal card={{ ...testCard, region: 0, exhausted: true, damage: 1, currentMobility: true, chargeMarkers: 2 }}
    definition={testCatalog.cards[0]} viewerId="p0" onClose={vi.fn()} />);
  expect(screen.getByRole('img', { name: '无知路人原始牌面' })).toHaveAttribute('src', '/cards/JC125.jpg');
  const status = screen.getByRole('list', { name: '卡牌当前状态' });
  for (const text of ['已横置', '伤害 1', '机动', '充能 2']) expect(within(status).getByText(text)).toBeInTheDocument();
  fireEvent.click(screen.getByRole('button', { name: '当前状态与文字' }));
  expect(screen.getByText('真实印刷文字')).toBeInTheDocument();
});
