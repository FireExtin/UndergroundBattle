import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { catalog, kernel } from '../../../rust-game-wasm/tests/current-kernel.mjs';
import { createDeckDraft, deckCardAdmission, saveDeckDraft, validateDeckDraft } from './deckLibrary';
import { Lobby } from './Lobby';
import { DeckLibrary } from './DeckLibraryPanel';

function deck(societyId, entries, coreCardId) {
  const cards = entries.map(([cardId, count]) => ({ cardId, count }));
  const remaining = 50 - cards.reduce((n, e) => n + e.count, 0);
  if (remaining) cards.push({ cardId: 'JC125', count: remaining });
  return { ...createDeckDraft(catalog), societyId, cards, coreCardId };
}

function check(draft, legal) {
  expect(validateDeckDraft(draft, catalog).valid).toBe(legal);
  const create = () => kernel.newGameWithDeck('open-pool', 'PUBLIC', 'duel', 'P0', JSON.stringify(draft), '18446744073709551615');
  if (legal) expect(create).not.toThrow();
  else expect(create).toThrow();
}

it('agrees with the kernel on printed faction exceptions, quantities and society emblems', () => {
  for (const [society, card, legal] of [
    ['MSJC17', 'JC081', true], ['MSJC17', 'JC003', false],
    ['MSLC05', 'JC111', true], ['MSLC04', 'JC111', false],
    ['MSCQ01', 'JC044', true], ['MSCQ01', 'JC029', false],
    ['MSJC10', 'JC111', true], ['MSLC01', 'JC111', false],
    ['MSJC14', 'JC086', true], ['MSJC14', 'JC029', false],
    ['MSLC01', 'LC18', true], ['MSBQ04', 'LC18', false],
    ['MSLC01', 'CQ36', true], [null, 'CQ36', false],
  ]) check(deck(society, [[card, 1]]), legal);
  check(deck('MSBQ04', [['JC029', 1]]), true);
  check(deck('MSBQ04', [['JC029', 1], ['JC003', 1]]), false);
  const blue = catalog.cards.filter(c => c.color === '蓝' && c.kind === 'character' && c.deckCopyLimit === 3).slice(0, 5);
  const offColor = blue.slice(0, 4).map(c => [c.id, 3]);
  check(deck('MSJC15', offColor), true);
  check(deck('MSJC15', [...offColor, [blue[4].id, 1]]), false);
  check(deck('MSWM04', [['XG32', 50]]), true);
  check(deck('MSWM04', [['XG32', 49]]), false);
  check(deck('MSBQ01', [['BQ040', 2], ['XQ14', 2]]), true);
  check(deck(null, [['BQ040', 2], ['XQ14', 2]]), false);
  check(deck('MSBQ03', [['XQ46', 50]]), true);
  check(deck('MSJC10', [['BQ009', 50]]), true);
  const commands = ['BQ050', 'BQ051', 'BQ060', 'BQ063'].map(id => [id, 3]);
  check(deck('MSBQ02', commands, 'BQ046'), true);
  for (const entry of commands) check(deck('MSJC09', [entry]), false);
});

it('shows the task region as a player card and reserves world, generated and reverse prints for play', () => {
  for (const [id, status] of [['CQ39', 'buildable'], ['DQWM004', 'view-only'], ['TK008', 'view-only'],
    ['ZHWM048', 'view-only'], ['BQ058', 'unavailable']]) {
    expect(deckCardAdmission(catalog.cards.find(c => c.id === id)).status).toBe(status);
    check(deck(null, [[id, 1]]), status === 'buildable');
  }
  check(deck('MSJZ03', []), false);
});

it('lists the dual-type task in both catalog filters', () => {
  const cards = catalog.cards.filter(c => ['CQ39', 'DQWM004'].includes(c.id));
  render(<DeckLibrary catalog={{ ...catalog, cards }} />);
  fireEvent.change(screen.getByLabelText('组牌准入'), { target: { value: 'all' } });
  const type = screen.getByLabelText('卡牌类型');
  fireEvent.change(type, { target: { value: 'task' } });
  expect(screen.getByRole('button', { name: /添加 .*（CQ39）/ })).toBeEnabled();
  expect(screen.queryByRole('button', { name: /预览 .*（DQWM004）/ })).toBeNull();
  fireEvent.change(type, { target: { value: 'region' } });
  expect(screen.getByRole('button', { name: /添加 .*（DQWM004）/ })).toBeDisabled();
  expect(screen.getByRole('button', { name: /添加 .*（CQ39）/ })).toBeEnabled();
});

afterEach(() => { cleanup(); localStorage.clear(); sessionStorage.clear(); history.replaceState({}, '', '/'); });
it('selects and clears the independent core at the lobby before creating a real room', () => {
  history.replaceState({}, '', '/#play');
  const prepared = deck(null, ['BQ050', 'BQ051', 'BQ060', 'BQ063'].map(id => [id, 3]));
  saveDeckDraft(prepared);
  const create = vi.fn();
  render(<Lobby catalog={catalog} busy={false} retry={vi.fn()} onCreate={vi.fn()} onJoin={vi.fn()} onCreateDraft={create} />);
  fireEvent.change(screen.getByRole('combobox', { name: '已保存牌组' }), { target: { value: 'saved:' + prepared.id } });
  const society = screen.getByRole('combobox', { name: '入席秘社（可选）' });
  expect(Array.from(society.options, o => o.value)).not.toContain('MSJZ03');
  fireEvent.change(society, { target: { value: 'MSBQ02' } });
  const enter = screen.getByRole('button', { name: '创建牌桌 →' });
  expect(enter).toBeDisabled();
  fireEvent.change(screen.getByRole('combobox', { name: '独立核心（50+1）' }), { target: { value: 'BQ045' } });
  fireEvent.click(enter);
  check(create.mock.calls[0][2], true);
  fireEvent.change(society, { target: { value: '' } });
  fireEvent.change(society, { target: { value: 'MSBQ02' } });
  expect(screen.getByRole('combobox', { name: '独立核心（50+1）' })).toHaveValue('');
});
