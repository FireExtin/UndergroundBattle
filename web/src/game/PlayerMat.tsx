import { CardTile } from './CardTile';
import { Emblem, isEmblem, Loyalty } from './SeatResources';
import type { Card, CardDefinition, Catalog, Player, View } from './types';

export function PlayerMat({ ownTeam, player, view, catalog, definitions, candidateHints, responsePreview, selectedIds, targetIds, picking, tagFor, onCard, onPreview, onReadDeckTop }: {
  ownTeam: number; player: Player; view: View; catalog: Catalog | null; definitions: Map<string, CardDefinition>; candidateHints: Map<string, string>; responsePreview: boolean;
  selectedIds: Set<string>; targetIds: Set<string>; picking: boolean; tagFor: (card: Card) => string | undefined; onCard: (id: string) => void; onPreview: (id: string | null) => void; onReadDeckTop: () => void;
}) {
  const assets = view.assets.filter(card => card.controller === player.id);
  const readyAssets = assets.filter(card => !card.exhausted).length;
  const stepResources = player.stepResources ?? 0;
  const mine = player.id === view.you;
  const societyZone = view.societyZones?.find(zone => zone.playerId === player.id);
  const coreZone = view.coreZones?.find(zone => zone.playerId === player.id);
  const societyAttachments = view.attachments?.filter(item => item.hostId === societyZone?.id) || [];
  const badges = societyAttachments.filter(card => !card.faceDown &&
    isEmblem(card.currentSubtypes ?? definitions.get(card.cardId || '')?.subtypes));
  const otherAttachments = societyAttachments.filter(card => !badges.includes(card));
  const renderCard = (card: Card) => <CardTile key={card.instanceId} card={card} definition={definitions.get(card.cardId || '')} viewerId={view.you} compact owner={view.players.find(item => item.id === card.owner)} controller={view.players.find(item => item.id === card.controller)} sameNameTag={tagFor(card)} selected={selectedIds.has(card.instanceId)} targeted={targetIds.has(card.instanceId)} actionable={candidateHints.has(card.instanceId)} actionHint={candidateHints.get(card.instanceId)} onSelect={() => onCard(card.instanceId)} onPreview={() => onPreview(card.instanceId)} onPreviewEnd={() => onPreview(null)} />;
  const renderPile = (kind: 'graveyard' | 'scoreCards' | 'headquarters', label: string) => {
    const cards = kind === 'headquarters' ? (view.headquarters?.find(zone => zone.playerId === player.id)?.cards || []) : view[kind].filter(card => card.owner === player.id);
    const hasTargets = picking && cards.some(card => targetIds.has(card.instanceId));
    return <details open={hasTargets || undefined} className={`hg-public-zones hg-table-pile hg-${kind}-pile${hasTargets ? ' hg-pile-targeted' : ''}`} data-empty={!cards.length} data-pile-owner={player.id} data-pile-kind={kind} data-pile-targeted={hasTargets}>
      <summary aria-label={`查看${player.name}的${label}，${cards.length}张`}><span>{label}</span><span className="hg-pile-card" aria-hidden="true"><b>{kind === 'scoreCards' ? player.score : cards.length}</b></span></summary>
      <div className="hg-pile-fan"><h3>{player.name} · {label}{hasTargets ? ' · 点选合法目标' : ''}</h3><div className="hg-zone-cards">{(hasTargets ? cards.filter(card => targetIds.has(card.instanceId)) : cards).map(renderCard)}{!cards.length && <p className="hg-empty">这里还没有牌</p>}</div></div>
    </details>;
  };
  return <section className={`hg-player-mat hg-team-${player.team}${mine ? ' hg-player-you' : ''}`} data-player-zone={player.id} data-team={player.team} data-side={player.team === ownTeam ? 'mine' : 'opponent'} aria-label={`${player.name}的玩家区`}>
    <div className="hg-player-strip"><span className="hg-piece-avatar" aria-hidden="true">{player.seat + 1}</span>{targetIds.has(player.id) ? <button type="button" className="hg-player-target" data-player-target={player.id} aria-pressed={selectedIds.has(player.id)} onClick={() => onCard(player.id)}>选择玩家{player.name}</button> : <strong>{player.name}{view.you === 'spectator' ? ` · 团队 ${player.team + 1}` : mine ? ' · 你' : player.team === ownTeam ? ' · 队友' : ' · 对方'}</strong>}{player.isBot && <span className={`hg-bot-mark${player.botDifficulty === 'master' ? ' hg-bot-master' : ''}`}>{player.botDifficulty === 'master' ? '大师 AI' : '人机'}</span>}<small>席位 {player.seat + 1} · {player.deckName || catalog?.decks.find(deck => deck.id === player.deckId)?.name || '秘社'}{mine && view.yourDeck ? ` · 原始 ${view.yourDeck.cards.reduce((total, card) => total + card.count, 0)} 张` : ''}{player.eliminated ? ' · 已出局' : ''}</small>{(player.honor ?? 0) > 0 && <span aria-label={`${player.name}名誉点 ${player.honor}`}>名誉 {player.honor}</span>}</div>
    {societyZone && targetIds.has(societyZone.id) && <button type="button" className="hg-player-target" data-card-targeted="true" data-zone-target={societyZone.id} aria-pressed={selectedIds.has(societyZone.id)} onClick={() => onCard(societyZone.id)}>选择{player.name}的秘社</button>}
    <div className="hg-seat-zones">
      <div className="hg-seat-counts" aria-label="玩家资源">
        <div className={`hg-other-hand${mine ? ' hg-own-hand-count' : ''}`} aria-label={`${player.name}的手牌，${player.handCount}张${mine ? '' : '，身份隐藏'}`} data-hand-owner={player.id} data-hand-count={player.handCount}>手牌 <b>{player.handCount}</b></div>
        <span className="hg-mat-resource" data-step-resources={stepResources}>费用 <b>{readyAssets + stepResources}</b><span className="hg-desktop-cost">{stepResources > 0 ? <span> · 资产 {readyAssets} / {assets.length} · 本步骤费用 +{stepResources}</span> : <> / {assets.length}</>}</span></span>
        <details className="hg-mat-assets" data-empty={!assets.length} open={assets.some(card => targetIds.has(card.instanceId)) || undefined} aria-label={`${player.name}的资产`}><summary>资产 <b>{assets.length}</b></summary><div className="hg-assets">{assets.map(renderCard)}{!assets.length && <span className="hg-table-empty">尚无资产</span>}</div></details>
        <div className="hg-table-pile hg-deck-pile" aria-label={`${player.name}的牌库，${player.deckCount}张`}><span>牌库</span><b>{player.deckCount}</b></div>
        {renderPile('graveyard', '墓地')}
        {renderPile('scoreCards', '计分')}
        <Loyalty assets={assets} owner={player.name}/>
      </div>
      {mine && view.privateDeckTop && <button type="button" className="hg-small-read" onClick={onReadDeckTop}>检视顶牌</button>}
      {view.headquarters?.some(zone => zone.playerId === player.id) && renderPile('headquarters', '集团总部')}
      <div className="hg-seat-society">
        <section className="hg-society-zone" aria-label={`${player.name}的秘社区`} data-society-zone={societyZone?.id} data-society-player={player.id} data-default-society={(!societyZone?.card && !societyZone?.sideStory && !societyZone?.extraSideStory && !societyZone?.exposure && !societyZone?.secrecy && (societyZone?.handLimit === undefined || societyZone.handLimit === 7) && !otherAttachments.length && !player.destructionMarkers) || undefined}>
          <strong>秘社</strong>
          {societyZone?.sideStory && <small>进行中的支线 · {societyZone.sideStory}</small>}
          {societyZone?.extraSideStory && <small>额外支线 · {societyZone.extraSideStory}</small>}
          {!!societyZone?.exposure && <small>暴露 {societyZone.exposure}</small>}
          {!!societyZone?.secrecy && <small>隐秘 {societyZone.secrecy}</small>}
          {societyZone?.card ? <><div className="hg-society-piece">{renderCard(societyZone.card)}</div><small>{societyZone.card.exhausted ? '已横置' : '未横置'}</small></> : <small className="empty-society">{!societyZone ? '未开放' : view.status === 'lobby' ? '开局时公开' : '未选择'}</small>}
          {!!player.destructionMarkers && <small>毁灭标志 {player.destructionMarkers} · 已计入分数扣减</small>}
          {societyZone?.handLimit !== undefined && <small className="hg-seat-hand-limit">手牌上限 {societyZone.handLimit}</small>}
          {(badges.length > 0 || otherAttachments.length > 0) && <div className="hg-society-attachments" aria-label={`${player.name}的秘社附属`}>
            {!!badges.length && <div className="seat-emblems">{badges.map(item => <Emblem preview={responsePreview} key={item.instanceId} card={item} tag={tagFor(item)}
              selected={selectedIds.has(item.instanceId)} targeted={targetIds.has(item.instanceId)}
              hint={item.controller === view.you ? candidateHints.get(item.instanceId) : undefined} onCard={onCard} />)}</div>}
            {otherAttachments.map(renderCard)}
          </div>}
        </section>
        {coreZone && <section className="hg-society-zone" aria-label={`${player.name}的核心区`} data-core-player={player.id}><strong>核心区</strong>{coreZone.rest > 0 && <small>休整 {coreZone.rest} · 再派遣额外代价 {coreZone.rest * 2}（费用或名誉）</small>}{coreZone.card ? renderCard(coreZone.card) : <small>核心当前不在此区</small>}</section>}
      </div>
    </div>
  </section>;
}
