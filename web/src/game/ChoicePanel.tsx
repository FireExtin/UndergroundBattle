import { usePressToRead } from './PressToRead';
import { useImperativeHandle, useLayoutEffect, useRef, useState } from 'react';
import { NumericChoicePanel } from './NumericChoicePanel';
import type { ReactNode, Ref } from 'react';
import { CardContent, instanceTag, visibleCard } from './CardTile';
import { moveCardGridFocus } from './cardGridNavigation';
import { choiceDraftFingerprint, initialChoiceDraft, readChoiceDraft, saveChoiceDraft } from './choiceDraftStorage';
import type { ChoiceDraft, ChoiceDraftStore } from './choiceDraftStorage';
import { useChoiceActionFocus } from './useChoiceActionFocus';
import type { Action, Card, CardDefinition, Choice, LegalAction } from './types';
import './choice-readability.css';

// Opening mulligan curve hint inspired by Underworld 0.1.19.
export function mulliganSummary(options: Choice['options'], selectedIds: string[], definitions: Map<string, CardDefinition>) {
  const kept = options.filter(option => option.card && !selectedIds.includes(option.id)).map(option => option.card!);
  const characters = kept.filter(card => card.kind === 'character').length;
  const lowCost = kept.filter(card => {
    const def = card.cardId ? definitions.get(card.cardId) : undefined;
    const cost = card.effectiveCost ?? card.cost ?? def?.cost;
    return typeof cost === 'number' && cost <= 2;
  }).length;
  const emblems = kept.filter(card => {
    const def = card.cardId ? definitions.get(card.cardId) : undefined;
    return (card.currentSubtypes ?? def?.subtypes ?? []).includes('徽章');
  }).length;
  const stats = `保留 ${kept.length} 张（角色 ${characters} · ≤2费 ${lowCost}${emblems ? ` · 徽记 ${emblems}` : ''}）`;
  if (!kept.length) return { text: '已选全部手牌 · 将全部重抽', tone: 'neutral' as const };
  if (characters === 0) return { text: `${stats} · 暂无角色，建议换牌找低费角色`, tone: 'warn' as const };
  if (kept.length >= 3 && lowCost === 0) return { text: `${stats} · 费用偏高，可换掉高费牌找 1–2 费起手`, tone: 'warn' as const };
  if (emblems > 0) return { text: `${stats} · 含徽记起手，可优先保留配同阵营牌`, tone: 'good' as const };
  return { text: `${stats} · 起手曲线均衡`, tone: 'good' as const };
}

export function buildChoiceAction(base: LegalAction, choice: Choice, selected: string[], top: string[], bottom: string[], allocations: Record<string, number>): Action {
  if (choice.kind === 'damage') return { ...base, choiceId: choice.id, allocations };
  if (choice.kind === 'order' || choice.kind === 'investigation') return { ...base, choiceId: choice.id, top, bottom };
  return { ...base, choiceId: choice.id, selected };
}
function move(ids: string[], id: string, delta: number) {
  const index = ids.indexOf(id); const target = index + delta;
  if (index < 0 || target < 0 || target >= ids.length) return ids;
  const result = [...ids]; [result[index], result[target]] = [result[target], result[index]]; return result;
}
type ChoicePanelProps = {
  choice: Choice; action?: LegalAction; definitions: Map<string, CardDefinition>; busy: boolean; onSubmit: (action: Action) => void;
  onReadCard?: (card: Card) => void;
  viewerId?: string;
  playerLabels?: Record<string, string>;
  docked?: boolean;
  modalActive?: boolean;
  onPauseRoom?: () => void;
  draftStore?: ChoiceDraftStore;
  boardOnly?: boolean;
  boardPick?: Ref<{ choose: (id: string) => void; submit: (decline?: boolean) => void; clear: () => void }>;
  onBoardSelection?: (choice: { ids: string[]; valid: boolean }) => void;
  recoveryNotices?: ReactNode;
  privateInspectionControls?: ReactNode;
};
export function ChoicePanel(props: ChoicePanelProps) {
  if (props.choice.kind === 'guessCost' || props.choice.kind === 'import20-xg20-number') return <NumericChoicePanel key={props.choice.id} {...props} />;
  return <ChoicePanelContent key={JSON.stringify([props.draftStore?.key, props.viewerId, choiceDraftFingerprint(props.choice)])} {...props} />;
}
function ChoicePanelContent({ choice, action, definitions, busy, onSubmit, onReadCard, viewerId, playerLabels, docked = false, modalActive = true, onPauseRoom, draftStore, boardOnly, boardPick, onBoardSelection, recoveryNotices, privateInspectionControls }: ChoicePanelProps) {
  const dialog = useRef<HTMLElement>(null);
  const optionsRegion = useRef<HTMLDivElement>(null);
  const searchBox = useRef<HTMLInputElement>(null);
  const [draft, setDraft] = useState(() => readChoiceDraft(draftStore, choice) || initialChoiceDraft(choice));
  const draftRef = useRef(draft);
  const rememberActionFocus = useChoiceActionFocus(dialog, modalActive, draft);
  const { selected, top, bottom, allocations } = draft;
  const updateDraft = (update: (current: ChoiceDraft) => ChoiceDraft) => {
    const next = update(draftRef.current);
    rememberActionFocus(next !== draftRef.current);
    if (next === draftRef.current) return;
    // Consecutive events can share a render. Update the ref and storage together,
    // outside React's state updater, which StrictMode may execute more than once.
    draftRef.current = next;
    saveChoiceDraft(draftStore, choice, next);
    setDraft(next);
  };
  const setSelected = (update: (ids: string[]) => string[]) => updateDraft(current => ({ ...current, selected: update(current.selected) }));
  const [search, setSearch] = useState('');
  const [selectedOnly, setSelectedOnly] = useState(false);
  const ordering = choice.kind === 'order' || choice.kind === 'investigation';
  const triggerOrder = choice.kind === 'jc054-trigger-order' || choice.kind === 'jc035-preparation-order';
  const damage = choice.kind === 'damage';
  const timePayment = choice.kind === 'jc055-time-payment' || choice.kind === 'jz42-time';
  // Existing kernels title declarations as `${printedName}：${abilityLabel}`.
  // Read only this room's catalog for display; never infer actions from card text.
  const triggerSources = choice.kind === 'trigger'
    ? [...definitions.values()].filter(card => choice.title.startsWith(`${card.name}：`)) : [];
  const triggerSource = triggerSources.length === 1 ? triggerSources[0] : undefined;
  const filterable = !ordering && !damage && choice.options.length > 6;
  const query = search.trim().toLocaleLowerCase();
  const visibleOptions = choice.options.map((option, index) => ({ option, index })).filter(({ option }) => {
    if (!filterable) return true;
    if (selectedOnly && !selected.includes(option.id)) return false;
    if (!query) return true;
    const card = option.card && (viewerId ? visibleCard(option.card, viewerId) : option.card);
    return (card ? `${card.name} ${card.cardId || ''}` : option.label).toLocaleLowerCase().includes(query);
  });
  const visibleIds = new Set(visibleOptions.map(({ option }) => option.id));
  const hiddenSelected = selected.filter(id => !visibleIds.has(id)).length;
  const scrollHintId = `${choice.id}-scroll-hint`;
  const selectionHintId = `${choice.id}-selection-hint`;
  const readCard = (card: Card) => onReadCard?.(viewerId ? visibleCard(card, viewerId) : card);
  const mulliganPress = usePressToRead<HTMLButtonElement>(choice.kind === 'mulligan' && onReadCard ? target => {
    const card = choice.options.find(option => option.id === target.dataset.choiceOption)?.card;
    if (card) readCard(card);
  } : undefined);
  const amount = choice.amount ?? 0;
  const canDecline = !!choice.allowDecline && !(damage && amount > 0);
  const assigned = Object.values(allocations).reduce((total, n) => total + n, 0);
  const min = choice.min ?? 1;
  const max = choice.max ?? choice.options.length;
  const jz50Search = choice.kind === 'jz50_death_search' && min === 0 && max === 1 && !choice.allowDecline;
  const entrySearchZero = !choice.allowDecline && min === 0 && (
    (['bq104_employee_search', 'batch20_search', 'next-blue-gray-search'].includes(choice.kind) && max === 0 && choice.options.length === 0)
    || (choice.kind === 'xq48_passer_search' && max <= 3));
  const deckSealZero = ['xq44_dream_seal_search', 'jz02_space_seal_search'].includes(choice.kind)
    && !choice.allowDecline && min === 0 && max === 0 && choice.options.length === 0;
  const privateInspectionZero = ['jc062-inspection', 'jz46-hidden-inspect', 'jc057-hand-inspect', 'wm057-inspection-confirm'].includes(choice.kind) && !choice.allowDecline && min === 0 && max === 0 && choice.options.length === 0;
  const zeroConfirmation = choice.kind === 'actionDeclaration' || (choice.kind === 'msjz04-opening' && min === 0) || (timePayment && min === 0) || (choice.kind === 'jc032_top_six' && min === 0 && max === 0 && choice.options.length === 0) || jz50Search || entrySearchZero || deckSealZero || privateInspectionZero;
  const distinctNames = choice.kind === 'msjz04-opening';
  const optionName = (id: string) => { const option = choice.options.find(o => o.id === id); return option?.card?.name || option?.label || id; };
  const complete = (current: ChoiceDraft) => damage ? Object.values(current.allocations).reduce((total, n) => total + n, 0) === amount
    : ordering ? current.top.length + current.bottom.length === choice.options.length
      : (!distinctNames || new Set(current.selected.map(optionName)).size === current.selected.length) && current.selected.length >= min && current.selected.length <= max && (current.selected.length > 0 || canDecline && !triggerOrder || zeroConfirmation);
  const valid = complete(draft);
  const selectionFull = selected.length >= max;
  const selectionHint = max === 1
    ? '再次点击已选项可取消；点击其他项可直接替换。'
    : distinctNames ? '至多选择五张不同名称的梦魔；同名牌只能选择一张。'
    : selectionFull ? '已达选择上限，先取消一项可继续换选。'
      : `还可再选 ${max - selected.length} 项；再次点击已选项可取消。`;
  const choose = (id: string) => {
    const wasSelected = draftRef.current.selected.includes(id);
    setSelected(ids => ids.includes(id) ? ids.filter(value => value !== id)
      : max === 1 ? [id] : ids.length < max ? [...ids, id] : ids);
    if (selectedOnly && wasSelected) searchBox.current?.focus();
  };
  const resetFilters = () => {
    setSearch('');
    setSelectedOnly(false);
    if (optionsRegion.current) optionsRegion.current.scrollTop = 0;
    searchBox.current?.focus();
  };
  const allocate = (id: string, requested: number | ((current: number) => number)) => updateDraft(current => {
    const other = Object.entries(current.allocations).reduce((total, [key, value]) => total + (key === id ? 0 : value), 0);
    const next = typeof requested === 'function' ? requested(current.allocations[id] || 0) : requested;
    return { ...current, allocations: { ...current.allocations, [id]: Math.max(0, Math.min(amount - other, Math.floor(next) || 0)) } };
  });
  const tapDamage = (id: string) => {
    if (amount === 1) updateDraft(current => ({ ...current, allocations: Object.fromEntries(choice.options.map(option => [option.id, option.id === id ? 1 : 0])) }));
    else allocate(id, current => current + 1);
  };
  const submit = (decline = false) => {
    const current = draftRef.current;
    if (!action || busy || (decline ? !canDecline : !complete(current))) return;
    onSubmit(decline ? { ...action, choiceId: choice.id, selected: [] }
      : buildChoiceAction(action, choice, current.selected, current.top, current.bottom, current.allocations));
  };
  useImperativeHandle(boardPick, () => ({ choose, submit, clear: () => setSelected(() => []) }));
  useLayoutEffect(() => { onBoardSelection?.({ ids: selected, valid }); }, [onBoardSelection, selected, valid]);
  if (boardOnly) return <>{recoveryNotices}{privateInspectionControls}</>;
  const label = (id: string) => choice.options.find(option => option.id === id)?.label || id;
  const reorderList = (ids: string[], place: 'top' | 'bottom') => <ol className="hg-order-list">
    {ids.map((id, index) => {
      const optionIndex = choice.options.findIndex(option => option.id === id);
      const card = choice.options[optionIndex]?.card;
      const name = card ? (viewerId ? visibleCard(card, viewerId) : card).name : label(id);
      const contextId = card ? `${choice.id}-order-candidate-${optionIndex}` : undefined;
      return <li key={id} className={card ? 'hg-order-card' : undefined} data-choice-order-option={id} data-choice-candidate-number={card ? optionIndex + 1 : undefined}>
      <span className="hg-order-number" title={card ? '当前牌序' : undefined}>{index + 1}</span>
      {card ? <span className="hg-order-card-label"><span className="hg-order-candidate" id={contextId}>候选 {optionIndex + 1}</span><strong>{name}</strong></span> : <strong>{name}</strong>}
      <span className="hg-order-buttons">
      <button type="button" disabled={index === 0 || busy} onClick={() => updateDraft(current => ({ ...current, [place]: move(current[place], id, -1) }))} aria-label={`${name}上移`} aria-describedby={contextId}>↑</button>
      <button type="button" disabled={index === ids.length - 1 || busy} onClick={() => updateDraft(current => ({ ...current, [place]: move(current[place], id, 1) }))} aria-label={`${name}下移`} aria-describedby={contextId}>↓</button>
      <button type="button" disabled={busy} aria-describedby={contextId} onClick={() => updateDraft(current => {
        if (!current[place].includes(id)) return current;
        return place === 'top'
          ? { ...current, top: current.top.filter(value => value !== id), bottom: [...current.bottom, id] }
          : { ...current, bottom: current.bottom.filter(value => value !== id), top: [...current.top, id] };
      })}>{place === 'top' ? '置于底' : '置于顶'}</button>
      {card && onReadCard && <button type="button" className="hg-order-read" aria-label={`放大阅读${name}`} aria-describedby={contextId} onClick={() => readCard(card)}>放大阅读 ↗</button>}
    </span></li>;
    })}
    {!ids.length && <li className="hg-empty">这里没有牌</li>}
  </ol>;

  return <section ref={dialog} className="hg-choice" data-choice-kind={choice.kind} data-choice-id={choice.id} role={docked ? 'dialog' : undefined} aria-label="待完成的选择" tabIndex={-1}>
    {recoveryNotices}
    <div ref={optionsRegion} className="hg-choice-body" tabIndex={0} role="region" aria-label="选择选项，可滚动查看" aria-describedby={scrollHintId}>
    <div className="hg-choice-heading">
    <div className="hg-section-title"><span className="hg-eyebrow">轮到你选择</span><span className="hg-choice-tag" role="status" aria-atomic="true">{damage ? `尚余 ${amount - assigned} 点` : ordering ? '自上而下排列' : `已选 ${selected.length} / ${max}`}</span></div>
    <h2>{choice.title}</h2><p className="hg-choice-description">{choice.description}</p>
    {choice.kind === 'mulligan' && choice.options.some(option => option.card) && (() => {
      const hint = mulliganSummary(choice.options, selected, definitions);
      return <p className="hg-mulligan-hint" data-tone={hint.tone} role="status">{hint.text}</p>;
    })()}
    {triggerSource?.text && <div className="hg-choice-source" aria-label="触发来源与卡牌文字"><strong>来源：{triggerSource.name}</strong><p>{triggerSource.text}</p></div>}
    <details className="hg-choice-instructions"><summary>操作说明</summary><p className="hg-choice-scroll-hint" id={scrollHintId}>{choice.kind === 'mulligan' ? '点选要替换的手牌，未选中的保留。' : '先查看选项，再确认你的选择。'} 选项区可上下滚动，确认按钮始终在下方。{!ordering && !damage && choice.options.length > 1 && <span className="hg-choice-keyboard-hint">方向键浏览 · Home / End 首尾 · Enter / 空格选择</span>}</p></details>
    </div>
    {filterable && <div className="hg-choice-filters">
      <label className="hg-field">检索选项<input ref={searchBox} type="search" value={search} placeholder="名称或卡牌编号" disabled={busy} onChange={event => {
        setSearch(event.target.value);
        if (optionsRegion.current) optionsRegion.current.scrollTop = 0;
      }} /></label>
      <label className="hg-choice-selected-filter"><input type="checkbox" checked={selectedOnly} disabled={busy} onChange={event => {
        setSelectedOnly(event.target.checked);
        if (optionsRegion.current) optionsRegion.current.scrollTop = 0;
      }} />只看已选</label>
      <button type="button" className="hg-button hg-button-quiet" disabled={busy || (!search && !selectedOnly)} onClick={resetFilters}>重置筛选</button>
      <p className="hg-choice-filter-summary" role="status" aria-label="选项筛选结果" aria-atomic="true">显示 {visibleOptions.length} / {choice.options.length} 项{hiddenSelected > 0 && <strong>另有 {hiddenSelected} 项已选不在当前结果中</strong>}</p>
    </div>}
    {!!choice.previewCards?.length && <div className="hg-choice-preview"><h3>{choice.kind === 'jz46-hidden-inspect' ? '你检视的暗藏者' : choice.kind === 'wm057-inspection-confirm' ? '你私密检视的牌' : ['bq028-hand-inspect', 'jc057-hand-inspect'].includes(choice.kind) ? '你检视的手牌' : '你查看的牌库顶牌'}</h3><div className="hg-choice-options">{choice.previewCards.map(card => <div className="hg-choice-option-entry" key={card.instanceId}>
      {choice.kind === 'jz46-hidden-inspect' ? <div className="hg-choice-option"><CardContent card={card} definition={definitions.get(card.cardId || '')} viewerId={viewerId} /></div>
        : <CardContent card={card} definition={definitions.get(card.cardId || '')} viewerId={viewerId} />}
      {onReadCard && <button type="button" className="hg-choice-read hg-small-read" onClick={() => readCard(card)} aria-label={`放大阅读${viewerId ? visibleCard(card, viewerId).name : card.name}`}>放大文字与图标 ↗</button>}
    </div>)}</div></div>}
    {choice.kind === 'jc057-hand-inspect' && !choice.previewCards?.length && <p role="status">该玩家当前没有手牌。</p>}
    {privateInspectionControls}
    {ordering ? <div className="hg-order-columns"><div><h3>牌库顶 · 最上面先抓</h3>{reorderList(top, 'top')}</div><div><h3>牌库底 · 自上而下</h3>{reorderList(bottom, 'bottom')}</div></div>
      : damage ? <><div className="hg-damage-meter"><span>总计 <b>{amount}</b></span><span>已分配 <b>{assigned}</b></span><span>剩余 <b>{amount - assigned}</b></span><small>{amount === 1 ? '点选角色分配这一点伤害，可切换目标。' : '点选角色或使用加减按钮分配，每次一点。'}</small></div><div className="hg-damage-options">{choice.options.map((option, index) => {
        const card = option.card && (viewerId ? visibleCard(option.card, viewerId) : option.card);
        const name = card?.kind === 'hidden' ? card.name : option.label;
        const numberId = `${choice.id}-damage-target-${index}`;
        const contextId = `${choice.id}-damage-${index}`;
        const contextIds = card ? `${numberId} ${contextId}` : numberId;
        return <div key={option.id} data-choice-damage-option={option.id} className={`hg-damage-row ${(allocations[option.id] || 0) > 0 ? 'hg-damage-assigned' : ''}`}>
        <button type="button" className="hg-damage-target" data-choice-option={option.id} data-choice-target-number={index + 1} aria-label={`给${name}分配1点伤害`} aria-describedby={contextIds} aria-pressed={(allocations[option.id] || 0) > 0} disabled={busy || (amount !== 1 && assigned >= amount)} onClick={() => tapDamage(option.id)}><span><strong>{name} <em className="hg-target-number" id={numberId}>目标 {index + 1}</em></strong>{card && <small id={contextId}>{playerLabels?.[card.owner] || card.owner} 拥有{card.controller !== card.owner && ` · ${playerLabels?.[card.controller] || card.controller} 操控`}{card.region !== undefined && ` · 地区 ${card.region + 1}`}{card.kind !== 'hidden' && <> · 防御 {card.defense ?? '—'} · 已受伤 {card.damage ?? 0}</>}{card.exhausted ? ' · 已横置' : ''}</small>}</span><b>+1</b></button>
        <div className="hg-damage-adjust"><button type="button" disabled={busy || !allocations[option.id]} aria-label={`给${name}减少1点伤害`} aria-describedby={contextIds} onClick={() => allocate(option.id, value => value - 1)}>−</button>
          <input type="number" inputMode="numeric" min={0} max={amount - assigned + (allocations[option.id] || 0)} value={allocations[option.id] || 0} disabled={busy} aria-label={`给${name}分配伤害`} aria-describedby={contextIds} onChange={event => allocate(option.id, Number(event.target.value))} />
          <button type="button" disabled={busy || assigned >= amount} aria-label={`给${name}增加1点伤害`} aria-describedby={contextIds} onClick={() => allocate(option.id, value => value + 1)}>+</button>
        </div>{card && onReadCard && <button type="button" className="hg-small-read" aria-label={`放大阅读${card.name}`} aria-describedby={contextIds} onClick={() => readCard(option.card!)}>放大阅读</button>}
      </div>;
      })}</div></>
      : <><div className="hg-choice-options">{visibleOptions.map(({ option, index }) => {
        const selectedIndex = selected.indexOf(option.id);
        const isSelected = selectedIndex >= 0;
        const sameName = distinctNames && !isSelected && selected.some(id => optionName(id) === optionName(option.id));
        const atLimit = sameName || !isSelected && max !== 1 && selectionFull;
        const candidateNumber = option.card && option.card.region === undefined && choice.options.length > 1 ? index + 1 : undefined;
        const contextId = option.card && (candidateNumber || option.card.region !== undefined) ? `${choice.id}-option-context-${index}` : undefined;
        return <div key={option.id} className="hg-choice-option-entry"><button type="button" {...mulliganPress} data-choice-option={option.id} data-choice-target-number={option.card?.region === undefined ? undefined : index + 1} data-choice-candidate-number={candidateNumber} className={`hg-choice-option ${isSelected ? 'hg-selected' : ''}`} disabled={busy || atLimit} onKeyDown={event => moveCardGridFocus(event, optionsRegion.current, '.hg-choice-option')} onClick={() => choose(option.id)} aria-pressed={isSelected} aria-describedby={max > 0 ? selectionHintId : undefined}>
        <span className="hg-choice-selection-state" aria-hidden="true"><span className="hg-choice-check">{isSelected ? selectedIndex + 1 : '+'}</span><span>{isSelected ? '已选 · 再点取消' : sameName ? '已选同名牌' : atLimit ? '已达上限' : max === 1 && selected.length > 0 ? '换选此项' : choice.kind === 'mulligan' ? '换牌' : '点击选择'}</span></span>
        {candidateNumber && <span className="hg-choice-candidate" id={contextId}>候选 {candidateNumber}</span>}
        {option.card?.region !== undefined && <span className="hg-choice-target-context" id={contextId}><span className="hg-target-number" style={{ color: 'inherit', marginLeft: 0 }}>{triggerOrder ? '触发' : '目标'} {index + 1}</span>{' '}<small>{playerLabels?.[option.card.owner] || option.card.owner} 拥有{option.card.controller !== option.card.owner && ` · ${playerLabels?.[option.card.controller] || option.card.controller} 操控`} · 地区 {option.card.region + 1}{triggerOrder && ` · #${instanceTag(option.card.instanceId)}`}</small></span>}
        {option.card ? <CardContent card={option.card} definition={definitions.get(option.card.cardId || '')} viewerId={viewerId} /> : <strong className="hg-choice-option-label">{option.label}</strong>}
      </button>{option.card && onReadCard && <button type="button" className="hg-choice-read hg-small-read" aria-label={`放大阅读${viewerId ? visibleCard(option.card, viewerId).name : option.card.name}`} aria-describedby={contextId} onClick={() => readCard(option.card!)}>放大文字与图标 ↗</button>}</div>;
      })}</div>
      {filterable && visibleOptions.length === 0 && <p className="hg-choice-empty">没有符合筛选的选项。{selected.length > 0 ? `已选的 ${selected.length} 项仍会保留。` : '可重置筛选后继续选择。'}</p>}
      {['region_return', 'bq085-bottom'].includes(choice.kind) && selected.length > 1 && <div className="hg-return-order"><h3>置于牌库底的顺序</h3><p>自上而下排列，最后一张位于牌库最底。</p>{selected.map((id, index) => <div key={id} data-choice-order-option={id}><span>{index + 1}. {label(id)}</span><button disabled={index === 0 || busy} onClick={() => setSelected(current => move(current, id, -1))} aria-label={`${label(id)}上移`}>↑</button><button disabled={index === selected.length - 1 || busy} onClick={() => setSelected(current => move(current, id, 1))} aria-label={`${label(id)}下移`}>↓</button></div>)}</div>}
    </>}
    </div>
    <div className="hg-choice-footer"><span className="hg-choice-summary">{damage ? `共需分配 ${amount} 点，已分配 ${assigned} 点` : ordering ? '确认后按此顺序放回牌库。' : `请选择 ${min === max ? min : `${min}–${max}`} 项${choice.allowDecline ? '，或跳过' : ''}。`}
      {triggerOrder && selected.length === 1 && <small className="hg-trigger-order-selection" aria-live="polite">下一项入栈：{label(selected[0])}</small>}
      {!damage && !ordering && max > 0 && <small id={selectionHintId}>{selectionHint}</small>}</span>
      <div>{canDecline && <button className="hg-button hg-button-quiet" disabled={busy || !action} onClick={() => submit(true)}>{timePayment ? '不移除标志（X=0）' : choice.kind === 'mulligan' ? '保留全部手牌' : choice.kind === 'bq028-hand-inspect' ? '不弃牌并确认' : choice.kind === 'wm062-adjacent-move' ? '不移动并确认' : '跳过此选择'}</button>}
      <button className="hg-button hg-button-primary" disabled={busy || !valid || !action} onClick={() => submit()}>{busy ? '正在提交…' : timePayment ? `确认支付 ${selected.length} 枚时间标志` : (jz50Search || entrySearchZero || deckSealZero) && selected.length === 0 ? '不取牌并洗牌' : '确认选择'}</button></div>
    {onPauseRoom && <button type="button" className="hg-small-read hg-choice-pause" disabled={busy} onClick={onPauseRoom}>暂停并保存此桌</button>}
    </div>
  </section>;
}
