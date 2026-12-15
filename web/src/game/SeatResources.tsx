import type { Attachment, Card } from './types';

// An exhausted asset still supplies both printed symbols. Never inspect the card behind an asset.
export function loyaltySymbols(assets: Card[]) {
  const icons = new Map<string, number>();
  for (const asset of assets) {
    if (asset.faceDown) continue;
    for (const icon of [asset.color?.replace(/色$/, ''), asset.magic]) {
      if (icon) icons.set(icon, (icons.get(icon) ?? 0) + 1);
    }
  }
  return [...icons];
}

export function Loyalty({ assets, owner }: { assets: Card[]; owner: string }) {
  const icons = loyaltySymbols(assets);
  if (!icons.length) return null;
  const summary = icons.map(([symbol, n]) => symbol + n).join('、');
  return <span className="seat-loyalty" role="img" aria-label={owner + '的资产忠诚 · ' + summary}
    title={'资产忠诚 · ' + summary + '。横置仍提供忠诚。'}>
    <span>忠诚</span>{icons.map(([symbol, n]) =>
      <b key={symbol} data-symbol={symbol}>{symbol}<strong>{n}</strong></b>)}
  </span>;
}

export function Emblem({ card, selected, targeted, hint, tag, onCard }: {
  card: Attachment; selected: boolean; targeted: boolean; hint?: string; tag?: string; onCard: (id: string) => void;
}) {
  // Readiness is public. Whether a particular ability can be declared belongs to the acting seat.
  const state = card.exhausted ? '已用' : card.text === '' ? '失效' : '就绪';
  const name = card.name + (tag ? ' #' + tag : '');
  return <button type="button" className="seat-emblem" data-card-instance={card.instanceId}
    data-card-controller={card.controller} data-card-owner={card.owner} data-card-exhausted={card.exhausted}
    data-card-actionable={!!hint} data-card-targeted={targeted} aria-pressed={selected}
    aria-label={'查看' + name + ' · ' + state + (hint ? ' · ' + hint : '')}
    title={name + ' · ' + (card.exhausted ? '已横置' : '未横置') + (hint ? ' · ' + hint : '')}
    onClick={() => onCard(card.instanceId)}>
    <span aria-hidden="true">{card.exhausted ? '↷' : state === '失效' ? '×' : '✦'}</span>
    <span>{name}</span><b>{state}</b>
  </button>;
}
