import { fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { DeckLibrary } from './DeckLibraryPanel';
import { createDeckDraft, decodeDeckCode, DECK_DRAFT_STORAGE_PREFIX, readDeckLibrary, removeDeckDraft, saveDeckDraft } from './deckLibrary';
import type { DeckCatalog } from './deckLibrary';

const catalog: DeckCatalog = {
  rulesVersion: 'rules-current', cardPoolVersion: 'pool-current', engineVersion: 'engine-current',
  deckBuildRules: { minimumCards: 50, serviceCardCapacity: 2048, societySupported: false },
  decks: [{ id: 'preset', name: '起步预组', description: '已有预组说明', cardCount: 50, cards: [{ cardId: 'JC125', count: 50 }] }],
  cards: [
    { id: 'JC125', name: '无知路人', kind: 'character', cost: 0, text: '已核实的规则文字', color: '中立', supported: true, deckCopyLimit: null },
    { id: 'yellow', name: '黄色角色', kind: 'character', cost: 1, text: '本地区', color: '黄', supported: true, deckCopyLimit: 3 },
    { id: 'green', name: '绿色事务', kind: 'spell', cost: 1, text: '选择目标', color: '绿', supported: true, deckCopyLimit: 3 },
    { id: 'world', name: '世界地区', kind: 'region', cost: 0, text: '地区规则', supported: true, deckCopyLimit: 3 },
    { id: 'pending', name: '未实现卡', kind: 'character', cost: 0, text: '', supported: false, deckCopyLimit: 3 },
  ],
};
beforeEach(() => localStorage.clear());
afterEach(() => localStorage.clear());

describe('local named deck editor', () => {
  it('previews pasted card text and loads matched entries as a new editable draft', () => {
    const select = vi.fn();
    const existing = { ...createDeckDraft(catalog), name: '已保存草稿' };
    expect(saveDeckDraft(existing)).toBeNull();
    render(<DeckLibrary catalog={catalog} onSelectDraft={select} />);
    fireEvent.click(screen.getByText('粘贴卡表文本导入', { selector: 'summary' }));
    fireEvent.change(screen.getByRole('textbox', { name: '卡表文本' }), {
      target: { value: '卡组名：论坛牌表\n角色 (20)\n无知路人 ×2\n未实现卡\n无法匹配' },
    });
    fireEvent.click(screen.getByRole('button', { name: '预览卡表' }));
    const preview = within(screen.getByRole('region', { name: '卡表文本导入预览' }));
    expect(preview.getByRole('status')).toHaveTextContent('已匹配 2 张（1 种）');
    expect(preview.getByRole('list', { name: '卡表导入提示' })).toHaveTextContent('第 4 行「未实现卡」');
    expect(preview.getByRole('list', { name: '卡表导入提示' })).toHaveTextContent('第 5 行「无法匹配」');
    const apply = preview.getByRole('button', { name: '将卡表载入新草稿' });
    const name = screen.getByRole('textbox', { name: '牌组名称' });
    fireEvent.change(name, { target: { value: '尚未保存' } });
    expect(apply).toBeDisabled();
    fireEvent.change(name, { target: { value: existing.name } });
    fireEvent.click(screen.getByRole('button', { name: '保存牌组' }));
    fireEvent.click(apply);
    expect(name).toHaveValue('论坛牌表');
    expect(screen.getByRole('spinbutton', { name: '无知路人（JC125）张数' })).toHaveValue(2);
    expect(readDeckLibrary().drafts.map(draft => draft.id)).toEqual([existing.id]);
    expect(select).not.toHaveBeenCalled();
    expect(screen.getByRole('button', { name: '保存并选择此牌组' })).toBeDisabled();
    fireEvent.change(screen.getByRole('textbox', { name: '卡表文本' }), { target: { value: '无法匹配' } });
    expect(screen.queryByRole('region', { name: '卡表文本导入预览' })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: '预览卡表' }));
    expect(screen.getByRole('button', { name: '将卡表载入新草稿' })).toBeDisabled();
  });

  it('imports only legal local codes as new drafts and copies without sharing metadata', async () => {
    const prompt = vi.spyOn(window, 'prompt').mockReturnValueOnce('HW1:::UNKNOWN*50').mockReturnValue('HW1:::JC125*50');
    const writeText = vi.fn().mockResolvedValue(undefined);
    vi.stubGlobal('navigator', { ...navigator, clipboard: { writeText } });
    try {
      render(<DeckLibrary catalog={catalog} />);
      const paste = screen.getByText('粘贴导入牌组码');
      fireEvent.click(paste);
      expect(screen.getByText(/未知卡牌「UNKNOWN」/)).toBeVisible();
      fireEvent.click(paste);
      expect(paste).toBeDisabled();
      expect(readDeckLibrary().drafts).toHaveLength(0);
      fireEvent.click(screen.getByText('复制牌组码'));
      expect(await screen.findByText('牌组码已复制。')).toBeVisible();
      expect(writeText).toHaveBeenCalledWith('HW1:::JC125*50');
    } finally { prompt.mockRestore(); vi.unstubAllGlobals(); }
  });
  it('rejects malformed or illegal lists', () => {
    for (const code of ['bad', 'HW1:::JC125*-1', 'HW1:::JC125*0', 'HW1:::JC125*25,JC125*25', 'HW1:::yellow*50', 'HW1:::JC125*49'])
      expect(() => decodeDeckCode(code, catalog)).toThrow();
  });
  it('copies a preset, names and saves it, reloads it, and selects a full public draft', () => {
    const select = vi.fn();
    const first = render(<DeckLibrary catalog={catalog} onSelectDraft={select} />);
    fireEvent.click(screen.getByRole('button', { name: '复制为草稿' }));
    fireEvent.change(screen.getByRole('textbox', { name: '牌组名称' }), { target: { value: '夜行者' } });
    fireEvent.click(screen.getByRole('button', { name: '保存牌组' }));
    const savedId = readDeckLibrary().drafts[0].id;
    expect(readDeckLibrary().drafts[0]).toMatchObject({ name: '夜行者', description: '已有预组说明', societyId: null, cards: [{ cardId: 'JC125', count: 50 }] });
    first.unmount();
    render(<DeckLibrary catalog={catalog} onSelectDraft={select} />);
    expect(screen.getByRole('textbox', { name: '牌组名称' })).toHaveValue('夜行者');
    fireEvent.click(screen.getByRole('button', { name: '保存并选择此牌组' }));
    expect(select).toHaveBeenCalledWith(expect.objectContaining({ id: savedId, name: '夜行者', engineVersion: 'engine-current', cards: [{ cardId: 'JC125', count: 50 }] }));
  });
  it('saves an incomplete draft while blocking selection, then filters and adjusts cards', () => {
    const select = vi.fn(); render(<DeckLibrary catalog={catalog} onSelectDraft={select} />);
    fireEvent.change(screen.getByRole('combobox', { name: '派系' }), { target: { value: 'green' } });
    fireEvent.change(screen.getByRole('combobox', { name: '卡牌类型' }), { target: { value: 'spell' } });
    expect(screen.queryByRole('button', { name: /添加 黄色角色/ })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: '添加 绿色事务（green）' }));
    expect(screen.getByRole('spinbutton', { name: '绿色事务（green）张数' })).toHaveValue(1);
    fireEvent.click(screen.getByRole('button', { name: '增加 绿色事务（green）' }));
    expect(screen.getByRole('spinbutton', { name: '绿色事务（green）张数' })).toHaveValue(2);
    fireEvent.click(screen.getByRole('button', { name: '保存牌组' }));
    expect(readDeckLibrary().drafts[0].cards).toEqual([{ cardId: 'green', count: 2 }]);
    expect(screen.getByRole('button', { name: '保存并选择此牌组' })).toBeDisabled();
    expect(screen.getByText(/还差 48 张/)).toBeInTheDocument(); expect(select).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button', { name: '移除 绿色事务（green）' }));
    expect(screen.queryByRole('spinbutton')).not.toBeInTheDocument();
  });
  it('copies a spell-containing preset, searches transactions, adds one, and selects the corrected deck', () => {
    const select = vi.fn();
    const withSpells = { ...catalog, decks: [{ ...catalog.decks[0], cards: [{ cardId: 'JC125', count: 48 }, { cardId: 'green', count: 2 }] }] };
    render(<DeckLibrary catalog={withSpells} onSelectDraft={select} />);
    fireEvent.click(screen.getByRole('button', { name: '复制为草稿' }));
    expect(screen.getByRole('button', { name: '保存并选择此牌组' })).toBeEnabled();
    fireEvent.change(screen.getByRole('combobox', { name: '卡牌类型' }), { target: { value: 'spell' } });
    expect(screen.getByRole('option', { name: '事务' })).toHaveValue('spell');
    fireEvent.change(screen.getByRole('searchbox', { name: '检索卡牌' }), { target: { value: 'green' } });
    fireEvent.click(screen.getByRole('button', { name: '添加 绿色事务（green）' }));
    fireEvent.change(screen.getByRole('spinbutton', { name: '无知路人（JC125）张数' }), { target: { value: '47' } });
    fireEvent.click(screen.getByRole('button', { name: '保存并选择此牌组' }));
    expect(select).toHaveBeenCalledWith(expect.objectContaining({ cards: expect.arrayContaining([{ cardId: 'JC125', count: 47 }, { cardId: 'green', count: 3 }]) }));
  });
  it('shows copy violations immediately and allows a draft to be saved for later correction', () => {
    render(<DeckLibrary catalog={catalog} onSelectDraft={vi.fn()} />);
    fireEvent.click(screen.getByRole('button', { name: '复制为草稿' }));
    fireEvent.click(screen.getByRole('button', { name: '添加 黄色角色（yellow）' }));
    fireEvent.change(screen.getByRole('spinbutton', { name: '黄色角色（yellow）张数' }), { target: { value: '4' } });
    expect(within(screen.getByRole('list', { name: '牌组校验问题' })).getByText(/黄色角色.*最多 3 张.*4 张/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: '保存牌组' }));
    expect(readDeckLibrary().drafts[0].cards).toContainEqual({ cardId: 'yellow', count: 4 });
    expect(screen.getByRole('button', { name: '保存并选择此牌组' })).toBeDisabled();
  });
  it('never enables adding regions or unsupported cards and searches only the supplied catalog', () => {
    render(<DeckLibrary catalog={catalog} onSelectDraft={vi.fn()} />);
    fireEvent.change(screen.getByRole('combobox', { name: '组牌准入' }), { target: { value: 'all' } });
    expect(screen.getByRole('button', { name: '添加 世界地区（world）' })).toBeDisabled();
    expect(screen.getByRole('button', { name: '添加 未实现卡（pending）' })).toBeDisabled();
    fireEvent.change(screen.getByRole('searchbox', { name: '检索卡牌' }), { target: { value: 'green' } });
    expect(screen.getByRole('button', { name: '添加 绿色事务（green）' })).toBeEnabled();
    expect(screen.queryByRole('button', { name: /添加 无知路人/ })).not.toBeInTheDocument();
    fireEvent.change(screen.getByRole('searchbox', { name: '检索卡牌' }), { target: { value: '未授权的研究卡' } });
    expect(screen.getByText(/没有符合筛选/)).toBeInTheDocument();
  });
  it('requires a new deck when a saved draft uses a retired engine', () => {
    const old = { ...createDeckDraft(catalog, catalog.decks[0]), engineVersion: 'old-engine' }; saveDeckDraft(old);
    render(<DeckLibrary catalog={catalog} onSelectDraft={vi.fn()} />);
    expect(screen.getByRole('button', { name: '保存并选择此牌组' })).toBeDisabled();
    expect(readDeckLibrary().drafts[0].engineVersion).toBe('old-engine');
    expect(screen.getByText('牌组版本不符，请按当前目录重新组牌。')).toBeInTheDocument();
  });
  it('recovers from corrupt storage and reports a failed save without selecting an unsaved draft', () => {
    localStorage.setItem(DECK_DRAFT_STORAGE_PREFIX + 'broken', '{broken');
    const first = render(<DeckLibrary catalog={catalog} />);
    expect(screen.getByRole('alert')).toHaveTextContent('格式损坏');
    expect(localStorage.getItem(DECK_DRAFT_STORAGE_PREFIX + 'broken')).toBe('{broken');
    first.unmount(); const select = vi.fn();
    const setItem = vi.fn(() => { throw new Error('quota'); });
    render(<DeckLibrary catalog={catalog} onSelectDraft={select} storage={{ getItem: () => null, key: () => null, length: 0, setItem }} />);
    fireEvent.click(screen.getByRole('button', { name: '复制为草稿' }));
    fireEvent.click(screen.getByRole('button', { name: '保存并选择此牌组' }));
    expect(screen.getByRole('alert')).toHaveTextContent('未能保存');
    expect(screen.getByRole('spinbutton', { name: '无知路人（JC125）张数' })).toHaveValue(50);
    expect(select).not.toHaveBeenCalled();
    expect(setItem).toHaveBeenCalledOnce();
  });
  it('keeps the deleted draft save-as action available after a real quota failure and allows retry', () => {
    const original = { ...createDeckDraft(catalog, catalog.decks[0]), name: 'original' }; saveDeckDraft(original);
    let quota = false;
    const setItem = vi.fn((key: string, value: string) => { if (quota) throw new Error('quota'); localStorage.setItem(key, value); });
    const storage = { get length() { return localStorage.length; }, key: (i: number) => localStorage.key(i), getItem: (key: string) => localStorage.getItem(key), setItem };
    render(<DeckLibrary catalog={catalog} storage={storage} />);
    expect(removeDeckDraft(original.id)).toBeNull();
    fireEvent.change(screen.getByRole('textbox', { name: '牌组名称' }), { target: { value: 'retained edits' } });
    fireEvent.click(screen.getByRole('button', { name: '保存牌组' }));
    expect(screen.getByRole('alert')).toHaveTextContent('已在另一页删除');
    quota = true;
    fireEvent.click(screen.getByRole('button', { name: '另存为新草稿' }));
    expect(setItem).toHaveBeenCalledOnce();
    expect(screen.getByRole('alert')).toHaveTextContent('未能保存');
    expect(screen.getByRole('button', { name: '另存为新草稿' })).toBeEnabled();
    expect(readDeckLibrary().drafts).toEqual([]);
    quota = false;
    fireEvent.click(screen.getByRole('button', { name: '另存为新草稿' }));
    expect(setItem).toHaveBeenCalledTimes(2);
    const copy = readDeckLibrary().drafts[0];
    expect(copy.id).not.toBe(original.id); expect(copy.name).toBe('retained edits'); expect(copy.cards).toEqual(original.cards);
    expect(screen.queryByRole('button', { name: '另存为新草稿' })).not.toBeInTheDocument();
  });
  it('retains a saved draft and permits a later deletion when writing its deletion marker fails', () => {
    const original = { ...createDeckDraft(catalog), name: 'preserved' }; saveDeckDraft(original);
    const setItem = vi.fn(() => { throw new Error('quota'); });
    const denied = { get length() { return localStorage.length; }, key: (i: number) => localStorage.key(i), getItem: (key: string) => localStorage.getItem(key), setItem };
    expect(removeDeckDraft(original.id, denied)).toContain('未能删除');
    expect(setItem).toHaveBeenCalledOnce(); expect(readDeckLibrary().drafts).toEqual([original]);
    expect(removeDeckDraft(original.id)).toBeNull(); expect(readDeckLibrary().drafts).toEqual([]);
  });
  it('does not certify custom decks when construction metadata is missing', () => {
    const legacy = { ...catalog, deckBuildRules: undefined, cards: catalog.cards.map(card => ({ ...card, deckCopyLimit: undefined })) };
    render(<DeckLibrary catalog={legacy} onSelectDraft={vi.fn()} />);
    fireEvent.click(screen.getByRole('button', { name: '复制为草稿' }));
    expect(screen.getByText(/缺少构筑规则元数据/)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '保存牌组' })).toBeEnabled();
    expect(screen.getByRole('button', { name: '保存并选择此牌组' })).toBeDisabled();
    expect(screen.queryByText(/同名最多 3 张，当前合计 50/)).not.toBeInTheDocument();
  });
});

it('finds emblem attachments by subtype even when the name is 方碑印记 and combines the shortcut with other filters', () => {
  const seal = {kind:'attachment', cost:2, text:'结附于本方秘社', supported:true, deckCopyLimit:3,subtypes:['徽章']};
  render(<DeckLibrary catalog={{...catalog,cards:[...catalog.cards,{...seal,id:'XQ39',name:'方碑印记',color:'黑'},
    {...seal,id:'JC025',name:'猎手论坛徽记',color:'绿'}]}} onSelectDraft={vi.fn()}/>);
  const search = screen.getByRole('searchbox');
  fireEvent.change(search,{target:{value:'徽记'}});
  expect(screen.getByText(/找到 2 种卡牌/)).toBeVisible();
  fireEvent.change(search,{target:{value:''}});
  const filter = screen.getByRole('button',{name:'徽记'});
  fireEvent.click(filter);
  expect(filter).toHaveAttribute('aria-pressed','true');
  expect(screen.getByText(/找到 2 种卡牌/)).toBeVisible();
  fireEvent.change(search,{target:{value:'方碑'}});
  expect(screen.getByText(/找到 1 种卡牌/)).toBeVisible();
  fireEvent.click(filter);
  expect(search).toHaveValue('方碑');
});

it('combines expansion and search, then resets both', () => {
  const bh = { ...catalog.cards[1], id: 'BH01' };
  render(<DeckLibrary catalog={{ ...catalog, cards: [...catalog.cards, bh] }} />);
  fireEvent.click(within(screen.getByRole('group', { name: '扩展包筛选' })).getByText('BH 霸权回响'));
  expect(screen.getByText(/找到 1 种卡牌/)).toBeInTheDocument();
  fireEvent.change(screen.getByRole('searchbox'), { target: { value: '无知' } });
  expect(screen.getByText(/没有符合筛选/)).toBeInTheDocument();
  fireEvent.click(screen.getByRole('button', { name: '重置筛选' }));
  expect(screen.getByText(/找到 4 种卡牌/)).toBeInTheDocument();
});
