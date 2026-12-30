import {publishedScanHash} from '../../../tools/cards/scan-hash.mjs';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { render, screen, fireEvent } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { catalog } from '../../../rust-game-wasm/tests/current-kernel.mjs';
import { CardTile, visibleCard } from './CardTile';
import { ReadModal } from './ReadModal';
const blank = catalog.cards.find(c => c.id === 'JC125');
const card = { ...blank, cardId: blank.id, instanceId: 'equipped', owner: 'p2', controller: 'p0', region: 2,
  exhausted: false, faceDown: false, currentBarrier: true, defense: 2, icons: { investigation: 1, combat: 0, influence: 0 } };
it('shows authoritative host barrier, temporary investigation and defense to four seats, then removes the lost grant', () => {
  const rendered = render(<CardTile card={card} definition={blank} viewerId="p0" />);
  for (const viewer of ['p0', 'p1', 'p2', 'p3']) {
    rendered.rerender(<CardTile card={card} definition={blank} viewerId={viewer} />);
    expect(screen.getByText('屏障')).toBeInTheDocument();
    expect(screen.getByLabelText('当前有效图标：调查1，战斗0，势力0')).toBeInTheDocument();
    expect(screen.getByText('当前防御 2 · 印刷防御 1')).toBeInTheDocument();
  }
  rendered.rerender(<CardTile card={{ ...card, currentBarrier: undefined, defense: 1,
    icons: { investigation: 0, combat: 0, influence: 0 } }} definition={blank} viewerId="p0" />);
  expect(screen.queryByText('屏障')).not.toBeInTheDocument();
  rendered.unmount();
});
it('concealment hides stale host barrier from all seats and print from every unauthorized seat', () => {
  const hidden = { ...card, faceDown: true, kind: 'hidden' };
  const rendered = render(<CardTile card={hidden} definition={blank} viewerId="p0" />);
  expect(screen.queryByText('屏障')).not.toBeInTheDocument();
  for (const viewer of ['p1', 'p2', 'p3']) {
    expect(visibleCard(hidden, viewer).currentBarrier).toBeUndefined();
    rendered.rerender(<CardTile card={hidden} definition={blank} viewerId={viewer} />);
    expect(screen.getByRole('button', { name: '查看暗藏者' })).toBeInTheDocument();
    expect(screen.queryByText('屏障')).not.toBeInTheDocument();
    expect(screen.queryByText(blank.name)).not.toBeInTheDocument();
  }
  rendered.unmount();
});
for (const [id, sha, fields] of [
  ['JC071', publishedScanHash('JC071'), { cost: 2, loyalty: ['白色'], defense: 1, magic: '星辰', permanentIcons: { investigation: 0, combat: 0, influence: 1 } }],
  ['JC073', publishedScanHash('JC073'), { cost: 3, loyalty: ['白色'], kind: 'attachment', magic: '星辰', subtypes: ['装备', '护身符'] }],
  ['JC102', publishedScanHash('JC102'), { cost: 2, loyalty: ['紫色'], magic: '鲜血', subtypes: ['法术', '阴'], abilities: [{ key: 'damage-character', timing: 'actionFast' }] }],
  ['JC132', publishedScanHash('JC132'), { cost: 4, color: '中立', loyalty: ['黄色'], magic: '心灵', subtypes: ['法术', '空间'] }],
]) it(`preserves ${id} original bytes, corrected loyalty and readable printed text`, () => {
  const d = catalog.cards.find(c => c.id === id);
  expect(d).toMatchObject(fields);
  expect(createHash('sha256').update(readFileSync(resolve(`public/cards/${id}.jpg`))).digest('hex')).toBe(sha);
  const rendered = render(<ReadModal card={{ ...d, cardId: id, instanceId: id, owner: 'p0', controller: 'p0',
    exhausted: false, faceDown: false }} definition={d} viewerId="p0" onClose={vi.fn()} />);
  fireEvent.click(screen.getByRole('button', { name: '当前状态与文字' }));
  if (id === 'JC102') expect(screen.getByText('忠诚 紫色 · 鲜血')).toBeInTheDocument();
  fireEvent.click(screen.getByRole('button', { name: '原始牌面' }));
  expect(screen.getByRole('img', { name: `${d.name}原始牌面` })).toHaveAttribute('src', `/cards/${id}.jpg`);
  rendered.unmount();
});
