import { fireEvent, render, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { MatchPanel } from './MatchPanel';
import { testCatalog } from './testFixtures';

it('offers random or a preset for the practice seats and posts the chosen preset', () => {
  const fetch = vi.spyOn(globalThis, 'fetch').mockImplementation(() => new Promise(() => {}));
  const catalog = { ...testCatalog, decks: [...testCatalog.decks, { ...testCatalog.decks[0], id: 'hunters', name: '公路猎手' }] };
  render(<MatchPanel launch={{ practice: true }} catalog={catalog} onClose={vi.fn()} onEnter={vi.fn()} />);
  const botDeck = screen.getByRole('combobox', { name: '人机套牌' });
  expect(botDeck).toHaveValue('random');
  fireEvent.change(botDeck, { target: { value: 'hunters' } });
  fireEvent.click(screen.getByRole('button', { name: '开始陪练' }));
  expect(JSON.parse(String(fetch.mock.calls[0][1]?.body))).toMatchObject({
    deck: catalog.decks[0].id, botDeck: 'hunters', allowBots: true, botAfterSeconds: 0,
  });
  fetch.mockRestore();
});
