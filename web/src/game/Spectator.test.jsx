import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { kernel, catalog } from '../../../rust-game-wasm/tests/current-kernel.mjs';
import { concealedRoom } from '../../../rust-game-wasm/tests/spectator-room.mjs';
import { GameApp } from './GameApp';
import { RoomLobby } from './RoomLobby';
import { readPending, savePending, saveSession } from './api';

afterEach(() => {
  history.replaceState({}, '', '/');
  localStorage.clear();
  vi.useRealTimers(); vi.restoreAllMocks(); vi.unstubAllGlobals();
});

it('opens the copied link without resuming a seat or replaying commands and flips only the public board', async () => {
  vi.useFakeTimers();
  const room = concealedRoom();
  const { roomId, inviteCode } = room.view;
  const link = `/?spectate=${roomId}&invite=${inviteCode}`;
  const seat = { roomId, inviteCode, seat: 0, token: 'local-seat-secret' };
  saveSession(seat);
  savePending({ roomId, seat: 0, expectedVersion: room.version, commandId: 'unconfirmed', action: { kind: 'pass' } });
  const lobby = JSON.parse(kernel.newGame(roomId, inviteCode, 'duel', '甲', 'watchers', '1'));
  const copy = vi.fn();
  vi.stubGlobal('navigator', { ...navigator, clipboard: { writeText: copy } });
  const player = render(<RoomLobby view={lobby.view} catalog={catalog} onAction={vi.fn()} />);
  await act(async () => { fireEvent.click(screen.getByText('复制观战链接')); });
  expect(copy).toHaveBeenCalledWith(location.origin + link);
  player.unmount();
  history.replaceState({}, '', link);
  const publicView = JSON.parse(kernel.spectatorView(room.state, '1000'));
  expect(publicView.assets[0].cardId).toBe('JC125');
  expect(JSON.stringify({ ...publicView, assets: [] })).not.toMatch(/JC125|无知路人|privateDeckTop|revealedHands/);
  expect(publicView.hand).toEqual([]);
  const fetch = vi.fn(async url => url === '/api/catalog' ? Response.json(catalog)
    : url.includes('afterVersion=') ? new Response(null, { status: 204 }) : Response.json(publicView));
  vi.stubGlobal('fetch', fetch);
  const { container } = render(<GameApp />);
  const advance = ms => act(async () => { await vi.advanceTimersByTimeAsync(ms); });
  await advance(0);
  expect(screen.getByText('观战中')).toBeVisible();
  expect(container.querySelectorAll('[data-hand-owner]')).toHaveLength(2);
  expect(container.querySelector('.hg-mine-edge [data-player-zone]')).toHaveAttribute('data-player-zone', 'p0');
  fireEvent.click(screen.getByRole('button', { name: /翻转视角/ }));
  expect(container.querySelector('.hg-mine-edge [data-player-zone]')).toHaveAttribute('data-player-zone', 'p1');
  expect(container.querySelector('.hg-board').innerHTML).not.toMatch(/JC125|无知路人/);
  expect(container.innerHTML).not.toMatch(/你的手牌|检视顶牌|悔棋|自动让过|暂停并保存/);
  expect(container.querySelector('.hg-dock-action, .hg-play-bar')).toBeNull();
  expect(screen.queryByRole('button', { name: /让过|连锁|出牌/ })).toBeNull();
  await advance(1500);
  expect(fetch).toHaveBeenLastCalledWith(`/api/rooms/${roomId}/spectate?invite=LOCAL&afterVersion=${room.version}`, expect.anything());
  for (const [url, init] of fetch.mock.calls) {
    expect(init.method ?? 'GET').toBe('GET');
    expect(new Headers(init.headers).has('authorization')).toBe(false);
    expect(url).not.toContain(seat.token);
    expect(url === '/api/catalog' || url.includes('/spectate?')).toBe(true);
  }
  expect(readPending().commandId).toBe('unconfirmed');
});

it('shows occupied seats in a spectator lobby without entry, ready or bot controls', async () => {
  const room = JSON.parse(kernel.newGame('local', 'CODE', 'duel', '房主甲', 'watchers', '1'));
  history.replaceState({}, '', '/?spectate=local&invite=CODE');
  vi.stubGlobal('fetch', vi.fn(async url => url === '/api/catalog' ? Response.json(catalog)
    : new Response(kernel.spectatorView(room.state, '1'))));
  render(<GameApp />);
  const lobby = await screen.findByRole('main');
  expect(lobby).toHaveTextContent('房主甲');
  expect(within(lobby).queryByRole('button')).toBeNull();
  expect(lobby).not.toHaveTextContent('更换牌组');
});

it('shows a public response chain without the acting seat’s private sources or decisions', async () => {
  const room = concealedRoom();
  const { roomId, inviteCode, legalActions } = room.view;
  const deploy = legalActions.find(a => a.kind === 'deploy');
  const next = JSON.parse(kernel.applyRoom(room.state, 0, JSON.stringify({ commandId: 'public-deploy',
    expectedVersion: room.version, action: { kind: 'game', action: JSON.parse(deploy.id) } }), '2'));
  expect(next.view.responseWindow.previewSources.length).toBeGreaterThan(0);
  const view = JSON.parse(kernel.spectatorView(next.state, '3'));
  expect(view.responseWindow).toMatchObject({ canBegin: false, previewSources: [] });
  expect(view.responseWindow.myIntentId).toBeUndefined();
  history.replaceState({}, '', `/?spectate=${roomId}&invite=${inviteCode}`);
  vi.stubGlobal('fetch', vi.fn(async url => Response.json(url === '/api/catalog' ? catalog : view)));
  render(<GameApp />);
  const chain = await screen.findByLabelText('当前待结算效果与响应');
  expect(chain).toHaveTextContent('派遣 无知路人');
  expect(chain).not.toHaveTextContent('正在确认你的响应');
  expect(within(chain).getAllByRole('button')).toHaveLength(1);
  fireEvent.click(within(chain).getByRole('button', { name: '放大阅读堆叠中的派遣 无知路人' }));
  expect(screen.getByRole('dialog', { name: '放大阅读无知路人' })).toBeInTheDocument();
});

const board = vi.hoisted(() => ({ update: vi.fn(), dispose: vi.fn() }));
vi.mock('./astralScene', () => ({ makeBoard: () => board }));
vi.mock('./CityScene', () => ({ CityAir: () => null, lookAround: vi.fn() }));

it('flips the midnight camera and switches to classic with the same public projection', async () => {
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} });
  vi.stubGlobal('CanvasRenderingContext2D', class {});
  const { state, view } = concealedRoom();
  history.replaceState({}, '', `/?spectate=${view.roomId}&invite=${view.inviteCode}`);
  vi.stubGlobal('fetch', vi.fn(async url => url === '/api/catalog' ? Response.json(catalog)
    : new Response(kernel.spectatorView(state, '10'))));
  render(<GameApp />);
  const table = await screen.findByRole('main');
  expect(table).toHaveAttribute('data-surface', 'midnight');
  await vi.waitFor(() => expect(board.update).toHaveBeenCalled());
  expect(board.update.mock.lastCall[0].team).toBe(0);
  fireEvent.click(screen.getByRole('button', { name: /翻转视角/ }));
  const frame = board.update.mock.lastCall[0];
  expect(frame.team).toBe(1);
  expect(frame.view.you).toBe('spectator');
  expect(frame.view.regions[0].characters[0].cardId).toBeUndefined();
  fireEvent.change(screen.getByLabelText('牌桌风格'), { target: { value: 'classic' } });
  expect(table).toHaveAttribute('data-surface', 'classic');
  expect(table.querySelectorAll('[data-hand-owner]')).toHaveLength(2);
  expect(table.querySelector('.hg-mine-edge [data-player-zone]')).toHaveAttribute('data-player-zone', 'p1');
});
