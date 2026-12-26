import type { Card, CardDefinition, Icons, Player } from './types';
import './attachments.css';
import { AstralLabel } from './AstralBoard';
import { ArchiveArtwork, useArchivePresentation } from './ArchivePresentation';

/** Match the server's concealed projection: only its current controller sees print. */
export function visibleCard(card: Card, viewerId: string): Card {
  if (card.kind === 'asset') {
    const { instanceId, owner, controller, kind, exhausted, faceDown, cardId, name, text, color, magic } = card;
    const asset = { instanceId, owner, controller, kind, exhausted, faceDown };
    return faceDown ? { ...asset, name: '暗藏者' } : { ...asset, cardId, name, text, color, magic };
  }
  if (card.kind === 'sealed') return { ...card, permanentInvestigationMarkers: undefined, costAppearance: undefined, chargeMarkers: undefined, meditationMarkers: undefined, currentLeader: undefined, chosenNumber: undefined, namedCharacter: undefined, chosenSubtype: undefined, currentWound: undefined, permanentDefenseMarkers: undefined, currentEnemySpellProtection: undefined };
  if (card.faceDown) card = { ...card, currentLeader: undefined, chosenNumber: undefined, namedCharacter: undefined, chosenSubtype: undefined, currentWound: undefined, permanentDefenseMarkers: undefined, currentEnemySpellProtection: undefined };
  if (!card.faceDown || card.controller === viewerId) {
    return card.faceDown && (card.convertedTemporaryIcons || card.currentKill !== undefined || card.currentWound !== undefined || card.currentRetreat !== undefined || card.currentDomains !== undefined || card.currentMobility !== undefined || card.currentMobilitySource !== undefined || card.currentPublic !== undefined || card.permanentCombatMarkers !== undefined || card.permanentInvestigationMarkers !== undefined) ? { ...card, convertedTemporaryIcons: undefined, currentKill: undefined, currentWound: undefined, currentRetreat: undefined, currentDomains: undefined, currentMobility: undefined, currentMobilitySource: undefined, currentPublic: undefined, permanentCombatMarkers: undefined, permanentInvestigationMarkers: undefined } : card;
  }
  return { ...card, cardId: undefined, name: '暗藏者', kind: 'hidden', cost: undefined, costAppearance: undefined, effectiveCost: undefined,
    text: undefined, icons: undefined, convertedTemporaryIcons: undefined, currentKill: undefined, currentWound: undefined, currentRetreat: undefined, defense: undefined, damage: undefined, shield: undefined,
    wounds: undefined, timeMarkers: undefined, color: undefined, magic: undefined, currentDomains: undefined, currentSubtypes: undefined, currentRenown: undefined, currentLeader: undefined, currentCombatGlory: undefined, currentMobility: undefined, currentMobilitySource: undefined, currentBarrier: undefined, currentDamagePrevention: undefined, currentSpiritProtection: undefined, currentPrintedDefense: undefined, currentPublic: undefined, permanentCombatMarkers: undefined, permanentInvestigationMarkers: undefined };
}

/** Display-only short form of a server instance ID; never used to match, merge or infer objects. */
export function instanceTag(instanceId: string, digits = 6) {
  return instanceId.length <= digits + 2 ? instanceId : `…${instanceId.slice(-digits)}`;
}

/**
 * Display-only tags for presented objects sharing a public name. Face-down objects always group as
 * 暗藏者, so concealed print never affects a tag. Suffixes widen until every distinct instance differs.
 */
export function sameNameTags(cards: Card[]) {
  const groups = new Map<string, Set<string>>();
  for (const card of cards) {
    const label = card.faceDown ? '暗藏者' : card.name;
    groups.set(label, (groups.get(label) || new Set<string>()).add(card.instanceId));
  }
  const tags = new Map<string, string>();
  for (const group of groups.values()) {
    if (group.size < 2) continue;
    const ids = [...group];
    const longest = Math.max(...ids.map(id => id.length));
    let digits = 6;
    while (digits < longest && new Set(ids.map(id => instanceTag(id, digits))).size < ids.length) digits += 1;
    for (const id of ids) tags.set(id, instanceTag(id, digits));
  }
  return tags;
}

const emptyIcons: Icons = { investigation: 0, combat: 0, influence: 0 };
// Hegemony printed P11: these are the generic hidden entity's icons,
// not the concealed card's printed identity or a client-side modifier result.
const hiddenIcons: Icons = { investigation: 0, combat: 0, influence: 1 };
const hiddenRule = '暗藏者 · 基础势力 1 · 不受任何伤害';
export function IconStrip({ icons, temporary = false, label }: { icons?: Icons; temporary?: boolean; label?: string }) {
  const values = icons || emptyIcons;
  return <span className={`hg-icons ${temporary ? 'hg-icons-temporary' : ''}`} aria-label={`${label || (temporary ? '先手图标' : '图标')}：调查${values.investigation}，战斗${values.combat}，势力${values.influence}`}>
    <span title="调查">◈ <b>{values.investigation}</b></span>
    <span title="战斗">⚔ <b>{values.combat}</b></span>
    <span title="势力">⚑ <b>{values.influence}</b></span>
  </span>;
}

export function CardContent({ card: source, definition: sourceDefinition, compact = false, viewerId, attachmentCount = 0, actionHint }: { card: Card; definition?: CardDefinition; compact?: boolean; viewerId?: string; attachmentCount?: number; actionHint?: string }) {
  const archive = useArchivePresentation();
  const projected = viewerId ? visibleCard(source, viewerId) : source;
  // Explicit reading still uses controller authorization; compact backs stay public.
  const card = archive && compact && projected.faceDown && projected.kind !== 'asset'
    ? { ...projected, cardId: undefined, name: '暗藏者', kind: 'hidden' } : projected;
  const asset = card.kind === 'asset';
  const print = card.cardId ? sourceDefinition : undefined;
  const definition = asset ? undefined : print;
  if (card.kind === 'sealed') return <>
    <span className="hg-card-top"><span className="hg-card-kind">已封印 · 场外空白牌</span></span>
    <strong className="hg-card-name">{card.name}</strong>
    {!compact && archive && <ArchiveArtwork key={card.instanceId} card={card} />}
    <span className="hg-card-text">{card.text}。封印牌没有卡牌能力、图标或防御，不能成为效果目标。</span>
  </>;
  const hidden = !card.cardId && card.faceDown;
  const region = card.kind === 'region';
  const attachment = card.kind === 'attachment';
  const society = card.kind === 'society';
  const dualCharacter = definition?.kind === 'character' && !!definition.additionalKinds?.includes('attachment');
  const transformedAttachment = attachment && definition?.kind === 'character' && !dualCharacter;
  const character = card.kind === 'character' || card.kind === 'encounter' || (attachment && dualCharacter);
  const subtitle = definition && typeof definition.subtitle === 'string' ? definition.subtitle : undefined;
  const startingHand = society && definition && 'startingHand' in definition && typeof definition.startingHand === 'number' && Number.isSafeInteger(definition.startingHand) && definition.startingHand >= 0 ? definition.startingHand : undefined;
  const concealedCompact = compact && card.kind === 'hidden';
  const printedCost = card.cost ?? definition?.cost ?? 0;
  const dashCost = card.costAppearance === 'dash' || definition?.costAppearance === 'dash';
  const absentCost = card.costAppearance === 'absent' || definition?.costAppearance === 'absent';
  const actualCost = card.effectiveCost ?? printedCost;
  const adjustedCost = !dashCost && !absentCost && card.effectiveCost !== undefined && actualCost !== printedCost;
  const printedIcons = transformedAttachment ? undefined : definition?.icons?.permanent || definition?.permanentIcons;
  const permanent = printedIcons || card.icons;
  const temporary = transformedAttachment ? undefined : definition?.icons?.temporary || definition?.temporaryIcons;
  const hasTemporary = temporary && Object.values(temporary).some(n => n > 0);
  const effectiveStats = !compact && !card.faceDown && character && card.region !== undefined;
  const defense = transformedAttachment ? card.defense : card.defense ?? definition?.defense;
  const type = hidden ? '身份未公开' : card.kind === 'encounter' ? '遭遇角色' : asset ? '资产' : dualCharacter ? `角色／附属 · ${definition?.subtypes?.join(' · ') || ''}` : card.currentSubtypes ? `角色 · ${card.currentSubtypes.join(' · ')}` : attachment ? `附属${definition?.subtypes?.length ? ` · ${definition.subtypes.join(' · ')}` : ''}` : definition?.type || definition?.subtypes?.join(' · ') || ({ character: '角色', event: '事件', spell: '咒术', region: '地区', asset: '资产', society: '秘社', hidden: '暗藏角色' }[card.kind] || '卡牌');
  return <>
    <span className="hg-card-top"><span className="hg-card-kind">{type}</span>{!hidden && !asset && !region && !society && <span className={`hg-cost${adjustedCost ? ' hg-cost-adjusted' : ''}`} title={absentCost ? '无印刷费用；触手仅在数值比较时按0计算，不能普通付费现身' : dashCost ? '印刷费用为横杠；比较费用时按0计算' : adjustedCost ? `当前费用 ${actualCost} · 印刷费用 ${printedCost}` : '费用'} aria-label={absentCost ? '无印刷费用' : dashCost ? '印刷费用 —' : adjustedCost ? `当前费用 ${actualCost}，印刷费用 ${printedCost}` : `费用 ${actualCost}`}>{absentCost ? '无' : dashCost ? '—' : actualCost}</span>}</span>
    <strong className={`hg-card-name${!hidden && card.name.length > 6 ? ' hg-card-name-long' : ''}`}>{hidden ? '暗藏者' : card.name}</strong>
    {!compact && subtitle && <span className="hg-card-subtitle">{subtitle}</span>}
    {!compact && startingHand !== undefined && <span className="hg-society-hand">起手 {startingHand} 张</span>}
    {!compact && !hidden && !asset && !region && !society && adjustedCost && <span className="hg-cost-explanation">当前费用 {actualCost} · 印刷费用 {printedCost}</span>}
    {archive ? <ArchiveArtwork key={`${card.instanceId}:${card.cardId}:${card.faceDown}`} card={card} actionHint={actionHint} /> : !compact && <span className="hg-card-art" aria-hidden="true"><span>{hidden ? '？' : card.kind === 'event' ? '✧' : card.kind === 'region' ? '⌖' : '◈'}</span><i /></span>}
    {!card.faceDown && !asset && card.chosenNumber !== undefined && <span className="hg-charge-marker" aria-label={`禁令费用 ${card.chosenNumber}`}>禁令 {card.chosenNumber}</span>}
    {!society && !asset && !!card.meditationMarkers && <span className="hg-charge-marker" aria-label={`冥想标志 ${card.meditationMarkers}`}>冥想 {card.meditationMarkers}</span>}
    {card.teamInfluence?.map((n, team) => n > 0 && <span key={team} className="hg-charge-marker">队伍 {team + 1} 势力 {n}</span>)}
    {!society && !asset && !!card.chargeMarkers && <span className="hg-charge-marker" aria-label={`充能标志 ${card.chargeMarkers}`}>充能 {card.chargeMarkers}</span>}
    {card.region !== undefined && !!card.lockMarkers && <span className="hg-lock-marker" aria-label={`锁定标志 ${card.lockMarkers}`}>锁定 {card.lockMarkers}</span>}
    {hidden ? !asset && <><IconStrip icons={hiddenIcons} /><span className="hg-card-text">{hiddenRule}。{card.exhausted ? '已横置，不参与对抗。' : '在地区内且未横置时参与势力对抗。'}</span></> : <>
      {!society && <span className="hg-card-affiliation">{region ? `赢得 ${definition?.points ?? '—'} 分 · 控制阈值 ${definition?.threshold ?? '—'}` : asset ? `${card.color || '无派系'}${card.magic ? ` · ${card.magic}` : ''}` : <>{definition?.loyaltyText || (definition?.loyalty?.length ? `忠诚 ${definition.loyalty.join(' / ')}` : '无忠诚要求')}{(card.magic || definition?.magic) && ` · ${card.magic || definition?.magic}`}</>}</span>}
      {effectiveStats && !!card.currentDomains?.length && <span className="hg-card-stat-row" role="group" aria-label="领域对照"><small>当前领域</small>{card.currentDomains.map(domain => <span key={domain.magic}>{domain.magic} ×{domain.count}</span>)}<small>印刷领域：{(card.magic ?? definition?.magic) || '无'}</small></span>}
      {!asset && !region && (!attachment || definition?.id === 'JZ46') && !society && (effectiveStats && card.icons ? <>
        <span className="hg-card-stat-row"><small>当前有效</small><IconStrip icons={card.icons} label="当前有效图标" /></span>
        {printedIcons && <span className="hg-card-stat-row"><small>印刷图标</small><IconStrip icons={printedIcons} label="印刷图标" /></span>}
      </> : <IconStrip icons={concealedCompact ? hiddenIcons : compact ? card.icons || permanent : permanent} />)}
      {!compact && !society && hasTemporary && <span className="hg-temporary-label">{card.convertedTemporaryIcons ? '印刷临时' : '先手'} <IconStrip icons={temporary} temporary label={card.convertedTemporaryIcons ? '印刷临时图标' : undefined} /></span>}
      {!compact && !card.faceDown && card.convertedTemporaryIcons && <span className="hg-card-stat-row"><small>具现化：临时转永久</small><IconStrip icons={card.convertedTemporaryIcons} label="本地区临时转永久图标" /></span>}
      {!compact && <span className="hg-card-text">{asset ? '未横置时可提供 1 费用，并提供所示派系与魔法忠诚。' : card.text || definition?.text || '此牌没有额外能力。'}</span>}
      {!compact && asset && (card.text || print?.text) && <span className="hg-card-text hg-asset-origin-text">原牌文字：{card.text || print?.text}</span>}
      <span className="hg-card-footer">
        {!card.faceDown && card.region !== undefined && typeof card.currentKill === 'number' && <span>本回合杀伤 {card.currentKill}</span>}
        {!card.faceDown && !asset && card.region !== undefined && typeof card.currentWound === 'number' && <span>创伤 {card.currentWound}</span>}
        {!card.faceDown && card.region !== undefined && card.currentRetreat && <span>{card.cardId === 'CQ24' ? '隐秘撤回' : '本回合撤回'}</span>}
        {!card.faceDown && card.region !== undefined && typeof card.currentSpiritProtection === 'boolean' && <span title="灵体按本地区双方领域数量比较防止伤害">灵体：当前{card.currentSpiritProtection ? '防止伤害' : '不防止伤害'}</span>}
        {!card.faceDown && card.region !== undefined && card.currentDamagePrevention && <span>本回合防止伤害</span>}
        {!card.faceDown && card.region !== undefined && typeof card.currentPrintedDefense === 'number' && <span>本回合印刷防御 {card.currentPrintedDefense}</span>}
        {!card.faceDown && card.region !== undefined && card.currentLeader && <span>领袖</span>}
        {!card.faceDown && card.region !== undefined && card.currentRenown && <span>声望</span>}
        {!card.faceDown && card.region !== undefined && card.currentCombatGlory && <span>威名</span>}
        {!card.faceDown && character && card.region !== undefined && card.currentMobility && <span title={card.currentMobilitySource ? `幽冥骑士 ${instanceTag(card.currentMobilitySource)} 与鲜血附属持续授予` : '对抗阶段开始时可发动机动'}>机动{card.currentMobilitySource ? ' · 幽冥骑士授予' : ''}</span>}
        {!card.faceDown && !asset && (card.region !== undefined || attachment) && card.currentBarrier && <span>屏障</span>}
        {!card.faceDown && character && card.region !== undefined && card.currentPublic && <span>公开</span>}
        {!card.faceDown && character && card.region !== undefined && !!card.permanentInvestigationMarkers && <span>永久调查图标标志 {card.permanentInvestigationMarkers}</span>}
        {!card.faceDown && character && card.region !== undefined && !!card.permanentCombatMarkers && <span>永久战斗图标标志 {card.permanentCombatMarkers}</span>}
        {!card.faceDown && !asset && card.namedCharacter && <span>通缉：{card.namedCharacter}</span>}
        {!card.faceDown && !asset && card.chosenSubtype && <span>选择类别：{card.chosenSubtype}</span>}
        {!card.faceDown && !asset && card.region !== undefined && card.currentEnemySpellProtection && <span>不能成为敌方事务目标</span>}
        {!card.faceDown && character && card.region !== undefined && !!card.permanentDefenseMarkers && <span>永久防御标志 {card.permanentDefenseMarkers}</span>}
        {society && card.usedOncePerGame?.map(key => <span key={key}>
          {definition?.abilities?.find(ability => ability.key === key)?.label || '每局一次能力'} · 本局已使用
        </span>)}
        {!society && !concealedCompact && typeof defense === 'number' && <span>{effectiveStats && typeof card.defense === 'number' && typeof definition?.defense === 'number' ? `当前防御 ${card.defense} · ${typeof card.currentPrintedDefense === 'number' ? '原始印刷防御' : '印刷防御'} ${definition.defense}` : `防御 ${defense}`}</span>}
        {attachmentCount > 0 && <span className="hg-card-attachment-count" title="点选宿主后可查看附属" aria-label={`附属 ${attachmentCount} 张`}>附属 {attachmentCount}</span>}
        {!society && !concealedCompact && !!card.damage && <span className="hg-hurt hg-damage-marker">伤害 {card.damage}</span>}
        {!society && !concealedCompact && !!card.wounds && <span className="hg-hurt hg-wound-marker">创伤 {card.wounds}</span>}
        {!society && !concealedCompact && !!card.shield && <span className="hg-shield-marker">护盾 {card.shield}</span>}
        {!society && !asset && !card.faceDown && !!card.timeMarkers && <span className="hg-time-marker">时间 {card.timeMarkers}</span>}
        {card.exhausted && <span className="hg-exhausted-label">已横置</span>}
        {card.faceDown && <span>{hiddenRule}{card.exhausted ? ' · 横置不参与对抗' : ''}</span>}
      </span>
    </>}
  </>;
}

// Stack-role target glow cues inspired by UnderWorldPro (CardGlow.Cues.cs).
export function CardTile({ astral, fan, card: source, definition: sourceDefinition, selected, onSelect, onRead, compact = false, viewerId, owner, controller, sameNameTag, actionable = false, actionHint, targeted = false, stackRole, onPreview, onPreviewEnd, attachmentCount = 0, blockedReason }: {
  astral?: boolean | 'midnight'; fan?: number; card: Card; definition?: CardDefinition; selected?: boolean; onSelect?: () => void; onRead?: () => void; compact?: boolean;
  viewerId?: string; owner?: Player; controller?: Player; sameNameTag?: string; actionable?: boolean; targeted?: boolean; stackRole?: 'threat' | 'ally'; onPreview?: () => void; onPreviewEnd?: () => void;
  attachmentCount?: number; actionHint?: string; blockedReason?: string;
}) {
  const archive = useArchivePresentation();
  const card = viewerId ? visibleCard(source, viewerId) : source;
  const definition = card.cardId ? sourceDefinition : undefined;
  const color = archive && compact && card.faceDown ? '' : card.color || definition?.color || '';
  const palette = color.includes('黄') ? 'gold' : color.includes('红') ? 'red' : color.includes('蓝') ? 'blue' : color.includes('绿') ? 'green' : color.includes('紫') ? 'violet' : 'neutral';
  // Owner and controller are public projection fields; the chip names both whenever they differ.
  const otherController = owner && controller && controller.id !== owner.id ? controller : undefined;
  const you = (player: Player) => player.id === viewerId ? '（你）' : '';
  const defense = card.defense ?? definition?.defense;
  const showDefense = astral && card.kind !== 'asset' && !card.faceDown && (fan === undefined || (astral === 'midnight' && card.kind === 'character'));
  const health = showDefense && defense != null ? defense - (card.damage ?? 0) : undefined;
  const remaining = astral === 'midnight' && health !== undefined ? Math.max(0, health) : health;
  const price = card.cost ?? definition?.cost;
  const description = [
    fan !== undefined && !(card.costAppearance ?? definition?.costAppearance) && price !== undefined && card.effectiveCost !== undefined && card.effectiveCost !== price &&
      '正面费用由 ' + price + ' 调整为 ' + card.effectiveCost,
    astral === 'midnight' && remaining !== undefined && `剩余防御 ${remaining}，已受伤害 ${card.damage ?? 0}`,
    owner && `${owner.name}${you(owner)} 拥有${otherController ? `，${otherController.name}${you(otherController)} 操控` : ''}`,
    sameNameTag && `同名对象 #${sameNameTag}`,
    targeted && '合法目标，可点击选择，然后确认行动。',
    stackRole === 'threat' && '正被对方堆叠效果指定为目标。',
    stackRole === 'ally' && '正被我方堆叠效果指定为目标。',
    actionHint && `${actionHint}；仍需确认目标、费用与后续选择。`,
  ].filter(Boolean).join('；');
  return <button type="button" style={fan === undefined ? undefined : { '--fan': fan, '--rise': fan * fan } as React.CSSProperties} data-card-instance={card.instanceId} data-card-owner={card.owner} data-card-controller={card.controller} data-control-differs={otherController ? true : undefined} data-card-actionable={actionable} data-card-blocked={blockedReason ? true : undefined} title={blockedReason} data-card-targeted={targeted} data-stack-role={stackRole} data-card-exhausted={card.exhausted} data-card-color={archive && !card.faceDown ? color.replace(/色$/, '') : undefined} data-card-face-down={archive ? card.faceDown : undefined} data-attachment-count={attachmentCount || undefined} className={`hg-card hg-card-${palette}${compact ? ' hg-card-compact' : ''}${selected ? ' hg-selected' : ''}${card.exhausted ? ' hg-exhausted' : ''}${actionable ? ' hg-card-actionable' : ''}${targeted ? ' hg-card-targeted' : ''}`} onClick={onSelect} onDoubleClick={onRead} onMouseEnter={onPreview} onMouseLeave={onPreviewEnd} onFocus={onPreview} onBlur={onPreviewEnd} aria-pressed={selected} aria-description={description || undefined} aria-label={`查看${card.name}${card.exhausted ? '，已横置' : ''}${attachmentCount ? `，附属 ${attachmentCount} 张` : ''}`}>
    {owner && <span className={`hg-card-owner hg-team-${owner.team}`}><span className="hg-piece-avatar" aria-hidden="true">{owner.seat + 1}</span><span>{owner.name}{owner.id === viewerId ? ' · 你' : ''}</span>{sameNameTag && <span className="hg-instance-tag">#{sameNameTag}</span>}<em>{actionable ? '可行动' : card.faceDown && card.controller === viewerId ? '查看自牌' : '浏览'}</em>
      {otherController && <span className={`hg-card-controller hg-team-${otherController.team}`}>操控 · {otherController.name}{otherController.id === viewerId ? ' · 你' : ''}</span>}</span>}
    {!owner && sameNameTag && <span className="hg-instance-tag">#{sameNameTag}</span>}
    {astral ? <AstralLabel remaining={remaining} card={card} definition={definition} hand={fan!==undefined} hint={actionHint}/> :
      <CardContent card={card} definition={definition} compact={compact} attachmentCount={attachmentCount} actionHint={actionHint} />}
  </button>;
}
