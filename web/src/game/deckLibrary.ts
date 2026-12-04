import { newCommandId } from './api';
import type { CardDefinition, Catalog, Deck, SocietyDefinition } from './types';

export type DeckDraft = {
  id: string;
  name: string;
  description: string;
  societyId: string | null;
  coreCardId?: string;
  cards: { cardId: string; count: number }[];
  rulesVersion: string;
  cardPoolVersion: string;
  engineVersion: string;
  updatedAt: string;
};

// Construction limits are explicit public catalog metadata, never inferred from
// a card ID, rules text, battlefield uniqueness, or the research-only card index.
export type DeckCardDefinition = CardDefinition & { deckCopyLimit?: number | null };
export type DeckCatalog = Catalog & {
  deckBuildRules?: {
    minimumCards: number;
    serviceCardCapacity: number;
    societySupported: boolean;
  };
  cards: DeckCardDefinition[];
};
export type DeckIssue = { code: string; message: string; cardId?: string };
export type DeckValidation = { valid: boolean; total: number; issues: DeckIssue[] };
export type DeckStorage = Pick<Storage, 'getItem' | 'setItem'> & Partial<Pick<Storage, 'key' | 'length'>>;
export const DECK_LIBRARY_STORAGE_KEY = 'hegemony.deckLibrary.v1';
export const DECK_DRAFT_STORAGE_PREFIX = 'hegemony.deckDraft.v2.';
export const DECK_DELETED_STORAGE_PREFIX = 'hegemony.deckDeleted.v2.';

const playerKinds = new Set(['character', 'spell', 'attachment', 'task']);
export function cardKinds(card: CardDefinition) {
  return [card.kind, ...(card.additionalKinds ?? [])];
}
function playerKind(card: CardDefinition) {
  return cardKinds(card).some(kind => playerKinds.has(kind));
}
export function isPlayerCard(card: CardDefinition) {
  return card.supported === true && !card.id.startsWith('TK') && !card.id.startsWith('ZH') && playerKind(card);
}
export function isCoreCard(card: CardDefinition) {
  return card.supported === true && card.kind === 'character' && card.subtitle === '修格斯';
}
export function deckCopyLimit(card: DeckCardDefinition, societyId: string | null) {
  return card.unlimitedCopiesWith === societyId ? null : card.deckCopyLimit;
}
export function deckCardAdmission(card: DeckCardDefinition): { status: 'buildable' | 'view-only' | 'unavailable'; label: string; reason: string } {
  if (card.supported !== true) return { status: 'unavailable', label: '暂不可用', reason: '此卡尚未确认完整实现，暂不能加入牌组。' };
  if (card.id.startsWith('TK')) return { status: 'view-only', label: '仅查看', reason: '指示物由效果生成。' };
  if (card.id.startsWith('ZH')) return { status: 'view-only', label: '仅查看', reason: '背面由正面转变入场。' };
  if (card.kind === 'region' && !playerKind(card)) return { status: 'view-only', label: '仅查看', reason: '地区由世界牌库提供，不加入玩家牌组。' };
  if (card.kind === 'society') return { status: 'view-only', label: '仅查看', reason: '秘社在牌组设置中选择，不加入玩家卡张数。' };
  if (!playerKind(card)) return { status: 'view-only', label: '仅查看', reason: '此卡类型不在玩家牌组准入范围内。' };
  if (card.deckCopyLimit !== null && (!Number.isSafeInteger(card.deckCopyLimit) || Number(card.deckCopyLimit) < 1)) {
    return { status: 'unavailable', label: '暂不可用', reason: '同名副本准入尚未确认，暂不能加入牌组。' };
  }
  return { status: 'buildable', label: '可组牌', reason: '已确认实现并准入玩家牌组；当前构筑限制仍需满足。' };
}
export function isEditableDeckCard(card: DeckCardDefinition): boolean {
  return deckCardAdmission(card).status === 'buildable';
}

export function selectableSocieties(catalog: DeckCatalog): SocietyDefinition[] {
  return catalog.deckBuildRules?.societySupported === true
    ? (catalog.societies || []).filter(card => card.kind === 'society' && card.supported === true && !card.deckConstraints?.some(rule => rule.kind === 'notStartingSociety')) : [];
}

export function societyColorCount(draft: DeckDraft, catalog: DeckCatalog, color: string): number {
  const normalized = (value: string) => value.trim().replace(/色$/, '');
  // Count printed colors independently; card admission and construction issues are reported separately.
  const ids = new Set(catalog.cards.filter(card => isPlayerCard(card) && normalized(card.color || '') === normalized(color)).map(card => card.id));
  return draft.cards.reduce((sum, entry) => sum + (ids.has(entry.cardId) && Number.isSafeInteger(entry.count) && entry.count > 0 ? entry.count : 0), 0);
}

export function validateDeckDraft(draft: DeckDraft, catalog: DeckCatalog): DeckValidation {
  const issues: DeckIssue[] = [];
  const issue = (code: string, message: string, cardId?: string) => issues.push({ code, message, ...(cardId ? { cardId } : {}) });
  if (!draft.name.trim()) issue('name', '请给牌组起一个名字。');
  if (draft.rulesVersion !== catalog.rulesVersion || draft.cardPoolVersion !== catalog.cardPoolVersion || draft.engineVersion !== catalog.engineVersion) {
    issue('version', '来源版本已变化，请明确按当前卡池重新校验。');
  }
  const rules = catalog.deckBuildRules;
  const rulesKnown = !!rules && Number.isSafeInteger(rules.minimumCards) && rules.minimumCards >= 1 && Number.isSafeInteger(rules.serviceCardCapacity) && rules.serviceCardCapacity >= rules.minimumCards;
  if (!rulesKnown) issue('metadata', '目录缺少构筑规则元数据；可编辑保存，当前仅原预组可开局。');
  const definitions = new Map(catalog.cards.map(card => [card.id, card]));
  const society = catalog.societies?.find(card => card.supported && card.id === draft.societyId);
  const named = new Map<string, { count: number; limits: Set<number | null>; ids: string[]; missingLimit: boolean }>();
  let total = 0;
  for (const entry of draft.cards) {
    if (!Number.isSafeInteger(entry.count) || entry.count < 1) {
      issue('count', `「${entry.cardId}」的张数须为正整数。`, entry.cardId);
      continue;
    }
    total += entry.count;
    const card = definitions.get(entry.cardId);
    if (!card) { issue('unknown', `未知卡牌「${entry.cardId}」，请移除或等待目录支持。`, entry.cardId); continue; }
    if (card.id.startsWith('TK')) issue('generated', '指示物只能由效果生成，不能加入牌组。', card.id);
    if (card.id.startsWith('ZH')) issue('kind', '转变背面不能加入牌组。', card.id);
    if (card.requiredSociety && society?.society !== card.requiredSociety) issue('society-required', `「${card.name}」限${card.requiredSociety}秘社使用。`, card.id);
    if (!playerKind(card)) issue('kind', `「${card.name}」不是可加入玩家牌组的角色、事务或附属。`, card.id);
    if (card.supported !== true) issue('unsupported', `「${card.name}」尚未确认已实现，不能用于开局。`, card.id);
    const name = card.name.trim();
    const group = named.get(name) || { count: 0, limits: new Set<number | null>(), ids: [], missingLimit: false };
    group.count += entry.count;
    group.ids.push(card.id);
    const limit = deckCopyLimit(card, draft.societyId);
    if (limit === null || (typeof limit === 'number' && Number.isSafeInteger(limit) && limit >= 1)) group.limits.add(limit);
    else group.missingLimit = true;
    named.set(name, group);
  }
  if (!Number.isSafeInteger(total)) issue('count', '张数超出浏览器可准确计算的范围。');
  if (rulesKnown && rules) {
    if (total < rules.minimumCards) issue('minimum', `至少需要 ${rules.minimumCards} 张，当前 ${total} 张，还差 ${rules.minimumCards - total} 张。`);
    if (total > rules.serviceCardCapacity) issue('capacity', `当前服务最多接收 ${rules.serviceCardCapacity} 张，当前 ${total} 张；这是服务容量限制。`);
  }
  for (const [name, group] of named) {
    if (group.missingLimit) issue('copy-metadata', `「${name}」缺少明确的同名副本限制，暂不能确认合法。`, group.ids[0]);
    if (group.limits.size > 1) issue('copy-conflict', `「${name}」的同名副本元数据不一致，暂不能确认合法。`, group.ids[0]);
    if (!group.missingLimit && group.limits.size === 1) {
      const limit = [...group.limits][0];
      if (limit !== null && group.count > limit) issue('copies', `「${name}」同名最多 ${limit} 张，当前合计 ${group.count} 张。`, group.ids[0]);
    }
  }
  if(draft.societyId==='MSBQ02') {
    const core=catalog.cards.find(c=>c.id === draft.coreCardId && isCoreCard(c));
    if(!core)issue('core','请选择已开放的修格斯核心角色；当前采用50张普通牌另加1张核心。');
    if(core&&draft.cards.some(e=>catalog.cards.some(c=>c.id===e.cardId&&c.name===core.name)))issue('core','所选核心须独立设置，不同时加入普通牌堆；49+1尚未支持。');
  } else if(draft.coreCardId)issue('core','当前秘社不能选择修格斯核心。');
  if (draft.societyId !== null) {
    if (!catalog.deckBuildRules?.societySupported || !society) issue('society', '当前目录未开放此秘社，请清除选择或更换为已注册秘社。');
    else {
      if (!Number.isSafeInteger(society.startingHand) || society.startingHand < 0 || !Array.isArray(society.deckConstraints)) {
        issue('society-metadata', `「${society.name}」的起手或构筑要求尚未确认，暂不能用于开局。`);
      } else for (const constraint of society.deckConstraints) {
        if(constraint.kind==='notStartingSociety'){issue('society-not-starting','末日钟不能作为初始秘社。');continue;}
        if (constraint.kind === 'oneColorNeutral' || constraint.kind === 'offColorMaximum') {
          const colors = new Set<string>();
          let offColor = 0;
          for (const entry of draft.cards) {
            const color = definitions.get(entry.cardId)?.color;
            if (!color || color === '中立') continue;
            colors.add(color);
            if (constraint.kind === 'offColorMaximum' && color !== constraint.color) offColor += entry.count;
          }
          if (constraint.kind === 'oneColorNeutral' ? colors.size > 1 : offColor > constraint.count)
            issue('society-color', `牌组超出「${society.name}」允许的异色范围。`);
          continue;
        }
        if (constraint.kind === 'colorNeutral' || constraint.kind === 'yellowNeutral' || constraint.kind === 'purpleOnly'
          || constraint.kind === 'purpleNeutralSpiritDream' || constraint.kind === 'grayNeutralOrNoMagic') {
          for (const entry of draft.cards) {
            const card = definitions.get(entry.cardId);
            if (!card) continue;
            let allowed: boolean;
            switch (constraint.kind) {
              case 'purpleOnly': allowed = card.color === '紫'; break;
              case 'purpleNeutralSpiritDream':
                allowed = card.color === '紫' || card.color === '中立' || !!card.subtypes?.includes('梦境')
                  || (card.kind === 'character' && !!card.ruleTraits?.spirit);
                break;
              case 'grayNeutralOrNoMagic': allowed = card.color === '灰' || card.color === '中立' || !card.magic; break;
              default:
                allowed = card.color === '中立' || card.color === (constraint.kind === 'yellowNeutral' ? '黄' : constraint.color)
                  || (!!constraint.domain && card.magic === constraint.domain)
                  || (constraint.kind === 'yellowNeutral' && !!card.subtypes?.some(s => constraint.exceptions?.includes(s)));
            }
            if (!allowed) issue('society-color', `「${society.name}」不允许加入「${card.name}」。`, card.id);
          }
          continue;
        }
        if(constraint.kind==='coldMountainOffColorMaximum'&&society.id==='MSWM03'){
          const off=draft.cards.reduce((n,e)=>{const c=definitions.get(e.cardId);return n+(c&&!['黑','中立'].includes(c.color||'')?e.count:0);},0);
          if(off>12)issue('society-cold-mountain',`冷山帮非黑且非中立牌至多12张，当前${off}张。`);
          continue;
        }
        if(constraint.kind==='clockmakersOffColorMaximum'&&society.id==='MSJC13'){
          const offColor=draft.cards.reduce((total,entry)=>{const card=definitions.get(entry.cardId);return total+(card&&!['红','中立'].includes(card.color||'')?entry.count:0);},0);
          if(offColor>12)issue('society-clock',`计时者的非红且非中立牌至多12张，当前${offColor}张。`);
          continue;
        }
        if(constraint.kind==='blackNeutralOrDeath'&&society.id==='MSJC16'){
          for(const entry of draft.cards){const card=catalog.cards.find(c=>c.id===entry.cardId);if(card&&!(['黑','中立'].includes(card.color||'')||card.magic==='死亡'))issue('society-death','颂亡者仅黑、中立及死亡领域牌。',card.id);}
          continue;
        }
        if(constraint.kind==='blueGreenNeutral'&&society.id==='MSBQ01'){
          for(const entry of draft.cards){const card=catalog.cards.find(c=>c.id===entry.cardId);if(card&&!['蓝','绿','中立'].includes(card.color||''))issue('society-dragon','龙之欢宴构筑仅蓝绿中立。',card.id);}
          continue;
        }
        if(constraint.kind==='redPurpleNeutral'&&society.id==='MSJZ04'){
          for(const entry of draft.cards){const card=catalog.cards.find(c=>c.id===entry.cardId);if(card&&!['红','紫','中立'].includes(card.color||''))issue('society-cocoon','破茧者构筑仅红紫中立。',card.id);}
          continue;
        }
        if(constraint.kind==='blackWhiteNeutralCorpse'&&society.id==='MSBQ03'){
          for(const entry of draft.cards){const card=catalog.cards.find(c=>c.id===entry.cardId);if(card&&!['黑','白','中立'].includes(card.color||''))issue('society-scarab','圣甲虫药业仅黑白中立。',card.id);}
          continue;
        }
        if(constraint.kind==='redNeutralOrPrintedDisasterTimeFate'&&society.id==='MSCQ02'){
          for(const entry of draft.cards){const card=catalog.cards.find(c=>c.id===entry.cardId);if(card&&!(['红','中立'].includes(card.color||'')||card.subtypes?.some(s=>['灾难','时间','命运'].includes(s))))issue('society-disaster-time-fate','诺尔维仅红、中立及灾难、时间、命运牌。',card.id);}
          continue;
        }
        if(constraint.kind==='grayYellowNeutralOrPrintedAgentMediaInternet'&&society.id==='MSWM02'){
          for(const entry of draft.cards){const card=catalog.cards.find(c=>c.id===entry.cardId);if(card&&!(['灰','黄','中立'].includes(card.color||'')||card.subtypes?.some(s=>['特工','媒体','互联网'].includes(s))))issue('society-agent-media','公众安全委员会仅灰黄中立或其他派系印刷特工、媒体、互联网牌。',card.id);}
          continue;
        }
        if(constraint.kind==='blueYellowNeutralOrPrintedVampireSpecter'&&society.id==='MSWM01'){
          for(const entry of draft.cards){const card=catalog.cards.find(c=>c.id===entry.cardId);if(card&&!(['蓝','黄','中立'].includes(card.color||'')||(card.kind==='character'&&card.subtypes?.some(s=>['吸血鬼','阴魂'].includes(s)))))issue('society-vampire-specter','曼纽仅蓝黄中立及其他派系吸血鬼或阴魂角色。',card.id);}
          continue;
        }
        if(constraint.kind==='blueNeutralOrPrintedVampireSlave'&&society.id==='MSJC12') {
          for(const entry of draft.cards){const card=catalog.cards.find(c=>c.id===entry.cardId);if(card&&!(['蓝','中立'].includes(card.color||'')||(card.kind==='character'&&card.subtypes?.some(s=>['吸血鬼','奴仆'].includes(s)))))issue('society-vampire-slave','爱弗罗德仅允许蓝、中立及其他派系印刷吸血鬼或奴仆角色。',card.id);}
          continue;
        }
        if(constraint.kind==='shoggoth'&&society.id==='MSBQ02') {
          let commands=0;for(const entry of draft.cards){const card=catalog.cards.find(c=>c.id===entry.cardId);if(card&&!['灰','红','中立'].includes(card.color||''))issue('society-color','修格斯仅允许灰、红、中立牌。',card.id);if(card?.subtypes?.includes('命令'))commands+=entry.count;}
          if(commands<12)issue('society-command',`修格斯至少需要12张命令，当前${commands}张。`);continue;
        }
        if (constraint.kind === 'greenNeutralOrPrintedHumanCombat' && society.id === 'MSJC11') {
          for (const entry of draft.cards) {
            const card = catalog.cards.find(card => card.id === entry.cardId);
            if (card && !(['绿', '中立'].includes(card.color || '') || (card.kind === 'character' && card.subtypes?.includes('人类') && (card.permanentIcons?.combat ?? card.icons?.permanent.combat ?? 0) > 0))) {
              issue('society-combat-human', `「${society.name}」不允许「${card.name}」：异色牌须为印刷人类角色且具有永久战斗图标。`, card.id);
            }
          }
          continue;
        }
        if (constraint.kind !== 'minimumColor' || typeof constraint.color !== 'string' || !constraint.color.trim() || !Number.isSafeInteger(constraint.count) || constraint.count < 0) {
          issue('society-metadata', `「${society.name}」的构筑要求尚未确认，暂不能用于开局。`);
          continue;
        }
        const count = societyColorCount(draft, catalog, constraint.color);
        if (count < constraint.count) issue('society-color', `「${society.name}」要求至少 ${constraint.count} 张${constraint.color.trim().replace(/色$/, '')}色卡，当前 ${count} 张。`);
      }
    }
  }
  return { valid: issues.length === 0, total, issues };
}

export function publicDeckDraft(draft: DeckDraft): DeckDraft {
  return {
    id: draft.id, name: draft.name, description: draft.description, societyId: draft.societyId, ...(draft.coreCardId ? {coreCardId:draft.coreCardId} : {}),
    cards: draft.cards.map(({ cardId, count }) => ({ cardId, count })),
    rulesVersion: draft.rulesVersion, cardPoolVersion: draft.cardPoolVersion, engineVersion: draft.engineVersion, updatedAt: draft.updatedAt,
  };
}

/** Saving an unchanged deck only changes its timestamp; card order is immaterial. */
export function sameDeckSnapshot(left: DeckDraft, right: DeckDraft): boolean {
  const contents = (draft: DeckDraft) => ({ ...publicDeckDraft(draft), updatedAt: '', cards: [...draft.cards].sort((a, b) => a.cardId.localeCompare(b.cardId)) });
  return JSON.stringify(contents(left)) === JSON.stringify(contents(right));
}

export function createDeckDraft(catalog: DeckCatalog, preset?: Deck): DeckDraft {
  return {
    id: `draft-${newCommandId()}`, name: preset ? `${preset.name}（副本）` : '我的牌组', description: preset?.description || '', societyId: null,
    cards: preset ? preset.cards.map(({ cardId, count }) => ({ cardId, count })) : [],
    rulesVersion: catalog.rulesVersion, cardPoolVersion: catalog.cardPoolVersion, engineVersion: catalog.engineVersion, updatedAt: new Date().toISOString(),
  };
}

export function revalidateDraftVersions(draft: DeckDraft, catalog: DeckCatalog): DeckDraft {
  return { ...publicDeckDraft(draft), rulesVersion: catalog.rulesVersion, cardPoolVersion: catalog.cardPoolVersion, engineVersion: catalog.engineVersion, updatedAt: new Date().toISOString() };
}

export function setDraftCardCount(draft: DeckDraft, cardId: string, count: number): DeckDraft {
  if (!Number.isSafeInteger(count) || count < 0) return draft;
  const cards = draft.cards.filter(entry => entry.cardId !== cardId);
  if (count > 0) cards.push({ cardId, count });
  return { ...draft, cards };
}

function record(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

export function decodeDraft(value: unknown): DeckDraft | null {
  if (!record(value) || typeof value.id !== 'string' || !value.id.trim() || typeof value.name !== 'string' || typeof value.description !== 'string' || !Array.isArray(value.cards)) return null;
  if(value.coreCardId!==undefined&&(typeof value.coreCardId!=='string'||!value.coreCardId.trim()))return null;
  if (value.societyId !== null && (typeof value.societyId !== 'string' || !value.societyId.trim())) return null;
  if (typeof value.rulesVersion !== 'string' || typeof value.cardPoolVersion !== 'string' || typeof value.engineVersion !== 'string' || typeof value.updatedAt !== 'string' || !Number.isFinite(Date.parse(value.updatedAt))) return null;
  const cards: DeckDraft['cards'] = [];
  const seen = new Set<string>();
  for (const entry of value.cards) {
    if (!record(entry) || typeof entry.cardId !== 'string' || !entry.cardId.trim() || typeof entry.count !== 'number' || !Number.isSafeInteger(entry.count) || entry.count < 1 || seen.has(entry.cardId)) return null;
    seen.add(entry.cardId);
    cards.push({ cardId: entry.cardId, count: entry.count });
  }
  return { id: value.id, name: value.name, description: value.description, societyId: value.societyId, ...(typeof value.coreCardId==='string'?{coreCardId:value.coreCardId}:{}), cards, rulesVersion: value.rulesVersion, cardPoolVersion: value.cardPoolVersion, engineVersion: value.engineVersion, updatedAt: value.updatedAt };
}

export function localDeckStorage(): DeckStorage | null {
  try { return typeof window === 'undefined' ? null : window.localStorage; } catch { return null; }
}

function readLegacyDeckLibrary(storage: DeckStorage | null): { drafts: DeckDraft[]; warning: string | null } {
  if (!storage) return { drafts: [], warning: '浏览器本地存储不可用；草稿仍可编辑，本次保存无法持久保留。' };
  try {
    const raw = storage.getItem(DECK_LIBRARY_STORAGE_KEY);
    if (!raw) return { drafts: [], warning: null };
    // This bounds malformed local data, not the formal deck construction rules.
    if (raw.length > 2_000_000) throw new Error('oversized storage');
    const envelope: unknown = JSON.parse(raw);
    if (!record(envelope) || envelope.version !== 1 || !Array.isArray(envelope.drafts)) throw new Error('unsupported storage');
    const drafts: DeckDraft[] = [];
    const ids = new Set<string>();
    let discarded = false;
    for (const value of envelope.drafts) {
      const draft = decodeDraft(value);
      if (!draft || ids.has(draft.id)) { discarded = true; continue; }
      ids.add(draft.id); drafts.push(draft);
    }
    return { drafts, warning: discarded ? '部分本地草稿格式损坏，已保留仍可读取的草稿。' : null };
  } catch {
    return { drafts: [], warning: '本地牌组库暂时无法读取，未覆盖原数据；可以另存新的草稿。' };
  }
}

const deckKey = (id: string) => `${DECK_DRAFT_STORAGE_PREFIX}${encodeURIComponent(id)}`;
const deletedKey = (id: string) => `${DECK_DELETED_STORAGE_PREFIX}${encodeURIComponent(id)}`;
export function isDeckDraftDeleted(id: string, storage: DeckStorage | null = localDeckStorage()): boolean {
  try { return storage?.getItem(deletedKey(id)) === 'true'; } catch { return false; }
}
export function readDeckLibrary(storage: DeckStorage | null = localDeckStorage()): { drafts: DeckDraft[]; warning: string | null } {
  const legacy = readLegacyDeckLibrary(storage);
  if (!storage || typeof storage.key !== 'function' || typeof storage.length !== 'number') {
    return { ...legacy, drafts: legacy.drafts.filter(draft => !isDeckDraftDeleted(draft.id, storage)) };
  }
  const drafts = new Map(legacy.drafts.map(draft => [draft.id, draft]));
  let warning = legacy.warning;
  try {
    for (let index = 0; index < storage.length; index++) {
      const key = storage.key(index);
      if (!key?.startsWith(DECK_DRAFT_STORAGE_PREFIX)) continue;
      try {
        const raw = storage.getItem(key);
        if (!raw || raw.length > 2_000_000) throw new Error('invalid draft storage');
        const draft = decodeDraft(JSON.parse(raw));
        if (!draft || key !== deckKey(draft.id)) throw new Error('invalid draft identity');
        drafts.set(draft.id, draft);
      } catch { warning ||= '部分本地草稿格式损坏，已保留仍可读取的草稿。'; }
    }
    // Deletion has its own item, so even a late stale save cannot erase the tombstone.
    for (const id of drafts.keys()) if (isDeckDraftDeleted(id, storage)) drafts.delete(id);
  } catch { warning ||= '浏览器本地存储暂时无法读取，已保留可读取的草稿。'; }
  return { drafts: [...drafts.values()].sort((a, b) => b.updatedAt.localeCompare(a.updatedAt) || a.id.localeCompare(b.id)), warning };
}
const saveFailure = '浏览器未能保存牌组，可能空间不足或存储被禁用；当前编辑仍保留在本页。';
export function saveDeckDraft(draft: DeckDraft, storage: DeckStorage | null = localDeckStorage()): string | null {
  if (!storage) return '浏览器本地存储不可用，草稿尚未保存。';
  if (decodeDraft(draft) === null) return '草稿格式有误，无法保存。';
  if (typeof storage.key !== 'function' || typeof storage.length !== 'number') return saveFailure;
  try {
    if (storage.getItem(deletedKey(draft.id)) === 'true') return '此草稿已在另一页删除；当前编辑保留，请另存为新草稿。';
    storage.setItem(deckKey(draft.id), JSON.stringify(publicDeckDraft(draft)));
    if (storage.getItem(deletedKey(draft.id)) === 'true') return '此草稿已在另一页删除；当前编辑保留，请另存为新草稿。';
    return null;
  } catch { return saveFailure; }
}
export function removeDeckDraft(id: string, storage: DeckStorage | null = localDeckStorage()): string | null {
  if (!storage) return '浏览器本地存储不可用，草稿尚未删除。';
  try { storage.setItem(deletedKey(id), 'true'); return null; }
  catch { return '浏览器未能删除牌组；原草稿保留，请检查本地存储。'; }
}

/** Legacy import/fixture writer. Interactive edits use one-item saveDeckDraft/removeDeckDraft. */
export function saveDeckLibrary(drafts: DeckDraft[], storage: DeckStorage | null = localDeckStorage()): string | null {
  if (!storage) return '浏览器本地存储不可用，草稿尚未保存。';
  if (drafts.some(draft => decodeDraft(draft) === null) || new Set(drafts.map(draft => draft.id)).size !== drafts.length) return '草稿格式有误，无法保存。';
  try {
    storage.setItem(DECK_LIBRARY_STORAGE_KEY, JSON.stringify({ version: 1, drafts: drafts.map(publicDeckDraft) }));
    return null;
  } catch { return '浏览器未能保存牌组，可能空间不足或存储被禁用；当前编辑仍保留在本页。'; }
}
