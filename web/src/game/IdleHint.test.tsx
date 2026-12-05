import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { Table } from './Table';
import { testCard, testCatalog, testView } from './testFixtures';
import type { View } from './types';

const pass = { id: 'pass', kind: 'pass', label: '让过' };
const deploy = { id: 'deploy', kind: 'deploy', cardId: testCard.instanceId, region: 0, label: '派遣 → 地区' };
const view: View = { ...testView, status: 'playing', regions: [{ id: 'region-one', index: 0, cardId: 'JC001', name: '地区', threshold: 3, points: 1, influence: [0, 0], characters: [] }], legalActions: [deploy, pass] };
const hint = () => screen.queryByRole('status', { name: '空闲提示' });
const wait = (seconds: number) => act(() => { vi.advanceTimersByTime(seconds * 1000); });
afterEach(() => { vi.useRealTimers(); localStorage.clear(); });

it('lists playable cards after 15 idle seconds, spells out steps at 30, and resets on interaction', () => {
  vi.useFakeTimers();
  const app = render(<Table view={view} catalog={testCatalog} busy={false} connection="online" onAction={vi.fn()} />);
  wait(14);
  expect(hint()).toBeNull();
  wait(2);
  expect(hint()).toHaveTextContent(`可以：${testCard.name}（标准） · 让过`);
  expect(app.container.querySelector('.hg-table')).toHaveAttribute('data-idle', '1');
  wait(15);
  expect(hint()).toHaveTextContent('① 点发光的牌或地区');
  fireEvent.pointerDown(app.container.querySelector('.hg-table')!);
  expect(hint()).toBeNull();
});

it('explains passing when it is the only option and can be switched off', () => {
  vi.useFakeTimers();
  render(<Table view={{ ...view, legalActions: [pass] }} catalog={testCatalog} busy={false} connection="online" onAction={vi.fn()} />);
  wait(31);
  expect(hint()).toHaveTextContent('你没有其他可用动作，可以让过');
  fireEvent.click(screen.getByRole('button', { name: '不再提示' }));
  expect(hint()).toBeNull();
  expect(localStorage.getItem('hegemony.idleHints')).toBe('off');
  expect(screen.getByRole('checkbox', { name: '空闲 15 秒时提示可用动作' })).not.toBeChecked();
});
