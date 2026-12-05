import { render } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { Table } from './Table';
import { testCard, testCatalog, testView } from './testFixtures';
import type { View } from './types';

const region = { id: 'region-one', index: 0, cardId: 'JC001', name: '地区', threshold: 3, points: 1, influence: [0, 0] as [number, number], characters: [] };
const view: View = { ...testView, status: 'playing', regions: [region], legalActions: [] };

it('flashes a card that moved zone, but not on first load or when nothing moved', () => {
  const app = render(<Table view={view} catalog={testCatalog} busy={false} connection="online" onAction={vi.fn()} />);
  const tile = () => app.container.querySelector(`[data-card-instance="${testCard.instanceId}"]`)!;
  expect(tile()).not.toHaveClass('hg-fresh');
  app.rerender(<Table view={{ ...view, version: 2 }} catalog={testCatalog} busy={false} connection="online" onAction={vi.fn()} />);
  expect(tile()).not.toHaveClass('hg-fresh');
  app.rerender(<Table view={{ ...view, version: 3, hand: [], regions: [{ ...region, characters: [{ ...testCard, controller: 'p0' }] }] }} catalog={testCatalog} busy={false} connection="online" onAction={vi.fn()} />);
  expect(tile()).toHaveClass('hg-fresh');
});
