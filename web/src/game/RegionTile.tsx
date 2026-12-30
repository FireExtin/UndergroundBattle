import type { CSSProperties } from 'react';
import { CardTile, visibleCard } from './CardTile';
import { cardScanUrl } from './cardScans';
import { ArchiveArtwork } from './ArchivePresentation';
import { CityPlate } from './AstralBoard';
import { CityAir, lookAround } from './CityScene';
import { DropZones, type Drag } from './HandDrag';
import { Sigil } from './Theatre';
import type { Attachment, Card, CardDefinition, Player, Region, View } from './types';
import { CONTEST_NAMES, regionLabel } from './phaseLabel';

function RegionScore({ region, yourTeam, bonus }: { region: Region; yourTeam: number; bonus?: Card['icons'] }) {
  const theirTeam = 1 - yourTeam;
  const icons = (team: number) => region.iconsByTeam?.[team];
  const keys = [['investigation', '◈', '调查'], ['combat', '⚔', '战斗'], ['influence', '⚑', '势力']] as const;
  const markers = (team: number) => region.influence[team] || 0;
  const row = (team: number, side: 'mine' | 'theirs') => {
    const own = icons(team); const other = icons(team === yourTeam ? theirTeam : yourTeam);
    return <div className="hg-score-row" data-side={side}>
      <span className="hg-score-who">{side === 'mine' ? '我方' : '对方'}</span>
      {keys.map(([key, glyph, label]) => <span key={key} className="hg-score-icon" title={label} data-lead={(own?.[key] ?? 0) + (side === 'mine' ? bonus?.[key] ?? 0 : 0) > (other?.[key] ?? 0) + (side === 'theirs' ? bonus?.[key] ?? 0 : 0)}>{glyph}<b key={own?.[key]} data-forecast={side === 'mine' && !!bonus?.[key]}>{(own?.[key] ?? 0) + (side === 'mine' ? bonus?.[key] ?? 0 : 0)}</b></span>)}
      <span className="hg-influence-pips" role="img" aria-label={`${side === 'mine' ? '我方' : '对方'}势力标志 ${markers(team)}，控制阈值 ${region.threshold}`}>
        {Array.from({ length: region.threshold }, (_, index) => <i key={index} aria-hidden="true" data-lit={index < markers(team)} />)}
      </span>
      <em key={markers(team)} data-token={markers(team) > 0}>{markers(team)}/{region.threshold}</em>
    </div>;
  };
  return <div className="hg-region-score" aria-label={`${region.name}记分板`}>{row(theirTeam, 'theirs')}{row(yourTeam, 'mine')}</div>;
}

export function regionLeader(region: Region, yourTeam: number) {
  const lead = region.influence[yourTeam] - region.influence[1 - yourTeam];
  return lead > 0 ? 'mine' : lead < 0 ? 'theirs' : undefined;
}

export function regionAwake(region: Region, view: View, drag?: Drag) {
  return !!view.step?.startsWith(`region:${region.index}:`) ||
    view.stack.some(effect => effect.region === region.index) ||
    (region.threshold > 0 && region.influence.some(n => n >= region.threshold)) ||
    (drag?.drop?.region === region.index && drag.drop.kind === 'conceal');
}

export function RegionTile({ yourTeam, midnight, zoom, world, still, drag, region, view, definitions, candidateHints, selected, targeted, available, onRegion, onCard, onPreview, onRead, selectedIds, targetIds, stackRoles, tagFor }: {
  yourTeam: number; midnight: boolean; zoom?: (index:number|null)=>void; world: boolean; still: boolean; drag?: Drag; region: Region; view: View; definitions: Map<string, CardDefinition>; candidateHints: Map<string, string>; selected: boolean; targeted: boolean; available: boolean;
  onRead: (card: Card) => void; onRegion: () => void; onCard: (id: string) => void; onPreview: (id: string | null) => void; selectedIds: Set<string>; targetIds: Set<string>; stackRoles?: Map<string, 'threat' | 'ally'>;
  tagFor: (card: Card) => string | undefined;
}) {
  if (region.cardId === '') return <article id={`hg-region-${region.index}`} aria-label={`地区 ${region.index + 1} · 空位`} className="hg-region hg-region-empty">
    <span>地区 {region.index + 1} · 空位</span>
  </article>;
  const mountedTag = (item: Attachment) => { const tag = tagFor(item); return tag && <small className="hg-instance-tag">#{tag}</small>; };
  // Mounted objects keep their names; seat, control and instance details are display-only extras.
  const seatOf = (id: string) => view.players.find(player => player.id === id);
  const mountedSeat = (item: Attachment) => { const controller = seatOf(item.controller); return controller && <span className={`hg-piece-avatar hg-team-${controller.team}`} aria-hidden="true">{controller.seat + 1}</span>; };
  const mountedDescription = (item: Attachment) => {
    const owner = seatOf(item.owner); const controller = seatOf(item.controller); const tag = tagFor(item);
    const named = (player: Player) => `${player.name}${player.id === view.you ? '（你）' : ''}`;
    return [owner && `${named(owner)} 拥有${controller && controller.id !== owner.id ? `，${named(controller)} 操控` : ''}`, tag && `同名对象 #${tag}`].filter(Boolean).join('；') || undefined;
  };
  const independent = region.characters.filter(card => card.controller === 'independent');
  const renderPiece = (card: Card) => <div key={card.instanceId} className="hg-region-piece"><CardTile astral={midnight?'midnight':!!zoom} onRead={() => onRead(card)} card={card} definition={definitions.get(card.cardId || '')} viewerId={view.you} owner={view.players.find(player => player.id === card.owner)} controller={view.players.find(player => player.id === card.controller)} sameNameTag={tagFor(card)} actionable={candidateHints.has(card.instanceId)} actionHint={candidateHints.get(card.instanceId)} compact attachmentCount={view.attachments?.filter(attachment => attachment.hostId === card.instanceId).length} selected={selectedIds.has(card.instanceId)} targeted={targetIds.has(card.instanceId)} stackRole={stackRoles?.get(card.instanceId)} onSelect={() => view.pendingChoice && !targetIds.has(card.instanceId) ? onRead(card) : onCard(card.instanceId)} onPreview={() => onPreview(card.instanceId)} onPreviewEnd={() => onPreview(null)} />{view.attachments?.filter(item => item.hostId === card.instanceId).map(item => <button type="button" key={item.instanceId} className="hg-mounted-object" data-attachment-instance={item.instanceId} data-card-actionable={candidateHints.has(item.instanceId)} data-card-targeted={targetIds.has(item.instanceId)} data-stack-role={stackRoles?.get(item.instanceId)} aria-pressed={selectedIds.has(item.instanceId)} onClick={() => onCard(item.instanceId)} onMouseEnter={() => onPreview(item.instanceId)} onMouseLeave={() => onPreview(null)} aria-label={`查看附属${visibleCard(item, view.you).name}`} aria-description={mountedDescription(item)} data-control-differs={item.controller !== item.owner || undefined}>{mountedSeat(item)}{visibleCard(item, view.you).name}{mountedTag(item)}{candidateHints.get(item.instanceId) && <small className="hg-mounted-action-hint">◇ {candidateHints.get(item.instanceId)}</small>}</button>)}</div>;
  const renderSide = (team: number) => {
    const characters = region.characters.filter(card => view.players.find(player => player.id === card.controller)?.team === team);
    const mine = yourTeam === team;
    const icons = region.iconsByTeam?.[team];
    return <div className={`hg-region-side hg-team-${team}`} data-team={team} data-side={mine ? 'mine' : 'opponent'}><div className="hg-region-side-label"><span>{mine ? '我方' : '对方'} · {characters.length} 张</span>{icons && <span className="hg-region-contest-icons" role="img" aria-label={`当前对抗图标：${mine ? '我方' : '对方'}，调查${icons.investigation}，战斗${icons.combat}，势力${icons.influence}`}>◈ <b>{icons.investigation}</b><i>·</i>⚔ <b>{icons.combat}</b><i>·</i>⚑ <b>{icons.influence}</b></span>}<span>势力标志 <b>{region.influence[team] || 0}</b></span></div>
      <div className="hg-region-characters" aria-label={`${region.name}${mine ? '我方' : '对方'}角色`}>{characters.map(renderPiece)}
        {midnight&&characters.length>=3&&<button type="button" className="midnight-spread" aria-label={`展开${region.name}${mine?'我方':'对方'}${characters.length}张角色牌`}
          onClick={()=>zoom!(region.index)}>{characters.length} 张 <span aria-hidden="true">⛶</span></button>}
        {!characters.length && <span className="hg-region-vacant">无人驻守</span>}</div>
    </div>;
  };
  // The region whose contest is being compared right now, and stack effects heading here, are marked on the tile itself.
  const step = /^region:(\d+):([^:]+)/.exec(view.step || '');
  const confronting = step && Number(step[1]) === region.index ? CONTEST_NAMES[step[2]] || '对抗' : undefined;
  const incoming = view.stack.filter(effect => effect.region === region.index);
  const bonus = drag && definitions.get(drag.card.cardId || '');
  const hoverBonus = drag?.drop?.region === region.index && drag.drop.kind === 'deploy'
    ? bonus?.icons?.permanent ?? bonus?.permanentIcons ?? drag.card.icons : undefined;
  const leader = regionLeader(region, yourTeam);
  return <article data-leader={leader} data-dropping={drag?.drop?.region === region.index} id={`hg-region-${region.index}`} aria-label={regionLabel(region.index, view.regions)} style={{ '--order': region.index, '--region-art': `url("${cardScanUrl(region.cardId)}")` } as CSSProperties} data-confronting={confronting} data-incoming={incoming.length || undefined} data-region-targeted={targeted} data-region-available={available} className={`hg-region ${selected ? 'hg-selected-region' : ''} ${targeted ? 'hg-targeted' : ''} ${available ? 'hg-region-available' : ''}`}>
    {drag && <DropZones drag={drag} index={region.index} />}
    {(confronting || incoming.length > 0) && <div className="hg-region-flags">{confronting && <span className="hg-confront-badge">对抗中 · {confronting}</span>}{incoming.map(effect => <span key={effect.id} className="hg-incoming-badge" data-mine={view.players.find(player => player.id === effect.controller)?.team === view.players.find(player => player.id === view.you)?.team || undefined}>待响应 · {effect.label}</span>)}</div>}
    <button type="button" className="hg-region-center" onPointerMove={zoom ? undefined : lookAround} data-region-index={region.index} onClick={onRegion} aria-pressed={selected} aria-label={`查看地区${region.index + 1} ${region.name}`}>
      {!zoom && <><ArchiveArtwork key={region.cardId} card={{ instanceId: region.id, cardId: region.cardId, name: region.name, kind: 'region', owner: view.you, controller: view.you, exhausted: false, faceDown: false }} />
      <CityAir name={region.name} awakened={regionAwake(region, view, drag)}
        model={world ? { kind: confronting || (incoming.length ? '响应' : drag?.drop?.region === region.index ? '派遣' : selected ? '聚焦' : undefined), leader, still } : undefined} />
      {confronting && <Sigil key={confronting} kind={confronting}/>}
      {!confronting && incoming.length>0 && <Sigil key={incoming.at(-1)!.id} kind="响应"/>}
      {leader && !drag && <span className="city-lead" key={leader}>{leader === 'mine' ? '我方领先' : '对方领先'}</span>}
      <span className="hg-region-number">{String(region.index + 1).padStart(2, '0')}</span><span className="hg-region-title"><small className={region.destroyed || region.skipConfrontation ? 'hg-region-skip' : undefined}>{region.destroyed ? '已毁灭 · 计分减少1' : region.skipConfrontation ? '本回合略过对抗比较' : '地区'}</small><strong>{region.name}</strong></span><span className="hg-region-value"><b>{region.points}</b><small>分</small></span>
      <span className="hg-region-threshold">控制阈值 <b>{region.threshold}</b>{available && <em>合法落点</em>}</span></>}
    </button>
    {zoom && <CityPlate task={midnight&&definitions.get(region.cardId)?.additionalKinds?.includes('task')} targeted={targeted} select={onRegion} region={region} team={yourTeam} zoom={zoom} bonus={hoverBonus}/>}
    {!!view.attachments?.some(item => item.hostId === region.id) && <div className="hg-region-attachments" aria-label={`${region.name}的地区附属`}>{view.attachments.filter(item => item.hostId === region.id).map(item => <button type="button" key={item.instanceId} className="hg-mounted-object" data-attachment-instance={item.instanceId} data-attachment-host={region.id} data-card-actionable={candidateHints.has(item.instanceId)} data-card-targeted={targetIds.has(item.instanceId)} data-stack-role={stackRoles?.get(item.instanceId)} aria-pressed={selectedIds.has(item.instanceId)} onClick={() => onCard(item.instanceId)} onMouseEnter={() => onPreview(item.instanceId)} onMouseLeave={() => onPreview(null)} aria-label={`查看地区附属${visibleCard(item, view.you).name}`} aria-description={mountedDescription(item)} data-control-differs={item.controller !== item.owner || undefined}>{mountedSeat(item)}{visibleCard(item, view.you).name}{mountedTag(item)}{candidateHints.get(item.instanceId) && <small className="hg-mounted-action-hint">◇ {candidateHints.get(item.instanceId)}</small>}</button>)}</div>}
    {independent.length > 0 && <div className="hg-region-side"><div className="hg-region-side-label">独立遭遇</div><div className="hg-region-characters">{independent.map(renderPiece)}</div></div>}
    {renderSide(1 - yourTeam)}
    <RegionScore region={region} yourTeam={yourTeam} bonus={hoverBonus} />
    {renderSide(yourTeam)}
  </article>;
}
