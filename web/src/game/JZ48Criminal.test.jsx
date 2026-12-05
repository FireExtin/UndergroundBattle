import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { kernel } from './testKernel';
import { DeckLibrary } from './DeckLibraryPanel';
import { createDeckDraft, validateDeckDraft } from './deckLibrary';

const catalog = JSON.parse(kernel.catalog());
const definitions = new Map(catalog.cards.map(c => [c.id, c]));
afterEach(cleanup);

it('checks the complete JZ48 printed definition', () => {
  expect(definitions.get('JZ48')).toMatchObject({ name: '街头劫匪', cost: 1, loyalty: ['黑色'],
    magic: '', magicIcon: 'None', subtypes: ['人类', '罪犯'], defense: 1, unique: false,
    permanentIcons: { investigation: 0, combat: 1, influence: 0 },
    temporaryIcons: { investigation: 0, combat: 0, influence: 0 }, abilities: [], deckCopyLimit: 3 });
});

it('offers the new gameplay definition in the real deck builder', () => {
  render(<DeckLibrary catalog={catalog} />);
  fireEvent.click(screen.getByRole('button', { name: '新建空白牌组' }));
  fireEvent.change(screen.getByRole('searchbox', { name: '检索卡牌' }), { target: { value: 'JZ48' } });
  expect(screen.getByRole('button', { name: '添加 街头劫匪（JZ48）' })).toBeEnabled();
});

it('validates fifty-card draft and rejects four same-name JZ48 copies', () => {
  const draft = { ...createDeckDraft(catalog), name: '罪犯持续测试', cards: [{ cardId: 'JZ48', count: 3 }, { cardId: 'JC125', count: 47 }] };
  expect(validateDeckDraft(draft, catalog).valid).toBe(true);
  expect(JSON.parse(kernel.newGameWithDeck('jz48-ui-deck', 'LOCAL', 'teams', 'P0', JSON.stringify(draft), '9')).view.status).toBe('lobby');
  const invalid = { ...draft, cards: [{ cardId: 'JZ48', count: 4 }, { cardId: 'JC125', count: 46 }] };
  expect(validateDeckDraft(invalid, catalog).valid).toBe(false);
  expect(() => kernel.newGameWithDeck('jz48-ui-invalid', 'LOCAL', 'teams', 'P0', JSON.stringify(invalid), '9')).toThrow();
});
