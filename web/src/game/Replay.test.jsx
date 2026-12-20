import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { kernel, catalog } from './testKernel';
import { concealedRoom } from '../../../rust-game-wasm/tests/spectator-room.mjs';
import { Table } from './Table';

afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals(); });

it('refuses live WASM replay and offers no replay controls during play', () => {
  const { state, view } = concealedRoom();
  expect(() => kernel.replay(state, state, [])).toThrow(/结束/);
  render(<Table view={view} catalog={catalog} busy={false} onAction={vi.fn()} />);
  expect(screen.queryByText('回放本局')).toBeNull();
});

it('plays, seeks, switches hands and imports a complete deterministic WASM game without submitting actions', async () => {
  const entrant = kernel.matchEntrant(JSON.stringify({ mode: 'duel', name: '练习', deck: 'responders',
    allowBots: true, botDeck: 'watchers', botAfterSeconds: 0 }), '1');
  const initial = JSON.parse(kernel.matchedRoom('test', 'SOLO', 'duel', '[' + entrant + ']', '1')).state;
  let state = initial, next;
  const entries = [];
  do {
    const [seat, cmd] = JSON.parse(kernel.nextBot(state)) || [0, JSON.parse(kernel.botCommand(state, 0))];
    next = JSON.parse(kernel.applyRoom(state, seat, JSON.stringify(cmd), String(10000 + entries.length * 30)));
    entries.push(JSON.stringify({ SessionEvents: { events: next.journal } }));
    state = next.state;
  } while (next.view.status === 'playing');
  const file = kernel.replay(state, initial, entries);
  const { frames } = JSON.parse(file);
  const send = vi.fn();
  const fetch = vi.fn(async () => new Response(file));
  vi.stubGlobal('fetch', fetch);
  const { container } = render(<Table view={next.view} token="seat" catalog={catalog} busy={false} onAction={send} />);
  const click = name => fireEvent.click(screen.getByText(name));
  const choose = (name, value) => fireEvent.change(screen.getByLabelText(name), { target: { value } });
  click('回放本局');
  await screen.findByText('下一手');
  expect(fetch).toHaveBeenCalledWith('/api/rooms/test/replay', expect.objectContaining({ headers: { Authorization: 'Bearer seat' } }));
  const hands = () => within(screen.getByLabelText('回放手牌')).getAllByRole('button').map(b => b.textContent);
  expect(hands()).toEqual(frames[0].revealedHands.flatMap(h => h.cards.map(c => c.name)));
  choose('回放视角', 'p1');
  expect(hands()).toEqual(frames[0].revealedHands[1].cards.map(c => c.name));
  click('下一手');
  expect(screen.getByLabelText('回放进度').value).toBe('1');
  click('上一手');
  vi.useFakeTimers();
  click('播放');
  act(() => vi.advanceTimersByTime(1200));
  click('暂停');
  act(() => vi.advanceTimersByTime(2400));
  expect(screen.getByLabelText('回放进度').value).toBe('1');
  vi.useRealTimers();
  choose('跳转回合', '2');
  expect(screen.getByLabelText('回放进度').value).toBe(String(frames.findIndex(f => f.turn === 2)));
  const hiddenStep = frames.findIndex(f => f.regions?.some(r => r.characters.some(c => c.faceDown)));
  const hidden = frames[hiddenStep].regions.flatMap(r => r.characters).find(c => c.faceDown);
  choose('回放进度', String(hiddenStep));
  choose('回放视角', 'spectator');
  const piece = () => container.querySelector(`[data-card-instance="${hidden.instanceId}"]`);
  expect(piece()).toHaveAccessibleName(/暗置 · /);
  choose('回放视角', hidden.controller === 'p0' ? 'p1' : 'p0');
  expect(piece()).toHaveAccessibleName(/暗藏者/);
  choose('回放进度', String(frames.length - 1));
  expect(container.querySelector('main')).toHaveAttribute('data-winner', String(next.view.winnerTeam));
  expect(screen.getByText('下一手')).toBeDisabled();
  expect(container.querySelector('.hg-dock-action, .hg-play-bar, .hg-table-choice-layer')).toBeNull();
  click('退出回放');
  const upload = text => fireEvent.change(screen.getByLabelText('选择回放文件'), { target: { files: [{ text: async () => text }] } });
  upload('{}');
  await screen.findByRole('alert');
  upload(file);
  await screen.findByText('下一手');
  expect(fetch).toHaveBeenCalledTimes(1);
  expect(send).not.toHaveBeenCalled();
});
