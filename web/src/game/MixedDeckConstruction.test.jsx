import { render, screen, fireEvent } from '@testing-library/react';
import { beforeEach, afterEach, expect, it, vi } from 'vitest';
import { kernel, catalog } from '../../../rust-game-wasm/tests/current-kernel.mjs';
import { DeckLibrary } from './DeckLibraryPanel';
import { Lobby } from './Lobby';
import { createDeckDraft, validateDeckDraft, saveDeckDraft, readDeckLibrary } from './deckLibrary';

function draft(other) {
  // Keep the finite cards used by this original 50-card regression as the pool grows.
  const red = ['JC042', 'JC049', 'JC047', 'XQ17', 'JZ31'];
  const blue = ['XQ12', 'XQ16', 'JC036', 'JZ27', 'XQ14', 'JC029', 'JC030', 'JC032', 'JZ24'];
  const black = ['JC086', 'JC092', 'JC091', 'JC084'];
  const cards = catalog.cards.filter(c => c.color === '红' && red.includes(c.id) || c.color === other && (other === '蓝' ? blue : black).includes(c.id)).map(c => ({ cardId: c.id, count: 3 }));
  cards.push({ cardId: 'JC125', count: 50 - cards.reduce((n, c) => n + c.count, 0) });
  return { ...createDeckDraft(catalog), name: `红${other}混搭（合法中立补足）`, societyId: null, cards };
}
const counts = d => Object.fromEntries(['红', '黑', '蓝', '中立'].map(color => [color, d.cards.reduce((n, e) => n + (catalog.cards.find(c => c.id === e.cardId).color === color ? e.count : 0), 0)]));
beforeEach(() => localStorage.clear());
afterEach(() => localStorage.clear());

it('reports actual existing red/black and black/blue presets', () => {
  expect(counts(catalog.decks.find(d => d.id === 'responders'))).toEqual({ 红: 5, 黑: 4, 蓝: 0, 中立: 41 });
  expect(counts(catalog.decks.find(d => d.id === 'reclaimers'))).toEqual({ 红: 0, 黑: 15, 蓝: 3, 中立: 32 });
});
it.each(['黑', '蓝'])('validates, saves, reloads and joins the real red/%s 50-card deck', other => {
  const d = draft(other);
  expect(counts(d)).toEqual(other === '黑' ? { 红: 15, 黑: 12, 蓝: 0, 中立: 23 } : { 红: 15, 黑: 0, 蓝: 27, 中立: 8 });
  expect(validateDeckDraft(d, catalog)).toEqual({ valid: true, total: 50, issues: [] });
  const created = JSON.parse(kernel.newGameWithDeck('local-mixed-deck-ui', 'QA', 'teams', 'P0', JSON.stringify(d), '40'));
  expect(created.view.yourDeck.cards).toEqual([...d.cards].sort((a, b) => a.cardId.localeCompare(b.cardId)));
  saveDeckDraft(d);
  const select = vi.fn();
  const m = render(<DeckLibrary catalog={catalog} onSelectDraft={select} />);
  const save = screen.getByText('保存并选择此牌组', { selector: 'button' });
  expect(save).toBeEnabled();
  fireEvent.click(save);
  expect(select).toHaveBeenCalledWith(expect.objectContaining({ name: d.name, societyId: null, cards: d.cards }));
  m.unmount();
  expect(readDeckLibrary().drafts[0].cards).toEqual(d.cards);
});
it.each(['黑', '蓝'])('rejects four copies of the shared red character in red/%s', other => {
  const d = draft(other);
  d.cards = d.cards.map(e => ({ ...e, count: e.cardId === 'XQ17' ? 4 : e.cardId === 'JC125' ? e.count - 1 : e.count }));
  expect(validateDeckDraft(d, catalog).issues.some(i => i.code === 'copies')).toBe(true);
  expect(() => kernel.newGameWithDeck('local-overcopy', 'QA', 'teams', 'P0', JSON.stringify(d), '40')).toThrow(/祭品.*4张.*最多3张/);
  saveDeckDraft(d);
  const m = render(<DeckLibrary catalog={catalog} onSelectDraft={vi.fn()} />);
  expect(screen.getByText('保存并选择此牌组', { selector: 'button' })).toBeDisabled();
  m.unmount();
});

it('offers all four emblem decks from the current catalog in the lobby', () => {
  const create = vi.fn();
  render(<Lobby catalog={catalog} busy={false} onCreate={create} onJoin={vi.fn()} retry={vi.fn()} />);
  fireEvent.click(screen.getByRole('button', { name: '入席' }));
  expect(screen.getByText('13 套自组预组')).toBeVisible();
  for (const deck of catalog.decks.slice(9)) {
    expect(validateDeckDraft(createDeckDraft(catalog, deck), catalog)).toMatchObject({ valid: true, total: 50 });
    const button = screen.getByText(deck.name, { selector: 'strong' }).closest('button');
    expect(button).toHaveTextContent('含徽记');
    fireEvent.click(button);
    expect(button).toHaveAttribute('aria-pressed', 'true');
  }
  fireEvent.click(screen.getByText('创建牌桌 →'));
  expect(create).toHaveBeenCalledWith(expect.any(String), 'duel', 'clock-watch');
});
