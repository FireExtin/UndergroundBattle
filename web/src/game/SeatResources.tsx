import { cardScanUrl } from './cardScans';
import type { Attachment, Card, CardDefinition, Deck } from './types';

export const isEmblem = (subtypes?: string[]) => !!subtypes?.includes('徽章');

function Seal({ id }: { id?: string }) {
  const src = cardScanUrl(id);
  return <span className="emblem-seal" aria-hidden="true">{src ? <img src={src} alt="" draggable={false}/> : '✦'}</span>;
}

export function deckEmblems(deck: Pick<Deck, 'cards'>, cards: CardDefinition[]) {
  return deck.cards.flatMap(({ cardId, count }) => {
    const card = cards.find(c => c.id === cardId);
    return card && count && isEmblem(card.subtypes) ? [{ card, count }] : [];
  });
}

export function DeckEmblems({ deck, cards }: { deck?: Pick<Deck, 'cards'>; cards: CardDefinition[] }) {
  if (!deck || !cards.some(c => isEmblem(c.subtypes))) return null;
  const emblems = deckEmblems(deck, cards);
  if (!emblems.length) return <small className="deck-without-emblem">这套牌未带徽记</small>;
  return <details className="deck-emblems">
    <summary><span>{emblems.map(({ card }) => <Seal key={card.id} id={card.id}/>)}</span>
      {emblems.length === 1 ? emblems[0].card.name : emblems.length + ' 种徽记'} · {emblems.reduce((n, e) => n + e.count, 0)} 张
      <small>查看用法</small></summary>
    <p>抽到后点手牌，将徽记打到秘社。结算后点席位旁的徽记发动能力。</p>
    {emblems.map(({ card }) => <p key={card.id}><b>{card.name} · {card.cost} 费 · 忠诚 {card.loyalty?.join(' ')}</b>{card.text}</p>)}
  </details>;
}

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

export function emblemState(card: Card) {
  return card.text === '' ? '失效' : card.exhausted ? '已用' : '未横置';
}

export function Emblem({ card, selected, targeted, hint, preview, tag, onCard }: {
  card: Attachment; selected: boolean; targeted: boolean; hint?: string; preview: boolean; tag?: string; onCard: (id: string) => void;
}) {
  // Readiness is public. Whether a particular ability can be declared belongs to the acting seat.
  const state = targeted ? '可选择' : hint ? preview ? '可连锁' : '可发动' : emblemState(card);
  const name = card.name + (tag ? ' #' + tag : '');
  return <button type="button" className="seat-emblem" data-card-instance={card.instanceId}
    data-card-controller={card.controller} data-card-owner={card.owner} data-card-exhausted={card.exhausted}
    data-card-actionable={!!hint} data-card-targeted={targeted} aria-pressed={selected}
    aria-label={'查看' + name + ' · ' + state + (hint ? ' · ' + hint : '')}
    title={name + ' · ' + (card.exhausted ? '已横置' : '未横置') + (hint ? ' · ' + hint : '')}
    onClick={() => onCard(card.instanceId)}>
    <Seal id={card.cardId}/><span>{name}</span>
    <b><span aria-hidden="true">{card.exhausted ? '↷ ' : hint ? '▶ ' : ''}</span>{state}</b>
  </button>;
}
