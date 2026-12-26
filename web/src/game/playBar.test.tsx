import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { actionForRoom } from './api';
import { CardTile } from './CardTile';
import { Table } from './Table';
import { placeBar } from './PlayBar';
import { loyaltySymbols } from './SeatResources';
import { testCard, testCatalog, testView } from './testFixtures';
import type { View } from './types';

const hong = { index: 0, id: 'district', cardId: 'first', name: '香港', threshold: 3, points: 3, influence: [0,0], characters: [] };
const action = { id: 'a', label: '派遣 无知路人 → 香港', cardId: testCard.instanceId, kind: 'deploy', region: 0 };
const pass = { id: 'p', kind: 'pass', label: '让过' };
const view: View = { ...testView, status: 'playing', regions: [hong], legalActions: [action, pass], serverNowMs: 1000 };
const send = vi.fn();
const table = (state: View, auto = false) => <Table view={state} catalog={testCatalog} connection="online"
  busy={false} onAction={send} autoPassEnabled={auto}/>;
const click = (name: string | RegExp) => fireEvent.click(screen.getByRole('button', { name }));
const quick = () => within(screen.getByRole('complementary', {name:'就近操作'}));
const pick = (name: string | RegExp) => fireEvent.click(quick().getByRole('button', { name }));

beforeEach(() => {
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} });
  send.mockReset();
});
afterEach(() => { vi.unstubAllGlobals(); vi.useRealTimers(); sessionStorage.clear(); });

it.each([390, 1280])('offers only projected actions at %d, cancels and submits one exact destination', width => {
  vi.stubGlobal('innerWidth', width);
  const { container } = render(table(view));
  expect(screen.queryByLabelText('就近操作')).toBeNull();
  expect(screen.queryByRole('button', {name:'悔棋'})).toBeNull();
  click('查看无知路人');
  expect(quick().queryByText(/秘密派遣/)).toBeNull();
  pick('派遣 无知路人');
  expect(container.querySelector('[data-region-targeted=true]')).toHaveAccessibleName('地区 1 · 香港');
  click('查看地区1 香港');
  pick('取消');
  expect(send).not.toHaveBeenCalled();
  pick('派遣 无知路人');
  click('查看地区1 香港');
  expect(screen.getAllByRole('button',{name:/确认 · 派遣/})).toHaveLength(1);
  expect(screen.queryByRole('button',{name:'取消选目标'})).toBeNull();
  pick(/确认 · 派遣/);
  expect(send).toHaveBeenCalledExactlyOnceWith(action);
});

it('offers stack targets immediately in both desktop controls even with another action and a collapsed stack', () => {
  vi.stubGlobal('innerWidth', 1280);
  const spell = { ...testCard, kind: 'spell', name: '终止术' };
  const stack = ['底层', '堆顶'].map(label => ({ id: label, label, controller: 'p0' }));
  const plays = stack.map(({ id }) => ({ id, kind: 'play', label: '终止 → ' + id, targetId: id, cardId: spell.instanceId }));
  render(table({ ...view, hand: [spell], stack, legalActions: [...plays, { ...action, kind: 'asset', label: '建立资产' }] }));
  click('查看终止术');
  const side = within(screen.getByLabelText('选择堆叠中的目标', { selector: '.hg-response-layer > div' }));
  expect(side.getByRole('button', { name: /堆叠 · 底层/ })).toBeVisible();
  pick(/堆叠 · 堆顶/);
  expect(side.getByRole('button', { name: /堆叠 · 堆顶/ })).toHaveAttribute('aria-pressed', 'true');
  fireEvent.click(side.getByRole('button', { name: /堆叠 · 底层/ }));
  expect(quick().getByRole('button', { name: /堆叠 · 底层/ })).toHaveAttribute('aria-pressed', 'true');
  pick(/确认/);
  expect(send).toHaveBeenCalledExactlyOnceWith(plays[0]);
});

it('submits a staged stack choice from the PlayBar without offering an illegal top effect', () => {
  const stack = ['底层', '堆顶'].map(label => ({ id: label, label, controller: 'p0' }));
  const choice = { id: 'c', kind: 'actionDeclaration', title: '选择堆叠目标', description: '', playerId: 'p0',
    options: [{ id: '底层', label: '底层' }], min: 1, max: 1 };
  const choose = { id: 'a', kind: 'choose', label: '确认', choiceId: 'c' };
  render(table({ ...view, stack, pendingChoice: choice, legalActions: [choose] }));
  expect(quick().queryByRole('button', { name: /堆叠 · 堆顶/ })).toBeNull();
  pick(/堆叠 · 底层/);
  pick('确认选择');
  expect(send).toHaveBeenCalledExactlyOnceWith({ ...choose, selected: ['底层'] });
});

it('lets a ritual select just the projected player beside the card and still requires confirmation', () => {
  vi.stubGlobal('innerWidth', 390);
  const other = {...view.players[0], id:'p1', seat:1, team:1, name:'乙'};
  const ritual = {...testCard, kind:'spell', name:'阿塔玛斯奉献仪式', cardId:'JZ54', text:'快速行动：目标玩家牺牲一个角色。'};
  const legal = { id:'play', kind:'play', targetId:'p1', cardId:ritual.instanceId,
    abilityId:'sacrifice-player', label:'阿塔玛斯奉献仪式：快速行动 → 乙 [p1]' };
  const asset = { id:'build', kind:'asset', label:'建立资产', cardId:ritual.instanceId };
  render(table({...view, players:[...view.players,other], hand:[ritual], legalActions:[legal, asset, pass]}));
  click('查看阿塔玛斯奉献仪式');
  expect(quick().getByText(ritual.text)).toBeVisible();
  expect(screen.queryByRole('button', { name:'选择玩家乙' })).toBeNull();
  pick(/阿塔玛斯奉献仪式：快速行动/);
  expect(quick().queryByRole('button', { name:/自己/ })).toBeNull();
  expect(screen.getByRole('button', {name:'选择玩家乙'})).toBeVisible();
  pick('对方 · 乙');
  expect(quick().getByText(/没有正面角色/)).toBeVisible();
  expect(send).not.toHaveBeenCalled();
  pick('确认 · 阿塔玛斯奉献仪式：快速行动 → 乙（席位 2）');
  expect(send).toHaveBeenCalledExactlyOnceWith(legal);
});

it('aims the desktop arrow at the selected player button, clear of the asset strip', () => {
  vi.stubGlobal('innerWidth', 1280);
  const other = {...view.players[0], id:'p1', seat:1, team:1, name:'乙'};
  const call = {...action, kind:'play', label:'选择玩家 → 乙', targetId:'p1', region:undefined};
  const {container} = render(table({...view, players:[...view.players,other], legalActions:[call,pass]}));
  click('查看无知路人');
  pick('选择玩家');
  const player = screen.getByRole('button', {name:'选择玩家乙'});
  vi.spyOn(player, 'getBoundingClientRect').mockReturnValue(new DOMRect(52,100,128,28));
  vi.spyOn(player.closest('[data-player-zone]')!, 'getBoundingClientRect').mockReturnValue(new DOMRect(8,95,920,40));
  fireEvent.click(player);
  expect(container.querySelector('.hg-target-frame')).toHaveAttribute('width','140');
});

it('confirms a variable cost only within the legal range for that district', () => {
  const variable = { ...action, amount: 1, amountRange: { min: 1, max: 3 } };
  render(table({ ...view, legalActions: [variable, pass] }));
  click('查看无知路人');
  pick('派遣 无知路人');
  click('查看地区1 香港');
  const input = quick().getByRole('spinbutton', { name: '选择X' });
  fireEvent.change(input, { target: { value: '4' } });
  expect(quick().getByRole('button', { name: /确认 · 派遣/ })).toBeDisabled();
  fireEvent.change(input, { target: { value: '3' } });
  pick(/确认 · 派遣/);
  expect(send).toHaveBeenCalledExactlyOnceWith({ ...variable, amount: 3 });
});

it.each([390,1280])('uses one redraw panel, clears picks and submits once at %d', width => {
  vi.stubGlobal('innerWidth',width);
  const hand = [testCard, {...testCard, name:'第二张', instanceId:'second'}];
  const choice = {id:'m', kind:'mulligan', title:'一次再调度', description:'换牌', playerId:'p0',
    options:hand.map(card => ({id:card.instanceId, label:card.name, card})), min:0, max:2, allowDecline:true};
  const choose = {id:'pick', kind:'choose', label:'确认', choiceId:'m'};
  render(table({...view, hand, pendingChoice:choice, waitingChoice:choice, legalActions:[choose]}));
  expect(screen.queryByRole('dialog',{name:'待完成的选择'})).toBeNull();
  expect(quick().getByRole('button', {name:'保留全部手牌'})).toBeEnabled();
  click('查看无知路人');
  click('查看第二张');
  expect(quick().getByText('换掉 2 张')).toBeEnabled();
  pick('取消选择');
  expect(screen.getByRole('button',{name:'查看第二张'})).toHaveAttribute('aria-pressed','false');
  expect(send).not.toHaveBeenCalled();
  click('查看第二张');
  pick('换掉 1 张');
  expect(send).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({kind:'choose',choiceId:'m',selected:['second']}));
});

it('keeps a staged decision on the board, clears it without payment, then uses the normal chooser', () => {
  vi.stubGlobal('innerWidth', 390);
  const choice = {id:'c', kind:'actionDeclaration', title:'指定地区', description:'选择一个地区', playerId:'p0',
    options:[{id:'region:0',label:'香港'}],min:1,max:1};
  const choose = { id:'a',kind:'choose',label:'确认',choiceId:'c' };
  const {rerender} = render(table({...view,waitingChoice:{...choice,playerId:'p1'},legalActions:[]}));
  expect(screen.queryByLabelText('就近操作')).toBeNull();
  rerender(table({...view,pendingChoice:choice,waitingChoice:choice,legalActions:[choose]}));
  expect(quick().getByText('确认选择')).toBeDisabled();
  click('查看地区1 香港');
  pick('取消选择');
  expect(send).not.toHaveBeenCalled();
  click('查看地区1 香港');
  pick('确认选择');
  expect(send).toHaveBeenCalledWith(expect.objectContaining({kind:'choose',choiceId:'c',selected:['region:0']}));
});

it('mounts directly in a live response after a restore and never submits preview candidates', () => {
  vi.useFakeTimers();
  const state: View = {...view, version:8, practice:{branch:8,steps:[]}, legalActions:[pass],
    stack:[{id:'spell',label:'入场',controller:'p1'}], responseWindow:{id:'w',stackTopId:'spell',holderTeam:0,
      members:[{playerId:'p0',status:'undecided',deadlineMs:16000}], canBegin:true,
      previewSources:[{kind:'play',cardId:testCard.instanceId}]}};
  render(table(state, true));
  click('查看无知路人');
  expect(quick().queryByText(/派遣/)).toBeNull();
  act(()=>vi.advanceTimersByTime(1200));
  expect(send).not.toHaveBeenCalled();
  pick('连锁');
  expect(send).toHaveBeenCalledExactlyOnceWith({kind:'beginResponse',windowId:'w',intentId:expect.any(String)});
});

it('keeps the same server deadline while moving between response details and the card', () => {
  vi.useFakeTimers();
  vi.stubGlobal('innerWidth',390);
  const state: View = { ...view, legalActions:[pass], stack:[{id:'spell', label:'入场', controller:'p1'}],
    responseWindow:{id:'w', stackTopId:'spell', holderTeam:0, canBegin:true,
      members:[{playerId:'p0', status:'undecided', deadlineMs:16000}]} };
  render(table(state));
  expect(quick().getByText(/15 秒/)).toBeVisible();
  act(()=>vi.advanceTimersByTime(5100));
  pick('详情');
  click('收起响应窗口');
  expect(quick().getByText(/10 秒/)).toBeVisible();
  act(()=>vi.advanceTimersByTime(10000));
  expect(quick().getByRole('button',{name:'连锁'})).toBeDisabled();
  expect(send).not.toHaveBeenCalled();
});

it('links a public record to its own decision only, and requires a separate confirmation', () => {
  const log = [{version:1,text:'我方打出角色'},{version:1,text:'角色结算'},{version:2,text:'对方建立资产'}];
  const practice = {branch:0, steps:[{version:0,turn:1,label:'派遣 无知路人 → 香港'}]};
  render(table({...view, log, practice, version:2}));
  fireEvent.click(screen.getByText('记录 · 3'));
  expect(screen.getAllByRole('button', {name:/从这步悔棋/})).toHaveLength(1);
  click(/从这步悔棋 · 派遣/);
  expect(send).not.toHaveBeenCalled();
  expect(screen.getByRole('dialog', {name:'练习行动记录'})).toBeVisible();
  click('确认回到第 1 步之前');
  expect(send).toHaveBeenCalledExactlyOnceWith({ kind:'rewindPractice', step:0 });
});

it('stops automatic passing while looking for a practice decision in the public log', () => {
  vi.useFakeTimers();
  const practice = { branch:0, steps:[{version:0,turn:1,label:'保留手牌'}] };
  render(table({...view, version:2, log:[{version:1,text:'起手'}], practice, legalActions:[pass]}, true));
  const records = screen.getByText('记录 · 1').closest('details')!;
  records.open = true;
  fireEvent(records, new Event('toggle'));
  act(()=>vi.advanceTimersByTime(1000));
  expect(send).not.toHaveBeenCalled();
  records.open = false;
  fireEvent(records, new Event('toggle'));
  act(()=>vi.advanceTimersByTime(1000));
  expect(send).toHaveBeenCalledExactlyOnceWith(pass);
});

it('filters recorded passes without renumbering or keeping a hidden selection active', () => {
  const steps = [
    {version:1,turn:1,label:'让过',passed:true}, {version:3,turn:1,label:'建立资产'},
    {version:4,turn:1,label:'响应让过',passed:true}, {version:6,turn:2,label:'派遣角色'},
  ];
  render(table({...view, version:7, practice:{branch:0, steps}}));
  click('悔棋');
  const dialog = within(screen.getByRole('dialog', {name:'练习行动记录'}));
  expect(dialog.getByRole('button', {name:/响应让过/})).toBeDisabled();
  fireEvent.click(dialog.getByRole('checkbox', {name:/隐藏让过/}));
  expect(dialog.queryByText('响应让过')).toBeNull();
  expect(dialog.getByRole('button',{name:/确认回到/})).toBeDisabled();
  click(/2.*第 1 回合.*建立资产/);
  expect(dialog.getByRole('status')).toHaveTextContent('最近的 3 次决定');
  click('确认回到第 2 步之前');
  expect(send).toHaveBeenCalledExactlyOnceWith({kind:'rewindPractice', step:3});
});

it('invalidates a previous branch, its automatic pass, selection and local draft on rewind', () => {
  vi.useFakeTimers();
  const practice = { branch:0, steps:[{version:0,turn:1,label:'保留手牌'},{version:2,turn:1,label:'建立资产'}] };
  const state = {...view, version:4, practice, legalActions:[pass]};
  const {rerender} = render(table(state, true));
  click('悔棋');
  act(()=>vi.advanceTimersByTime(1000));
  expect(send).not.toHaveBeenCalled();
  click(/保留手牌/);
  rerender(table({...state,version:5},true));
  expect(screen.getByRole('button',{name:/确认回到/})).toBeDisabled();
  click(/保留手牌/);
  click('确认回到第 1 步之前');
  expect(send).toHaveBeenCalledExactlyOnceWith({kind:'rewindPractice',step:0});
  expect(actionForRoom(state,send.mock.calls[0][0])).toEqual({kind:'rewindPractice',step:0});
  rerender(table({...state,version:6,practice:{branch:6,steps:[]}},true));
  act(()=>vi.advanceTimersByTime(1200));
  expect(send).toHaveBeenCalledTimes(1);
  expect(screen.getByRole('switch',{name:'跳过无关'})).not.toBeChecked();
  expect(screen.getByRole('button',{name:'悔棋'})).toBeDisabled();
});

it('discards a selected target when the same choice ID occurs on a different branch', () => {
  const choice = {id:'same',kind:'target',title:'选区',description:'选择一个地区',playerId:'p0',
    options:[{id:'region:0',label:'香港'}], min:1,max:1};
  const state = {...view,pendingChoice:choice,legalActions:[{id:'c',kind:'choose',label:'确认',choiceId:'same'}]};
  const renderBranch = (branch:number) => table({...state,version:branch+1,practice:{branch,steps:[]}});
  const {rerender} = render(renderBranch(0));
  click('查看地区1 香港');
  expect(quick().getByText('确认选择')).toBeEnabled();
  rerender(renderBranch(3));
  expect(quick().getByText('确认选择')).toBeDisabled();
});

it('reads both public seats and distinguishes ready, exhausted and blanked emblems without assuming a legal activation', () => {
  const second={...view.players[0],id:'p1',team:1,seat:1,name:'乙'};
  const asset={...testCard,kind:'asset',cardId:undefined,instanceId:'red',name:'资产',color:'红',magic:'鲜血'};
  expect(loyaltySymbols([asset,{...asset,exhausted:true},{...asset,faceDown:true}])).toEqual([['红',2],['鲜血',2]]);
  const badge={...testCard,owner:'p1',controller:'p1',cardId:'JC053',name:'鸣钟教派徽记',instanceId:'emblem',
    kind:'attachment',hostId:'society',currentSubtypes:['徽章'],text:'快速行动'};
  const state = {...view,players:[view.players[0],second],assets:[asset,{...asset,instanceId:'blue',color:'蓝',owner:'p1',controller:'p1',exhausted:true}],
    societyZones:[{playerId:'p1',id:'society',card:null}]};
  const {rerender} = render(table({...state,attachments:[badge]}));
  expect(screen.getByLabelText('甲的资产忠诚 · 红1、鲜血1')).toBeVisible();
  expect(screen.getByLabelText('乙的资产忠诚 · 蓝1、鲜血1')).toBeVisible();
  expect(screen.getByRole('button',{name:'查看鸣钟教派徽记 · 未横置'})).toHaveAttribute('data-card-actionable','false');
  rerender(table({...state,attachments:[{...badge,exhausted:true}]}));
  expect(screen.getByRole('button',{name:'查看鸣钟教派徽记 · 已用'})).toHaveTextContent('↷');
  rerender(table({...state,attachments:[{...badge,text:''}]}));
  expect(screen.getByRole('button',{name:'查看鸣钟教派徽记 · 失效'})).toBeVisible();
});

it('keeps the hand and the entire status line clear beside a ready emblem', () => {
  const seat = { left: 8, right: 382, top: 582, bottom: 643 };
  const hand = { ...seat, top: 644, bottom: 789 };
  const source = { left: 81, right: 209, top: 610, bottom: 639 };
  const {y} = placeBar({ ...seat, top: 140, bottom: 789 }, source, { width: 372, height: 103 }, [], [seat, hand]);
  expect(y + 103).toBeLessThan(seat.top);
});

it.each([320,390,940])('places the controls clear of every district and inside a %d wide arena',width=>{
  const area={top:75,bottom:620,left:8,right:width-8};
  const districts=Array.from({length:3},(_,i)=>({left:i*width/3+8,right:(i+1)*width/3-8,top:255,bottom:372}));
  const bar={width:Math.min(290,width-16),height:87};
  const {x,y}=placeBar(area,districts[1],bar,districts);
  expect(x>=area.left && x+bar.width<=area.right && y>=area.top && y+bar.height<=area.bottom).toBe(true);
  expect(y+bar.height<=255 || y>=372).toBe(true);
});
const hunter = { id:'JC025', name:'猎手论坛徽记', cost:2, kind:'attachment', text:'寻找猎手牌', subtypes:['徽章'], loyalty:['绿色'],
  abilities:[{key:'search', timing:'fast' as const, triggered:false, label:'寻找猎手牌', costs:[{Assets:1},'ExhaustSource','SacrificeSource']}] };
const emblemCard = {...testCard, instanceId:'seal', cardId:hunter.id, name:hunter.name, kind:hunter.kind, text:hunter.text, cost:2};
const societyZones = [{id:'society:p0', playerId:'p0', card:null}];
const attached = {...emblemCard, hostId:'society:p0'};
const emblemTable = (state: View) => <Table view={state} catalog={{...testCatalog,cards:[...testCatalog.cards,hunter]}}
  connection="online" busy={false} onAction={send}/>;

it('shows the printed loyalty and current price, preselects only the sole own society, then waits', () => {
  const attach = {id:'at', kind:'play', cardId:'seal', targetId:'society:p0', abilityId:'attach', label:'猎手论坛徽记：结附指定宿主 → 甲的秘社'};
  const state = {...view, hand:[emblemCard], societyZones, legalActions:[attach,pass]};
  const {rerender} = render(emblemTable(state));
  click('查看猎手论坛徽记');
  expect(quick().getByText(/打出 2 费.*忠诚 绿色/)).toBeVisible();
  pick('打到秘社');
  expect(quick().getByText(/甲的秘社/)).toBeVisible();
  pick('取消');
  expect(send).not.toHaveBeenCalled();
  pick('打到秘社');
  pick(/确认 · 猎手论坛徽记/);
  expect(send).toHaveBeenCalledExactlyOnceWith(attach);
  rerender(emblemTable({...state,societyZones:[...societyZones,{id:'society:p2',playerId:'p2',card:null}],
    players:[...state.players,{...state.players[0],id:'p2',seat:2,name:'丙'}],
    legalActions:[attach,{...attach, id:'other', targetId:'society:p2', label:'猎手论坛徽记：结附指定宿主 → 丙的秘社'}]}));
  click('查看猎手论坛徽记');
  pick('打到秘社');
  expect(quick().queryByRole('button',{name:/确认 ·/})).toBeNull();
  click('选择丙的秘社');
  expect(quick().getByText(/丙的秘社/)).toBeVisible();
});

it('exposes only a preview until composing and confirms even untargeted sacrifice before paying', () => {
  const state:View = {...view, societyZones, attachments:[attached], stack:[{id:'s',label:'入场',controller:'p1'}],
    responseWindow:{id:'w',stackTopId:'s',holderTeam:0,canBegin:true,members:[{playerId:'p0',status:'undecided',deadlineMs:18000}],
      previewSources:[{kind:'activate',cardId:'seal',abilityId:'search'}]}, legalActions:[pass]};
  const {rerender} = render(emblemTable(state));
  click(/查看猎手论坛徽记 · 可连锁/);
  expect(quick().queryByRole('button',{name:/寻找猎手/})).toBeNull();
  expect(quick().getByText(/响应「入场」/)).toBeVisible();
  pick('连锁');
  expect(send).toHaveBeenCalledExactlyOnceWith({kind:'beginResponse',windowId:'w',intentId:expect.any(String)});
  send.mockReset();
  const search = {id:'find', kind:'activate',cardId:'seal',abilityId:'search',label:'猎手论坛徽记：寻找猎手牌'};
  const composing:View = {...state, responseWindow:{...state.responseWindow!,canBegin:false,
    myIntentId:'mine',members:[{playerId:'p0',status:'composing'}]},legalActions:[search]};
  rerender(emblemTable(composing));
  expect(screen.getByRole('button',{name:/查看猎手论坛徽记 · 可发动/})).toBeVisible();
  pick(/寻找猎手牌.*1 费.*横置此牌.*牺牲此牌/);
  expect(quick().getByText('确认牺牲')).toBeVisible();
  pick('取消');
  expect(send).not.toHaveBeenCalled();
  pick(/寻找猎手牌/);
  pick(/确认 · 猎手论坛徽记/);
  expect(send).toHaveBeenCalledExactlyOnceWith(search);
});

it('never invents a badge ability when the only projected action would consume the hand card as an asset', () => {
  const asset = {id:'fund',kind:'asset',cardId:'seal',label:'建立资产'};
  render(emblemTable({...view,hand:[emblemCard],societyZones,legalActions:[asset,pass]}));
  click('查看猎手论坛徽记');
  expect(quick().getByText(/只能建立资产/)).toBeVisible();
  expect(quick().queryByRole('button',{name:/打到秘社/})).toBeNull();
  expect(send).not.toHaveBeenCalled();
});

it('shows both the printed and discounted hand cost even when the new price is zero', () => {
  const discounted = {...testCard, cost:1, effectiveCost:0};
  const {container,unmount} = render(<CardTile astral="midnight" fan={0} card={discounted}/>);
  expect(container.querySelector('.astral-cost[data-adjusted] s')).toHaveTextContent('1');
  expect(container.querySelector('.astral-cost')?.lastChild?.textContent).toBe('0');
  expect(screen.getByRole('button')).toHaveAttribute('aria-description',expect.stringContaining('由 1 调整为 0'));
  unmount();
  render(table({...view,hand:[discounted]}));
  click('查看无知路人');
  expect(quick().getByText(/正面费用 1 → 0/)).toBeVisible();
});

it('keeps older decisions readable, only offers the last 60 actions and closes rewind at game end', () => {
  const steps = Array.from({length:61}, (_,version) => ({version,turn:1,label:'行动' + version}));
  const state = {...view,version:61,practice:{branch:0,steps}};
  const {rerender} = render(table(state));
  click('悔棋');
  expect(screen.getByRole('button',{name:/行动0/})).toBeDisabled();
  expect(screen.getByRole('button',{name:/行动1$/})).toBeEnabled();
  click('返回牌桌');
  rerender(table({...state,status:'finished'}));
  expect(screen.getByRole('button',{name:'悔棋'})).toBeDisabled();
});

it('hands a desktop choice to the drawer without losing the current selection', () => {
  vi.stubGlobal('innerWidth',1280);
  const choice = {id:'m',kind:'mulligan',title:'换牌',description:'换牌',playerId:'p0',
    options:[{id:testCard.instanceId,label:testCard.name,card:testCard}],min:0,max:1,allowDecline:true};
  render(table({...view,pendingChoice:choice,waitingChoice:choice,legalActions:[{id:'m',kind:'choose',choiceId:'m',label:'确认'}]}));
  click('查看无知路人');
  pick('详情');
  expect(screen.queryByLabelText('就近操作')).toBeNull();
  expect(screen.getByRole('dialog',{name:'待完成的选择'})).toHaveTextContent('已选 1 / 1');
  expect(send).not.toHaveBeenCalled();
});
