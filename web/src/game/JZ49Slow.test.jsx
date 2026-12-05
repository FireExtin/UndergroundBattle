// Native rule fixtures rendered through the production UI; not a natural match.
import { cleanup } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { kernel } from './testKernel';
import { createDeckDraft, validateDeckDraft } from './deckLibrary';

const catalog = JSON.parse(kernel.catalog());
const definitions = new Map(catalog.cards.map(c => [c.id, c]));
afterEach(cleanup);

it('checks the complete JZ49 printed definition', () => {
  expect(definitions.get('JZ49')).toMatchObject({ name: '蹒跚行尸', cost: 1,
    color: '黑', loyalty: ['黑色', '黑色'], magicIcon: 'Death', keywords: ['迟缓'],
    ruleTraits: { slow: true }, deckCopyLimit: 3,
    abilities: [{ key: 'mill-two-entry', triggered: true, timing: 'fast' }] });
});

it('builds an actual fifty-card draft and rejects four JZ49 copies', () => {
  const draft = { ...createDeckDraft(catalog), name: '迟缓置墓测试', cards: [{ cardId: 'JZ49', count: 3 }, { cardId: 'JC125', count: 47 }] };
  expect(validateDeckDraft(draft, catalog).valid).toBe(true);
  expect(JSON.parse(kernel.newGameWithDeck('jz49-ui-deck', 'LOCAL', 'teams', 'P0', JSON.stringify(draft), '9')).view.status).toBe('lobby');
  const invalid = { ...draft, cards: [{ cardId: 'JZ49', count: 4 }, { cardId: 'JC125', count: 46 }] };
  expect(validateDeckDraft(invalid, catalog).valid).toBe(false);
  expect(() => kernel.newGameWithDeck('jz49-ui-invalid', 'LOCAL', 'teams', 'P0', JSON.stringify(invalid), '9')).toThrow();
});
