import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { ResponseWindow, stackCues } from './ResponseWindow';
import { ChoicePanel, mulliganSummary } from './ChoicePanel';
import { Table } from './Table';
import { testCard, testCatalog, testChoice, testView } from './testFixtures';
import type { CardDefinition, StackEffect, View } from './types';

const defs = new Map<string, CardDefinition>([
  ['JC019', { id: 'JC019', name: '弥尔顿的镇魔枪', kind: 'attachment', cost: 2, text: '对目标造成1点不能被防止的伤害。' }],
  ['WM099', { id: 'WM099', name: '绝命秘仪', kind: 'spell', cost: 3, text: '不能被终止，不能被响应，造成1点创伤。' }],
  ['JC012', { id: 'JC012', name: '帷幕守望徽记', kind: 'attachment', cost: 2, subtypes: ['徽章'], text: '结附于本方秘社。' }],
  ['C1', { id: 'C1', name: '低费角色', kind: 'character', cost: 2, text: '' }],
  ['C5', { id: 'C5', name: '高费角色', kind: 'character', cost: 5, text: '' }],
]);

const playingView: View = {
  ...testView,
  status: 'playing',
  players: [
    ...testView.players,
    { id: 'p1', seat: 1, name: '乙', team: 1, deckId: 'watchers', ready: true, eliminated: false, handCount: 1, deckCount: 49, score: 0 },
  ],
  regions: [{
    id: 'region:0', index: 0, cardId: 'DQJC112', name: '纽约', threshold: 4, points: 3,
    influence: [0, 0], iconsByTeam: [{ investigation: 0, combat: 0, influence: 0 }, { investigation: 0, combat: 0, influence: 0 }],
    characters: [],
  }],
};

describe('TableCues (stack protection badges, target glow, and mulligan hints)', () => {
  it('renders stack protection/danger badges and flags hostile targets on our team', () => {
    const effect: StackEffect = {
      id: 'st-1',
      label: '绝命秘仪',
      controller: 'p1',
      cardId: 'WM099',
      targets: ['c-ally'],
      targetSummaries: [{ instanceId: 'c-ally', label: '我方调查员', kind: 'character', owner: 'p0', controller: 'p0', region: 0, valid: true, status: 'valid' }],
      resolutionState: 'awaitingResponses',
    };
    const view: View = { ...playingView, stack: [effect] };
    expect(stackCues(effect, view, defs, 0).map(c => c.label)).toEqual(['不可终止', '不可响应', '创伤', '指向我方']);
    render(<ResponseWindow view={view} definitions={defs} yourTeam={0} busy={false} uncertain={false} connection="online" onSelectCard={vi.fn()} />);
    expect(screen.getByText('不可终止')).toBeTruthy();
    expect(screen.getByText('不可响应')).toBeTruthy();
    expect(screen.getByText('创伤')).toBeTruthy();
    expect(screen.getByText('指向我方')).toBeTruthy();
  });

  it('marks board cards targeted by enemy stack effects with data-stack-role=threat', () => {
    const allyCard = { ...testCard, instanceId: 'c-ally', owner: 'p0', controller: 'p0', region: 0 };
    const view: View = {
      ...playingView,
      regions: playingView.regions.map((r, idx) => idx === 0 ? { ...r, characters: [allyCard] } : r),
      stack: [{
        id: 'st-2',
        label: '镇魔枪射击',
        controller: 'p1',
        cardId: 'JC019',
        region: 0,
        targets: ['c-ally'],
        targetSummaries: [{ instanceId: 'c-ally', label: allyCard.name, kind: 'character', owner: 'p0', controller: 'p0', region: 0, valid: true, status: 'valid' }],
        resolutionState: 'awaitingResponses',
      }],
    };
    const { container } = render(<Table view={view} catalog={testCatalog} busy={false} onAction={vi.fn()} />);
    expect(container.querySelector('[data-card-instance="c-ally"]')?.getAttribute('data-stack-role')).toBe('threat');
  });

  it('shows live opening hand curve and emblem hint during mulligan', () => {
    const opts = [
      { id: 'h1', label: '帷幕守望徽记', card: { ...testCard, instanceId: 'h1', cardId: 'JC012', name: '帷幕守望徽记', kind: 'attachment', cost: 2 } },
      { id: 'h2', label: '低费角色', card: { ...testCard, instanceId: 'h2', cardId: 'C1', name: '低费角色', kind: 'character', cost: 2 } },
      { id: 'h3', label: '高费角色', card: { ...testCard, instanceId: 'h3', cardId: 'C5', name: '高费角色', kind: 'character', cost: 5 } },
    ];
    expect(mulliganSummary(opts, [], defs).text).toContain('含徽记起手');
    expect(mulliganSummary(opts, ['h2', 'h3'], defs).tone).toBe('warn');
    render(<ChoicePanel choice={{ ...testChoice, kind: 'mulligan', min: 0, max: 3, allowDecline: true, options: opts }} action={{ id: 'choose', kind: 'choose', label: '确认', choiceId: testChoice.id }} definitions={defs} busy={false} onSubmit={vi.fn()} viewerId="p0" />);
    expect(screen.getByText(/保留 3 张（角色 2 · ≤2费 2 · 徽记 1）/)).toBeTruthy();
  });

  it('allows targeting a card currently on the stack via the stack picker and response window', () => {
    const counterSpell = { ...testCard, instanceId: 'hand-counter', cardId: 'WM099', name: '终止术', kind: 'spell', owner: 'p0', controller: 'p0' };
    const stackEffect: StackEffect = {
      id: 'stack-enemy-spell',
      label: '敌方秘仪',
      controller: 'p1',
      cardId: 'JC019',
      resolutionState: 'awaitingResponses',
    };
    const legalAction = {
      id: 'play-counter',
      kind: 'play',
      label: '打出终止术',
      cardId: counterSpell.instanceId,
      targetId: stackEffect.id,
    };
    const submit = vi.fn();
    const view: View = {
      ...playingView,
      hand: [counterSpell],
      stack: [stackEffect],
      legalActions: [legalAction, { id: 'pass', kind: 'pass', label: '让过' }],
    };
    render(<Table view={view} catalog={testCatalog} busy={false} onAction={submit} />);
    fireEvent.click(screen.getByRole('button', { name: /终止术/ }));
    const pickButtons = screen.getAllByRole('button', { name: /点此选择此堆叠目标|堆叠 · 敌方秘仪/ });
    expect(pickButtons.length).toBeGreaterThan(0);
    fireEvent.click(pickButtons[0]);
    const confirmBtn = screen.getByRole('button', { name: /确认/ });
    fireEvent.click(confirmBtn);
    expect(submit).toHaveBeenCalledWith(legalAction);
  });
});
