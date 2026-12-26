import { deckCardAdmission, isCoreCard, selectableSocieties, validateDeckDraft } from './deckLibrary';
import type { DeckCatalog, DeckDraft, DeckIssue } from './deckLibrary';
import type { CardDefinition } from './types';

type ImportWarning = DeckIssue & { line?: number; text?: string };

const normalize = (text: string) => text.normalize('NFKC').replace(/\s+/g, '').replace(/^《(.+)》$/, '$1').toLowerCase();

function matches(text: string, cards: CardDefinition[]) {
  const key = normalize(text);
  const id = cards.find(card => card.id.toLowerCase() === key);
  if (id) return [id];
  const exact = cards.filter(card => card.name === text);
  return exact.length ? exact : cards.filter(card => normalize(card.name) === key);
}

export function previewDeckTextImport(text: string, catalog: DeckCatalog) {
  const warnings: ImportWarning[] = [];
  const counts = new Map<string, number>();
  let name = '导入的牌组';
  let societyId: string | null = null;
  let coreCardId: string | undefined;
  const societies = catalog.societies ?? [];
  const startingSocieties = new Set(selectableSocieties(catalog).map(card => card.id));

  for (const [index, raw] of text.split(/\r\n?|\n/).entries()) {
    const source = raw.trim();
    const line = source.replace(/\s+(?:#|\/\/).*$/, '').trim();
    const normalized = line.normalize('NFKC');
    if (!line || /^(?:#|\/\/|[-—–]{3,}$)/.test(normalized)) continue;
    if (/^(角色|事件|事务|法术|附属|任务|地区|主牌组|卡牌)卡?\s*(?:\(\s*\d+\s*张?\s*\))?\s*:?$/.test(normalized)) continue;

    const warn = (code: string, message: string, cardId?: string) =>
      warnings.push({ code, message, line: index + 1, text: source, ...(cardId ? { cardId } : {}) });
    const header = /^(起始秘社|秘社|核心|卡组名|牌组名称?)\s*[:：]\s*(.*)$/.exec(line);
    if (header && ['卡组名', '牌组名', '牌组名称'].includes(header[1])) {
      if (header[2]) name = header[2];
      else warn('name', '卡组名为空。');
      continue;
    }

    const societyHeader = header && header[1].endsWith('秘社');
    const candidates = societyHeader ? societies : catalog.cards;
    let count = 1;
    let found = matches(header ? header[2] : line, candidates);
    if (!header && !found.length) {
      const prefix = /^([+-]?\d+(?:\.\d+)?)\s*[x×*张]\s*(.+)$/i.exec(normalized);
      const suffix = /^(.+?)(?:\s*[x×*]\s*|\s+)([+-]?\d+(?:\.\d+)?)\s*张?$/i.exec(normalized);
      const cardText = (prefix?.[2] ?? suffix?.[1] ?? normalized).trim();
      const idWithName = /^([a-z]+\d+)\s*[-–—]\s*.+$/i.exec(cardText);
      if (prefix || suffix || idWithName) found = matches(idWithName?.[1] ?? cardText, candidates);
      count = Number(prefix?.[1] ?? suffix?.[2] ?? 1);
    }

    if (!found.length) { warn('unknown', '未找到对应的卡牌或秘社。'); continue; }
    if (found.length > 1) {
      warn('ambiguous', `有多个同名条目，请改用编号（${found.map(card => card.id).join('、')}）。`);
      continue;
    }
    const [card] = found;
    const admission = deckCardAdmission(card);
    if (card.supported !== true) { warn('unsupported', `「${card.name}」${admission.reason}`, card.id); continue; }
    if (societyHeader) {
      if (startingSocieties.has(card.id)) societyId = card.id;
      else warn('society', `「${card.name}」当前不能设为起始秘社。`, card.id);
    } else if (header) {
      if (isCoreCard(card)) coreCardId = card.id;
      else warn('core', `「${card.name}」不能设为独立核心。`, card.id);
    } else if (admission.status !== 'buildable') {
      warn('unavailable', `「${card.name}」${admission.reason}`, card.id);
    } else {
      const total = (counts.get(card.id) ?? 0) + count;
      if (count < 1 || !Number.isSafeInteger(count) || !Number.isSafeInteger(total)) {
        warn('count', '张数须为正整数，且不能超出可准确计算的范围。', card.id);
      } else {
        counts.set(card.id, total);
      }
    }
  }

  const cards = Array.from(counts, ([cardId, count]) => ({ cardId, count }));
  const draft = { name, societyId, coreCardId, cards };
  const { total, issues } = validateDeckDraft({ ...draft, rulesVersion: catalog.rulesVersion,
    cardPoolVersion: catalog.cardPoolVersion, engineVersion: catalog.engineVersion }, catalog);
  if (cards.length) warnings.push(...issues);
  return { draft, matchedCount: total, warnings };
}
