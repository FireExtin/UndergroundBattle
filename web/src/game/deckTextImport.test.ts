import { describe, expect, it } from 'vitest';
import type { DeckCatalog } from './deckLibrary';
import { previewDeckTextImport } from './deckTextImport';

const catalog: DeckCatalog = {
  rulesVersion: 'rules', cardPoolVersion: 'pool', engineVersion: 'engine', decks: [],
  deckBuildRules: { minimumCards: 1, serviceCardCapacity: 100, societySupported: true },
  cards: [
    { id: 'JC125', name: '无知路人', kind: 'character', cost: 1, text: '', supported: true, deckCopyLimit: null },
    { id: 'JC084', name: '街头混混', kind: 'character', cost: 1, text: '', supported: true, deckCopyLimit: 3, unlimitedCopiesWith: 'MSBQ02' },
    { id: 'TEST084', name: '街头混混', kind: 'character', cost: 1, text: '', supported: true, deckCopyLimit: 3, unlimitedCopiesWith: 'MSBQ02' },
    { id: 'BQ046', name: '独立修格斯', subtitle: '修格斯', kind: 'character', cost: 1, text: '', supported: true, deckCopyLimit: 1 },
    { id: 'TEST001', name: '尚未开放', kind: 'spell', cost: 1, text: '', supported: false },
    { id: 'TEST002', name: '世界地区', kind: 'region', cost: 0, text: '', supported: true },
    { id: 'TEST003', name: '幻影 Mirage', kind: 'spell', cost: 1, text: '', supported: true, deckCopyLimit: 3 },
  ],
  societies: [{ id: 'MSBQ02', name: '修格斯秘社', kind: 'society', cost: 0, text: '', supported: true,
    startingHand: 6, deckConstraints: [], unresolvedAbilities: {} }],
};

describe('plain-text deck preview', () => {
  it.each([
    ['jc125 x3', 3], ['3x 无知路人', 3], ['无知路人×2', 2], ['无知路人 3', 3],
    ['2 张 无知路人', 2], ['JC125 - 无知路人 * 3', 3], ['无知路人', 1],
    ['ＪＣ１２５　Ｘ３', 3], ['２ × 《无 知 路 人》', 2], ['无知路人 2张 # 说明', 2],
  ])('parses %s', (line, count) => {
    const preview = previewDeckTextImport(line, catalog);
    expect(preview.draft.cards).toEqual([{ cardId: 'JC125', count }]);
    expect(preview.matchedCount).toBe(count);
    expect(preview.warnings).toEqual([]);
  });

  it('reads headers and ignores layout lines while merging duplicates', () => {
    const text = ['卡组名：全角！', '# 收藏', '角色（20）', 'jc125 ×2', '事件', '---', '// 来自小程序', '',
      '无知路人 3', '幻影 ｍｉｒａｇｅ', '核心：独立修格斯', '起始秘社: msbq02'].join('\r\n');
    expect(previewDeckTextImport(text, catalog)).toEqual({
      draft: { name: '全角！', societyId: 'MSBQ02', coreCardId: 'BQ046', cards: [
        { cardId: 'JC125', count: 5 }, { cardId: 'TEST003', count: 1 },
      ] },
      matchedCount: 6, warnings: [],
    });
  });

  it('reports line numbers for unknown, ambiguous, unavailable and invalid entries', () => {
    const text = ['# 开头', '街头混混 ×2', '尚未开放', '世界地区', '未知内容', '无知路人×0', '无知路人 -2',
      '无知路人 1.5', '无知路人 x9007199254740992', '秘社：错误值', '核心：无知路人', 'JC125'].join('\n');
    const preview = previewDeckTextImport(text, catalog);
    expect(preview.matchedCount).toBe(1);
    expect(preview.warnings.map(({ code, line }) => [code, line])).toEqual([
      ['ambiguous', 2], ['unsupported', 3], ['unavailable', 4], ['unknown', 5], ['count', 6], ['count', 7],
      ['count', 8], ['count', 9], ['unknown', 10], ['core', 11],
    ]);
    expect(preview.warnings[0].message).toContain('JC084、TEST084');
    expect(preview.warnings[1]).toMatchObject({ cardId: 'TEST001', text: '尚未开放' });
  });

  it('uses printed-name copy limits across IDs and honors society exceptions', () => {
    const cards = 'jc084 x2\nTEST084*2\nJC084';
    const overLimit = previewDeckTextImport(cards, catalog);
    expect(overLimit.draft.cards).toEqual([{ cardId: 'JC084', count: 3 }, { cardId: 'TEST084', count: 2 }]);
    expect(overLimit.warnings).toEqual([expect.objectContaining({ code: 'copies', message: expect.stringContaining('合计 5 张') })]);
    const withSociety = previewDeckTextImport(`${cards}\n秘社：修格斯秘社\n核心: bq046`, catalog);
    expect(withSociety.matchedCount).toBe(5);
    expect(withSociety.warnings).toEqual([]);
  });

  it('handles empty inputs and all-unmatched inputs', () => {
    expect(previewDeckTextImport('\n事件\n---\n// 注释', catalog)).toMatchObject({ matchedCount: 0, warnings: [] });
    expect(previewDeckTextImport('未知内容', catalog)).toMatchObject({ matchedCount: 0, warnings: [{ code: 'unknown', line: 1 }] });
  });
});
