import { useRef, useState } from 'react';
import { CardContent, visibleCard } from './CardTile';
import { cardScanUrl } from './cardScans';
import type { Card, CardDefinition } from './types';
import { useDialogFocus } from './useDialogFocus';

function RuntimeBadges({ card, definition, first }: { card: Card; definition?: CardDefinition; first?: boolean }) {
  const signed = (n: number) => n > 0 ? `+${n}` : String(n);
  const defense = typeof card.defense === 'number' && typeof definition?.defense === 'number' ? card.defense - definition.defense : 0;
  const fixed = definition?.icons?.permanent ?? definition?.permanentIcons;
  const temp = definition?.icons?.temporary ?? definition?.temporaryIcons;
  const changes = card.region !== undefined && !card.exhausted && !card.faceDown && fixed && card.icons
    ? (['investigation', 'combat', 'influence'] as const).map((key, i) => {
        const delta = card.icons![key] - fixed[key] - (first ? temp?.[key] || 0 : card.convertedTemporaryIcons?.[key] || 0);
        return delta ? `${signed(delta)} ${['调查', '攻', '势力'][i]}` : '';
      }) : [];
  const counters = [
    [card.damage, '伤害'], [card.wounds, '创伤'], [card.shield, '护盾'], [card.timeMarkers, '时间'],
    [card.lockMarkers, '锁定'], [card.chargeMarkers, '充能'], [card.meditationMarkers, '冥想'],
    [card.permanentCombatMarkers, '战斗标志'], [card.permanentInvestigationMarkers, '调查标志'],
    [card.permanentDefenseMarkers, '防御标志'],
  ].flatMap(([n, label]) => n ? [`${label} ${n}`] : []);
  const traits = [
    card.currentLeader && '领袖', card.currentRenown && '声望', card.currentCombatGlory && '威名',
    card.currentMobility && '机动', card.currentBarrier && '屏障', card.currentPublic && '公开',
    card.currentRetreat && '撤回', card.currentDamagePrevention && '防止伤害',
    card.currentSpiritProtection && '灵体防伤', card.currentEnemySpellProtection && '免敌方事务',
    typeof card.currentKill === 'number' && `杀伤 ${card.currentKill}`,
    typeof card.currentWound === 'number' && `创伤能力 ${card.currentWound}`,
    typeof card.currentGuard === 'number' && `护卫 ${card.currentGuard}`,
    ...card.currentSubtypes?.filter(type => !definition?.subtypes?.includes(type)) ?? [],
  ];
  const printedCost = card.cost ?? definition?.cost;
  const badges = [
    card.exhausted && '已横置', card.faceDown && '暗藏', card.kind === 'sealed' && '已封印',
    !card.faceDown && defense !== 0 && `${signed(defense)} 防`,
    typeof printedCost === 'number' && typeof card.effectiveCost === 'number' && printedCost !== card.effectiveCost && `费用 ${card.effectiveCost}`,
    ...card.usedOncePerGame?.map(key => `${definition?.abilities?.find(ability => ability.key === key)?.label || '每局一次能力'} · 本局已使用`) ?? [],
    ...changes, ...counters, ...(!card.faceDown ? traits : []),
  ].filter(Boolean);
  return badges.length > 0 && <ul className="hg-reading-badges" aria-label="卡牌当前状态">{[...new Set(badges)].map(badge => <li key={String(badge)}>{badge}</li>)}</ul>;
}

export function ReadModal({ card, definition, viewerId, onClose, context, first, active = true }: { card: Card; definition?: CardDefinition; viewerId: string; onClose: () => void; context?: string; first?: boolean; active?: boolean }) {
  const modal = useRef<HTMLElement>(null);
  useDialogFocus(modal, active, onClose);
  const safe = visibleCard(card, viewerId);
  const scan = cardScanUrl(safe.cardId);
  const [showScan, setShowScan] = useState(true);
  return <div className="hg-modal-backdrop" onClick={onClose}><section ref={modal} tabIndex={-1} className="hg-modal hg-reading" data-reading-card={safe.instanceId} role="dialog" aria-modal="true" aria-label={`放大阅读${safe.name}`} onClick={event => event.stopPropagation()}>
    <button className="hg-close" onClick={onClose} aria-label="关闭放大阅读">×</button><span className="hg-eyebrow">卡牌档案 · 放大阅读</span>
    {context && <p className="hg-attachment-context">{context}</p>}
    {safe.kind === 'sealed' && <p className="hg-attachment-context">此牌已封印，当前视为空白且在场外。原始牌面仅供阅读，不提供当前能力或数值。</p>}
    {scan && <div className="hg-reading-tabs" role="group" aria-label="阅读内容"><button type="button" className="hg-button hg-button-quiet" aria-pressed={!showScan} onClick={() => setShowScan(false)}>当前状态与文字</button><button type="button" className="hg-button hg-button-quiet" aria-pressed={showScan} onClick={() => setShowScan(true)}>原始牌面</button></div>}
    {showScan && scan && <RuntimeBadges card={safe} definition={definition} first={first} />}
    {showScan && scan ? <div className="hg-source-reading"><h2>{safe.name} <small>{safe.cardId}</small></h2><a href={scan} target="_blank" rel="noreferrer" aria-label={`打开${safe.name}原始牌面全图`}><img src={scan} alt={`${safe.name}原始牌面`} /></a></div> : <><div className="hg-reading-card"><CardContent card={safe} definition={safe.cardId ? definition : undefined} /></div>{safe.kind !== 'society' && safe.kind !== 'sealed' && safe.kind !== 'asset' && <p>◈ 调查 · ⚔ 战斗 · ⚑ 势力。{safe.convertedTemporaryIcons && !safe.faceDown ? '本地区具现化将标示的临时图标转为永久，不受先手限制。' : '白底图标仅在操控者团队持先手时生效。'}</p>}</>}
  </section></div>;
}
