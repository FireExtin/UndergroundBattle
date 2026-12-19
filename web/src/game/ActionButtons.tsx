import { VariableActionButton } from './VariableActionButton';
import { seatLabel } from './PassHistory';
import { isEmblem } from './SeatResources';
import { regionLabel } from './phaseLabel';
import type { ObjectActionGroup } from './objectActions';
import type { Action, CardDefinition, LegalAction, Region } from './types';

export function actionLabel(action: LegalAction, regions: Region[]) {
  if (action.region === undefined) return seatLabel(action.label);
  const destination = regionLabel(action.region, regions);
  const arrow = action.label.lastIndexOf('→');
  return arrow < 0 ? `${action.label} · ${destination}` : `${action.label.slice(0, arrow + 1)} ${destination}`;
}
/** Display-only split of a grouped label's cost clause; accessible names and payloads keep the full label. */
function costParts(label: string): [string, string | undefined] {
  const at = label.indexOf('（费用：');
  return at < 0 ? [label, undefined] : [label.slice(0, at).trim(), label.slice(at + 1).replace(/）$/, '')];
}
export function costsOf(action: LegalAction, source?: CardDefinition) {
  return source?.abilities?.find(a => a.key === action.abilityId && !a.triggered)?.costs ?? [];
}
export function costHint(action: LegalAction, source?: CardDefinition) {
  const costs = costsOf(action, source);
  const fees = costs.flatMap(cost => cost && typeof cost === 'object' && 'Assets' in cost ? [String(cost.Assets) + ' 费'] : []);
  return [...fees, costs.includes('ExhaustSource') && '横置此牌', costs.includes('SacrificeSource') && '牺牲此牌',
    costs.includes('DiscardSelectedHandCard') && '弃一张手牌'].filter(Boolean).join(' · ');
}
function ActionCaption({ label, payment, source }: { label: string; payment: string; source?: CardDefinition }) {
  // The nearby header already names the source. Keep all other engine text intact.
  let text = source && label.startsWith(source.name + '：') ? label.slice(source.name.length + 1) : label;
  if (isEmblem(source?.subtypes)) {
    text = text.replace(/^快速行动\d*[、，]横置：/, '').replace(/^快速行动：/, '').replace(/^付1并横置、牺牲徽记，/, '');
  } else if (payment.includes('横置此牌')) text = text.replace(/^((?:快速|标准)行动)、横置：/, '$1：');
  return <><span>{text}</span>{payment && <b className="bar-cost">{payment}</b>}</>;
}
export function ActionButtons({ actions, busy, onAction, regions = [], onRegionPreview, confirm = false, unavailable, source }: { source?: CardDefinition; actions: LegalAction[]; busy: boolean; onAction: (action: Action) => void; regions?: Region[]; onRegionPreview?: (region: number | null) => void; confirm?: boolean; unavailable?: (action: Action) => boolean }) {
  return <div className="hg-actions">{actions.map(action => action.amountRange ? <VariableActionButton key={action.id} action={action} label={`${confirm ? '确认 · ' : ''}${actionLabel(action, regions)}`} disabled={busy || unavailable?.(action)} onAction={onAction} /> : <button type="button" key={action.id} data-action-id={action.id} data-action-kind={action.kind} data-action-region={action.region} aria-controls={action.region === undefined ? undefined : `hg-region-${action.region}`} className={`hg-button ${['start', 'restart', 'ready'].includes(action.kind) ? 'hg-button-primary' : action.kind === 'pass' ? 'hg-button-quiet' : 'hg-button-action'}${confirm ? ' hg-button-confirm' : ''}`} disabled={busy || unavailable?.(action)} onClick={() => onAction(action)} title={unavailable?.(action) ? '目标当前未显示，请等待牌桌更新。' : action.description}
    onMouseEnter={() => onRegionPreview?.(action.region ?? null)} onMouseLeave={() => onRegionPreview?.(null)} onFocus={() => onRegionPreview?.(action.region ?? null)} onBlur={() => onRegionPreview?.(null)} onPointerDown={() => onRegionPreview?.(action.region ?? null)}>
    <ActionCaption label={(confirm ? '确认 · ' : '') + actionLabel(action, regions)} payment={costHint(action, source)} source={source}/>{action.description && <small>{action.description}</small>}
  </button>)}</div>;
}

export function ObjectActionButtons({ groups, busy, onSelect, onAction, regions, unavailable, source }: {
  source?: CardDefinition;
  groups: ObjectActionGroup[]; busy: boolean; onSelect: (group: ObjectActionGroup) => void;
  onAction: (action: Action) => void; regions: Region[]; unavailable: (action: Action) => boolean;
}) {
  return <div className="hg-object-actions">{groups.map(group => {
    const destination = group.actions.some(action => action.cardId && (action.targetId
      || regions.some(region => region.index === action.region)));
    const [action] = group.actions;
    const { description } = action;
    const attach = action.abilityId === 'attach' && isEmblem(source?.subtypes);
    const sacrifice = costsOf(action, source).includes('SacrificeSource');
    const label = attach ? '打到秘社' : group.label;
    const [name, cost] = costParts(label);
    const payment = costHint(action, source);
    return destination || sacrifice ? <button key={group.key} type="button" className="hg-button hg-button-action" aria-label={[label, description, payment].filter(Boolean).join(' · ')} data-object-action={group.key} disabled={busy} onClick={() => onSelect(group)}>
      <ActionCaption label={name} payment={payment} source={source}/>{cost && <span className="hg-action-cost">{cost}</span>}{description && <small>{description}</small>}<small>{sacrifice && !destination ? '确认后牺牲' : attach ? '确认秘社' : action.targetId ? '点选高亮目标 → 确认' : '点选高亮地区 → 确认'}</small>
    </button> : <ActionButtons key={group.key} actions={group.actions} source={source} busy={busy} onAction={onAction} regions={regions} unavailable={unavailable} />;
  })}</div>;
}
