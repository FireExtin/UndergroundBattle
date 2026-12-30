import { fireEvent, render, screen, within } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { originalScanHash, publishedScanHash } from '../../../tools/cards/scan-hash.mjs';
import { catalog } from '../../../rust-game-wasm/tests/current-kernel.mjs';
import { ReadModal } from './ReadModal';
import { cardScanUrl } from './cardScans';

it("reads every printed field and the pinned original card face for the real region attachment", () => {
  const definition = catalog.cards.find(card => card.id === 'JC035');
  const card = { ...definition, cardId: definition.id, instanceId: 'reader', owner: 'p0', controller: 'p0' };
  expect(definition).toMatchObject({name:'传媒魔咒',cost:3,color:'蓝',loyalty:['蓝色'],magicIcon:'Mind',subtypes:['结界','媒体'],unique:false,temporaryIcons:{investigation:1,combat:0,influence:0}});
  render(<ReadModal card={card} definition={definition} viewerId='p0' onClose={vi.fn()}/>);
  const dialog=screen.getByRole('dialog');
  fireEvent.click(screen.getByRole('button', { name: '当前状态与文字' }));
  expect(dialog).toHaveTextContent('准备步骤');
  expect(dialog).toHaveTextContent('少于或等于三张');
  fireEvent.click(within(dialog).getByRole('button',{name:'原始牌面'}));
  expect(within(dialog).getByRole('img',{name:'传媒魔咒原始牌面'})).toHaveAttribute('src','/cards/JC035.jpg');
});

it("reads the complete original blue card and its water/compulsory text", () => {
  const definition = catalog.cards.find(card => card.id === 'JC041');
  const card = { ...definition, cardId: definition.id, instanceId: 'reader', owner: 'p0', controller: 'p0' };
  expect(definition).toMatchObject({name:'禁婆',cost:4,color:'蓝',loyalty:[],magicIcon:'Death',subtypes:['不死生物','尸鬼'],defense:1,unique:false,permanentIcons:{investigation:0,combat:1,influence:0},temporaryIcons:{investigation:0,combat:1,influence:1}});
  render(<ReadModal card={card} definition={definition} viewerId="p0" onClose={vi.fn()}/>);
  const dialog=screen.getByRole('dialog');
  fireEvent.click(screen.getByRole('button', { name: '当前状态与文字' }));
  expect(dialog).toHaveTextContent('水域地区');
  expect(dialog).toHaveTextContent('每位玩家各弃一张手牌');
  fireEvent.click(within(dialog).getByRole('button',{name:'原始牌面'}));
  expect(within(dialog).getByRole('img',{name:'禁婆原始牌面'})).toHaveAttribute('src','/cards/JC041.jpg');
});

it("reads the complete original JC094 face and standard local-other-sacrifice ability", () => {
  const definition = catalog.cards.find(card => card.id === 'JC094');
  expect(definition).toMatchObject({name:'威达的汀巴巴迪',subtitle:'巫毒大师',color:'黑',unique:true,cost:6,
    loyalty:['黑色','黑色','黑色'],magic:'死亡',defense:3,subtypes:['人类','法师','罪犯'],
    permanentIcons:{investigation:0,combat:0,influence:2},temporaryIcons:{investigation:3,combat:0,influence:0},keywords:[]});
  expect(definition.abilities).toMatchObject([{key:'jc094-local-sacrifice-destroy',timing:'standard',triggered:false}]);
  const original=readFileSync(resolve('../resource/ymsj-fun.github.io/cards/JC094 威达的汀巴巴迪.jpg'));
  expect(createHash('sha256').update(original).digest('hex')).toBe(originalScanHash('JC094'));
  expect(createHash('sha256').update(readFileSync(resolve('public/cards/JC094.jpg'))).digest('hex')).toBe(publishedScanHash('JC094'));
  expect(cardScanUrl('JC094')).toBe('/cards/JC094.jpg');
  render(<ReadModal card={{...definition,cardId:'JC094',instanceId:'read-jc094',owner:'p0',controller:'p0'}} definition={definition} viewerId="p0" onClose={vi.fn()}/>);
  fireEvent.click(screen.getByRole('button',{name:'原始牌面'}));
  expect(screen.getByRole('img',{name:'威达的汀巴巴迪原始牌面'})).toHaveAttribute('src','/cards/JC094.jpg');
});

it("pins the blue TEST image without granting formal admission", () => {
  const definition=catalog.cards.find(c=>c.id==='TEST034');
  expect(definition).toMatchObject({name:'兽性直觉',kind:'attachment',color:'蓝',cost:1,loyalty:['蓝色'],magic:'心灵',unique:false,supported:true,subtypes:['状态','超能力'],keywords:['非资产']});
  const source='resource/ymsj-fun.github.io/cards/TEST034 兽性直觉.jpg',original=readFileSync(resolve('..',source));
  const sha256=originalScanHash('TEST034');
  expect(createHash('sha256').update(original).digest('hex')).toBe(sha256);
  expect(createHash('sha256').update(readFileSync(resolve('public/cards/TEST034.jpg'))).digest('hex')).toBe(publishedScanHash('TEST034'));
  expect(JSON.parse(readFileSync(resolve('public/card-scans.json'))).TEST034).toMatchObject({url:'/cards/TEST034.jpg',source});
  expect(cardScanUrl('TEST034')).toBe('/cards/TEST034.jpg');
});

it("reads the complete pinned exposure-dependent public and slow WM023 face and paid exhaustion ability", () => {
  const definition = catalog.cards.find(card => card.id === 'WM023');
  expect(definition).toMatchObject({name:'尽职的珍珠',subtitle:'庄园仆役',color:'蓝',cost:4,loyalty:['蓝色'],unique:true,defense:1,
    subtypes:['人类','奴仆'],magic:'',keywords:['【暴露】公开','迟缓'],permanentIcons:{investigation:0,combat:0,influence:1},temporaryIcons:{investigation:0,combat:0,influence:0}});
  expect(definition.abilities).toMatchObject([{key:'wm023-unique-hand-entry',timing:'standard',triggered:false}]);
  const original=readFileSync(resolve('../resource/ymsj-fun.github.io/cards/WM023 尽职的珍珠.jpg'));
  expect(createHash('sha256').update(original).digest('hex')).toBe(originalScanHash('WM023'));
  expect(createHash('sha256').update(readFileSync(resolve('public/cards/WM023.jpg'))).digest('hex')).toBe(publishedScanHash('WM023'));
  expect(cardScanUrl('WM023')).toBe('/cards/WM023.jpg');
  render(<ReadModal card={{...definition,cardId:'WM023',instanceId:'read-wm023',owner:'p0',controller:'p0'}} definition={definition} viewerId="p0" onClose={vi.fn()}/>);
  fireEvent.click(screen.getByRole('button',{name:'原始牌面'}));
  expect(screen.getByRole('img',{name:'尽职的珍珠原始牌面'})).toHaveAttribute('src','/cards/WM023.jpg');
});

it("reads all four rules of the complete pinned WM038 face and its cult discount", () => {
  const definition = catalog.cards.find(card => card.id === 'WM038');
  expect(definition).toMatchObject({name:'信徒烙印',kind:'attachment',color:'红',cost:1,loyalty:['红色'],unique:false,subtypes:['纹身'],magic:'鲜血',keywords:[],permanentIcons:{investigation:0,combat:0,influence:0},temporaryIcons:{investigation:0,combat:0,influence:0}});
  expect(definition.defense).toBeNull();
  expect(definition.abilities).toHaveLength(3);
  const original=readFileSync(resolve('../resource/ymsj-fun.github.io/cards/WM038 信徒烙印.jpg'));
  expect(createHash('sha256').update(original).digest('hex')).toBe(originalScanHash('WM038'));
  expect(createHash('sha256').update(readFileSync(resolve('public/cards/WM038.jpg'))).digest('hex')).toBe(publishedScanHash('WM038'));
  expect(cardScanUrl('WM038')).toBe('/cards/WM038.jpg');
  render(<ReadModal card={{...definition,cardId:'WM038',instanceId:'read-wm038',owner:'p0',controller:'p0'}} definition={definition} viewerId="p0" onClose={vi.fn()}/>);
  fireEvent.click(screen.getByRole('button', { name: '当前状态与文字' }));
  expect(screen.getByRole('dialog')).toHaveTextContent('邪教徒');
  expect(screen.getByRole('dialog')).toHaveTextContent('下一张鸣钟教派牌');
  expect(screen.getByRole('dialog')).toHaveTextContent('时间标志');
  fireEvent.click(screen.getByRole('button',{name:'原始牌面'}));
  expect(screen.getByRole('img',{name:'信徒烙印原始牌面'})).toHaveAttribute('src','/cards/WM038.jpg');
});

it("reads the original WM056 and complete once-per-turn paid standard action", () => {
  const definition = catalog.cards.find(card => card.id === 'WM056');
  expect(definition).toMatchObject({name:'赃物贩子',color:'黑',cost:1,loyalty:['黑色'],defense:1,
    subtypes:['人类','罪犯','商人'],magic:'',unique:false,keywords:[],permanentIcons:{investigation:0,combat:0,influence:1},temporaryIcons:{investigation:0,combat:0,influence:0}});
  expect(definition.abilities).toMatchObject([{key:'wm056-adjacent-influence',timing:'standard',triggered:false}]);
  expect(definition.abilities[0].label).toContain('每回合一次');
  expect(definition.text).toBe('行动②：将相邻地区上的一个本方势力标志移动至本地区。该能力每回合只能发动一次。');
  const original=readFileSync(resolve('../resource/ymsj-fun.github.io/cards/WM056 赃物贩子.jpg'));
  expect(createHash('sha256').update(original).digest('hex')).toBe(originalScanHash('WM056'));
  expect(createHash('sha256').update(readFileSync(resolve('public/cards/WM056.jpg'))).digest('hex')).toBe(publishedScanHash('WM056'));
  expect(cardScanUrl('WM056')).toBe('/cards/WM056.jpg');
  render(<ReadModal card={{...definition,cardId:'WM056',instanceId:'read-wm056',owner:'p0',controller:'p0'}} definition={definition} viewerId="p0" onClose={vi.fn()}/>);
  fireEvent.click(screen.getByRole('button',{name:'原始牌面'}));
  expect(screen.getByRole('img',{name:'赃物贩子原始牌面'})).toHaveAttribute('src','/cards/WM056.jpg');
});

it("shows the complete printed XQ23 and its actual original scan before it becomes an asset", () => {
  const definition = catalog.cards.find(card => card.id === 'XQ23');
  const card = { ...definition, cardId: definition.id, instanceId: 'reader', owner: 'p0', controller: 'p0' };
  expect(definition).toMatchObject({name:'谨慎的办事员',cost:1,color:'灰',loyalty:['灰色'],magicIcon:'None',subtypes:['人类','文员'],defense:1,unique:false,permanentIcons:{investigation:0,combat:0,influence:1}});
  render(<ReadModal card={card} definition={definition} viewerId='p0' onClose={vi.fn()}/>);
  const dialog=screen.getByRole('dialog');
  fireEvent.click(screen.getByRole('button', { name: '当前状态与文字' }));
  expect(dialog).toHaveTextContent('公开');
  expect(dialog).toHaveTextContent('撤回');
  expect(dialog).toHaveTextContent('拥有者手上');
  expect(dialog).toHaveTextContent('资产区');
  fireEvent.click(within(dialog).getByRole('button',{name:'原始牌面'}));
  expect(within(dialog).getByRole('img',{name:'谨慎的办事员原始牌面'})).toHaveAttribute('src','/cards/XQ23.jpg');
});

it("reads the complete pinned XQ25 face with original temporary investigation and no invented tapping ability", () => {
  const definition = catalog.cards.find(card => card.id === 'XQ25');
  expect(definition).toMatchObject({name:'监控探头',kind:'attachment',color:'灰',cost:2,loyalty:['灰色','灰色'],unique:false,
    subtypes:['设施'],magic:'',keywords:[],permanentIcons:{investigation:0,combat:0,influence:0},temporaryIcons:{investigation:1,combat:0,influence:0}});
  expect(definition.defense).toBeNull();
  expect(definition.abilities).toMatchObject([{key:'xq25-attach-region',timing:'standard',triggered:false}]);
  expect(definition.abilities).toHaveLength(1);
  const original=readFileSync(resolve('../resource/ymsj-fun.github.io/cards/XQ25 监控探头.jpg'));
  expect(createHash('sha256').update(original).digest('hex')).toBe(originalScanHash('XQ25'));
  expect(createHash('sha256').update(readFileSync(resolve('public/cards/XQ25.jpg'))).digest('hex')).toBe(publishedScanHash('XQ25'));
  expect(cardScanUrl('XQ25')).toBe('/cards/XQ25.jpg');
  render(<ReadModal card={{...definition,cardId:'XQ25',instanceId:'read-xq25',owner:'p0',controller:'p0'}} definition={definition} viewerId="p0" onClose={vi.fn()}/>);
  fireEvent.click(screen.getByRole('button', { name: '当前状态与文字' }));
  expect(screen.getByRole('dialog')).toHaveTextContent('未横置');
  expect(screen.getByRole('dialog')).toHaveTextContent('额外增加1');
  fireEvent.click(screen.getByRole('button',{name:'原始牌面'}));
  expect(screen.getByRole('img',{name:'监控探头原始牌面'})).toHaveAttribute('src','/cards/XQ25.jpg');
});

it('keeps both printed abilities, separate permanent/temporary combat icons and original scan readable',()=>{
  const d=catalog.cards.find(c=>c.id==='JC054');expect(d.abilities).toHaveLength(2);expect(d.abilities.every(a=>a.triggered)).toBe(true);
  expect(d.permanentIcons.combat).toBe(1);expect(d.temporaryIcons.combat).toBe(1);
  const card={instanceId:'jc054-reader',cardId:d.id,name:d.name,kind:d.kind,owner:'p0',controller:'p0',faceDown:false,exhausted:false};
  render(<ReadModal card={card} definition={d} viewerId="p0" onClose={vi.fn()}/>);
  fireEvent.click(screen.getByRole('button', { name: '当前状态与文字' }));
  const dialog=screen.getByRole('dialog');expect(dialog).toHaveTextContent('潜伏强制触发');expect(dialog).toHaveTextContent('结束步骤强制触发');
  fireEvent.click(within(dialog).getByRole('button',{name:'原始牌面'}));
  expect(screen.getByRole('img',{name:'蒙古死亡蠕虫原始牌面'})).toHaveAttribute('src','/cards/JC054.jpg');
});

it('the complete JZ46 face retains its region host, loyalty, domain, permanent influence and pinned original',()=>{
  const definition=catalog.cards.find(c=>c.id==='JZ46');
  expect(definition).toMatchObject({cost:2,color:'灰',loyalty:['灰色'],magic:'神圣',permanentIcons:{influence:1},supported:true});
  const card={instanceId:'art-only',cardId:'JZ46',name:definition.name,kind:'attachment',owner:'p0',controller:'p0',exhausted:false,faceDown:false};
  render(<ReadModal card={card} definition={definition} viewerId="p0" onClose={vi.fn()}/>);
  fireEvent.click(screen.getByRole('button', { name: '当前状态与文字' }));
  expect(screen.getByRole('dialog')).toHaveTextContent('检视');
  expect(screen.getByLabelText('图标：调查0，战斗0，势力1')).toBeVisible();
  fireEvent.click(screen.getByRole('button',{name:'原始牌面'}));
  expect(screen.getByRole('img',{name:'狴犴铜雕原始牌面'})).toHaveAttribute('src','/cards/JZ46.jpg');
});

it('the entire original transaction remains readable with cost, black loyalty and pinned art',()=>{
 const definition=catalog.cards.find(c=>c.id==='WM062');
 expect(definition).toMatchObject({kind:'spell',cost:2,color:'黑',loyalty:['黑色'],supported:true});
 expect(definition.subtypes).toEqual(['阴谋']);
 const card={instanceId:'read-art',cardId:'WM062',name:'跑路',kind:'spell',owner:'p0',controller:'p0',exhausted:false,faceDown:false};
 render(<ReadModal card={card} definition={definition} viewerId="p0" onClose={vi.fn()}/>);
 fireEvent.click(screen.getByRole('button', { name: '当前状态与文字' }));
 expect(screen.getByRole('dialog')).toHaveTextContent('相邻地区');
 fireEvent.click(screen.getByRole('button',{name:'原始牌面'}));
 expect(screen.getByRole('img',{name:'跑路原始牌面'})).toHaveAttribute('src','/cards/WM062.jpg');
});

it('reads the published BQ063 scan', () => {
  const source='resource/ymsj-fun.github.io/cards/BQ063 神话威严.jpg',original=readFileSync(resolve('..',source)),sha256=originalScanHash('BQ063');
  expect(createHash('sha256').update(original).digest('hex')).toBe(sha256);
  expect(createHash('sha256').update(readFileSync(resolve('public/cards/BQ063.jpg'))).digest('hex')).toBe(publishedScanHash('BQ063'));
  expect(JSON.parse(readFileSync(resolve('public/card-scans.json'))).BQ063).toMatchObject({url:'/cards/BQ063.jpg',source});
  expect(cardScanUrl('BQ063')).toBe('/cards/BQ063.jpg');
});
