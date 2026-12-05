import sourcePool from '../../../rust-game/data/cards.json' with {type:'json'};
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { fireEvent, render, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { kernel } from '../../../rust-game-wasm/tests/current-kernel.mjs';
import { ReadModal } from './ReadModal';
import { cardScanUrl } from './cardScans';
const catalog = JSON.parse(kernel.catalog());
const definitions = new Map(catalog.cards.map(card => [card.id, card]));
const scans = JSON.parse(readFileSync(resolve('public/card-scans.json'), 'utf8'));

it.each(['JZ30', 'BQ028', 'BQ040', 'WM059', 'BQ078', 'JZ44', 'JZ45', 'XQ18'])('reads the admitted %s original and preserves its reviewed source bytes', id => {
  const definition = definitions.get(id); expect(definition).toBeDefined();
  const registered = scans[id]; expect(cardScanUrl(id)).toBe(registered.url);
  expect(createHash('sha256').update(readFileSync(resolve('public' + registered.url))).digest('hex')).toBe(registered.sha256);
  render(<ReadModal card={{ ...definition, cardId: id, instanceId: `read-${id}`, owner: 'p0', controller: 'p0' }} definition={definition} viewerId="p0" onClose={vi.fn()} />);
  fireEvent.click(screen.getByRole('button', { name: '原始牌面' }));
  expect(screen.getByRole('img', { name: `${definition.name}原始牌面` })).toHaveAttribute('src', registered.url);
});
it('uses the current candidate and retains the reviewed XQ18', () => {
  expect(catalog.engineVersion).toBe(sourcePool.engineVersion);
  expect(catalog.cardPoolVersion).toBe(sourcePool.cardPoolVersion);
  expect(catalog.cards).toHaveLength(sourcePool.cards.length);
  for(const id of ['BQ033','BQ009','BQ001'])expect(definitions.get(id).supported,id).toBe(true);
  for(const id of ['BQ034','CQ25','XG25'])expect(definitions.get(id).supported,id).toBe(true);
  expect(catalog.cards.filter(card => card.supported)).toHaveLength(sourcePool.cards.filter(c => c.supported !== false).length);
  expect(definitions.has('XQ18')).toBe(true);
});
