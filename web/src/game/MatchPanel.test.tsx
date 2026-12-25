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
  const botDiff = screen.getByRole('combobox', { name: '人机难度' });
  expect(botDiff).toHaveValue('standard');
  fireEvent.change(botDiff, { target: { value: 'master' } });
  fireEvent.click(screen.getByRole('button', { name: '开始陪练' }));
  expect(JSON.parse(String(fetch.mock.calls[0][1]?.body))).toMatchObject({
    deck: catalog.decks[0].id, botDeck: 'hunters', botDifficulty: 'master', allowBots: true, botAfterSeconds: 0,
  });
  fetch.mockRestore();
});

it('marks presets, lists the selected emblems and offers a regular 50-card lesson only in solo practice', () => {
  sessionStorage.clear();
  const badges = ['JC012','JC025','JC053','JC039','XQ39'].map(id => ({
    id,name:id === 'XQ39'?'方碑印记':id,kind:'attachment',cost:2,subtypes:['徽章'],text:'结附于秘社',loyalty:['黑色'],
  }));
  const catalog = {...testCatalog, cards:[...testCatalog.cards,...badges], decks:[...testCatalog.decks,
    {...testCatalog.decks[0],id:'other',name:'方碑',cards:[{cardId:'XQ39',count:2}]}]};
  const panel = (practice:boolean) => <MatchPanel launch={{practice}} catalog={catalog} onClose={vi.fn()} onEnter={vi.fn()}/>;
  const match = render(panel(false));
  expect(screen.queryByRole('button',{name:'换用徽记练习套牌'})).toBeNull();
  expect(screen.getByText('这套牌未带徽记')).toBeVisible();
  fireEvent.change(screen.getByRole('combobox',{name:'套牌'}),{target:{value:'other'}});
  expect(screen.getByText(/方碑印记 · 2 张/)).toBeVisible();
  fireEvent.change(screen.getByRole('combobox',{name:'套牌'}),{target:{value:'random'}});
  expect(screen.queryByText('这套牌未带徽记')).toBeNull();
  match.unmount();
  const fetch = vi.spyOn(globalThis,'fetch').mockImplementation(() => new Promise(() => {}));
  render(panel(true));
  fireEvent.click(screen.getByRole('button',{name:'换用徽记练习套牌'}));
  expect(screen.getByText(/5 种徽记 · 15 张/)).toBeVisible();
  fireEvent.click(screen.getByRole('button',{name:'开始陪练'}));
  const {deck} = JSON.parse(String(fetch.mock.calls[0][1]?.body));
  expect(deck.name).toBe('徽记练习');
  expect(deck.cards.reduce((n:number,c:{count:number}) => n+c.count,0)).toBe(50);
  for(const card of badges) expect(deck.cards).toContainEqual({cardId:card.id,count:3});
  fetch.mockRestore();
  sessionStorage.clear();
});
