import { useState } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { Matrix4, PerspectiveCamera } from 'three';
import raw from '../../../rust-game/data/cards.json';
import { aim, cityLayout, cityMood, cornersOf, effectTargets, faceOf, handLayout, project, rankLayout,
  scaleAt, seated, tablePoint, type BoardSize } from './astralLayout';
import { arrangePreview, AstralPreview } from './AstralPreview';
import * as api from './api';
import { CardTile } from './CardTile';
import { Table, type Surface } from './Table';
import { testCard, testCatalog } from './testFixtures';
import type { Catalog } from './types';

const catalog:Catalog={...testCatalog,cards:raw.cards as Catalog['cards']};
const small={width:312,height:440,fieldTop:60,fieldHeight:242,handTop:333,handHeight:107};
const large={width:1180,height:830,fieldTop:34,fieldHeight:584,handTop:654,handHeight:176};

describe.each([small,large])('table at $width px',(size:BoardSize)=>{
  it('projects the same seat on screen after orbiting, for both picking and drawing',()=>{
    const camera=new PerspectiveCamera(33,1,1);
    for(const lens of [seated,{pitch:.6,yaw:-.4},{pitch:1.35,yaw:.35}]){
      aim(camera,size,lens);
      for(const {x,y} of [{x:32,y:64},{x:size.width-32,y:size.height-50}]){
        const point=tablePoint(camera,size,x,y,7);
        expect(project(camera,size,point).x).toBeCloseTo(x);
        expect(project(camera,size,point).y).toBeCloseTo(y);
        const s=scaleAt(camera,size,point);
        const matrix=new Matrix4().compose(point,camera.quaternion,point.clone().set(12*s,20*s,1));
        const [a,,c]=cornersOf(camera,size,matrix);
        expect(a.x).toBeCloseTo(x-6);expect(c.y).toBeCloseTo(y+10);
      }
    }
  });
  it('keeps all ranks, including a crowded five-city table, inside each lane',()=>{
    for(const count of [1,3,5]){
      const city=cityLayout(size,0,count,count===1);
      expect(city.diameter).toBeLessThan(city.lane);
      for(const yours of [false,true])for(const n of [1,3,7])for(let i=0;i<n;i++){
        const row=rankLayout(size,city.lane,n,yours,i,city.flanks);
        expect(row.x-row.width*.5).toBeGreaterThanOrEqual(0);
        expect(row.x+row.width*.5).toBeLessThanOrEqual(city.lane);
        expect(row.y-row.height*.5).toBeGreaterThan(size.fieldTop);
        expect(row.y+row.height*.5).toBeLessThan(size.fieldTop+size.fieldHeight);
      }
    }
  });
  it('leaves the outside costs on screen for a fanned hand',()=>{
    for(const n of [1,6,12])for(let i=0;i<n;i++){
      const fan=handLayout(size,i,n);
      expect(fan.x-fan.width/2).toBeGreaterThan(10);
      expect(fan.x+fan.width/2).toBeLessThan(size.width-10);
      expect(fan.y+fan.height/2).toBeLessThanOrEqual(size.height);
      expect(fan.spacing).toBeGreaterThan(0);
      if (n === 6) expect(fan.spacing + .01).toBeGreaterThanOrEqual(fan.width);
    }
  });
});

it('keeps buried faces and their print off the surface even for the controller',()=>{
  const secret={...testCard,faceDown:true};
  expect(faceOf(testCard)).toBeTruthy();
  expect(faceOf(secret)).toBeUndefined();
  expect(faceOf({...testCard,kind:'asset'})).toBeTruthy();
  const {container}=render(<CardTile astral compact card={secret} viewerId={secret.controller} />);
  expect(container.querySelector('.astral-face')).toHaveTextContent('暗藏者');
  expect(container.querySelector('.astral-face')).not.toHaveTextContent(testCard.name);
  expect(container.querySelector('img,.astral-defense')).toBeNull();
});

it('tracks the visible destinations of the current effect and does not point at missing pieces',()=>{
  const dest={label:'A',kind:'character',valid:true,status:'valid' as const,instanceId:'x'};
  const effect={id:'2',label:'效果',controller:'p',targetId:'gone'};
  expect([...effectTargets({...effect,region:2,targetSummaries:[dest,dest,{...dest,instanceId:'gone',status:'missing'}]})])
    .toEqual(['x','region:2']);
  expect([...effectTargets({...effect,targetId:'p1'})]).toEqual(['p1']);
  expect(cityMood(2,1,3,false)).toMatchObject({near:true,contested:true});
  expect(cityMood(2,1,3,true)).toMatchObject({near:false,contested:false});
});

it('places, reveals and returns a trial card without a live seat or any skill resolution',()=>{
  const start=arrangePreview(catalog,5,[]);
  const [initial]=start.regions;
  const place=start.legalActions.find(a=>a.kind==='conceal'&&a.cardId==='JC044'&&a.region===0)!;
  const secret=arrangePreview(catalog,5,[place]);
  expect(secret.hand).toHaveLength(start.hand.length-1);
  expect(secret.regions[0].iconsByTeam).toEqual(initial.iconsByTeam);
  const reveal=secret.legalActions.find(a=>a.kind==='reveal'&&a.cardId===place.cardId)!;
  expect(reveal.region).toBeUndefined();
  const open=arrangePreview(catalog,5,[place,reveal]);
  expect(open.regions[0].iconsByTeam![0].combat).toBe(initial.iconsByTeam![0].combat+1);
  const back=open.legalActions.find(a=>a.kind==='return'&&a.cardId===place.cardId)!;
  expect(arrangePreview(catalog,5,[place,reveal,back]).hand).toEqual(start.hand);
});

const mockBoard=vi.hoisted(()=>({update:vi.fn(),dispose:vi.fn(),cameraMode:vi.fn()}));
vi.mock('./astralScene',()=>({makeBoard:()=>mockBoard}));
vi.mock('./CityScene',()=>({CityAir:()=>null,lookAround:vi.fn()}));
afterEach(()=>{
  vi.unstubAllGlobals();
  localStorage.removeItem('hegemony.board');
  localStorage.removeItem('hegemony.motion');
});
it('lets the player inspect one city then restore all and switch surfaces without submitting a move',async()=>{
  vi.stubGlobal('ResizeObserver',class { observe() {} disconnect() {} });
  vi.stubGlobal('CanvasRenderingContext2D',class {});
  const submit=vi.fn();
  localStorage.setItem('hegemony.board','classic');
  function Trial(){
    const [surface,setSurface]=useState<Surface>('astral');
    return <Table preview={{surface,setSurface}} view={arrangePreview(catalog,3,[])} catalog={catalog} busy={false} connection="online" onAction={submit}/>;
  }
  render(<Trial/>);
  await waitFor(()=>expect(mockBoard.update).toHaveBeenCalled());
  const click=(name:string)=>fireEvent.click(screen.getByRole('button',{name}));
  click('聚焦京都');
  expect(document.querySelectorAll('.hg-region')).toHaveLength(1);
  click('下一座城市');
  expect(mockBoard.update.mock.lastCall![0].focus).toBe(2);
  click('全场');
  expect(document.querySelectorAll('.hg-region')).toHaveLength(3);
  const finish=screen.getByRole('combobox',{name:'牌桌风格'});
  fireEvent.change(finish,{target:{value:'midnight'}});
  expect(mockBoard.dispose).toHaveBeenCalled();
  expect(document.querySelector('main')).toHaveAttribute('data-surface','midnight');
  fireEvent.change(finish,{target:{value:'classic'}});
  expect(document.querySelector('canvas.astral-board')).toBeNull();
  expect(localStorage.getItem('hegemony.board')).toBe('classic');
  expect(submit).not.toHaveBeenCalled();
});

it.each([[null,'midnight'],['astral','astral'],['classic','classic']] as const)(
  'opens the live table with preference %s and saves only explicit switches',(saved,expected)=>{
    vi.stubGlobal('ResizeObserver',class { observe() {} disconnect() {} });
    vi.stubGlobal('CanvasRenderingContext2D',class {});
    if(saved)localStorage.setItem('hegemony.board',saved);
    const submit=vi.fn();
    render(<Table view={arrangePreview(catalog,3,[])} catalog={catalog} busy={false} connection="online" onAction={submit}/>);
    const select=screen.getByRole('combobox',{name:'牌桌风格'});
    expect(select).toHaveValue(expected);
    expect(localStorage.getItem('hegemony.board')).toBe(saved);
    const next=saved==='astral'?'midnight':'astral';
    fireEvent.change(select,{target:{value:next}});
    expect(localStorage.getItem('hegemony.board')).toBe(next);
    expect(submit).not.toHaveBeenCalled();
  });

it('compares the selected hand cost with available resources without overriding a legal play',()=>{
  vi.stubGlobal('ResizeObserver',class { observe() {} disconnect() {} });
  vi.stubGlobal('CanvasRenderingContext2D',class {});
  const game=arrangePreview(catalog,3,[]);
  const card=game.hand.find(c=>c.cardId==='JZ64')!;
  const asset={id:'asset',kind:'asset',label:'建立资产',cardId:card.instanceId};
  const table=(canPlay:boolean)=><Table view={{...game,legalActions:canPlay?[asset,...game.legalActions]:[asset]}}
    catalog={catalog} busy={false} connection="online" onAction={vi.fn()}/>;
  const {rerender}=render(table(false));
  fireEvent.click(screen.getByRole('button',{name:'查看幽灵鲸'}));
  expect(screen.getByText('正面费用 5 · 当前可用 0')).toBeInTheDocument();
  rerender(table(true));
  expect(screen.queryByText(/正面费用/)).toBeNull();
});

it('uncovers the hand after closing a midnight card on a phone without dismissing a response',()=>{
  vi.stubGlobal('ResizeObserver',class { observe() {} disconnect() {} });
  vi.stubGlobal('CanvasRenderingContext2D',class {});
  vi.stubGlobal('innerWidth',390);
  const game=arrangePreview(catalog,3,[]);
  const submit=vi.fn();
  const table=(respond:boolean)=><Table view={{...game,stack:respond?[{id:'e',label:'效果',controller:'rival'}]:[]}}
    catalog={catalog} busy={false} connection="online" onAction={submit}/>;
  const {rerender}=render(table(false));
  const click=(name:string)=>fireEvent.click(screen.getByRole('button',{name}));
  click('查看幽灵鲸');
  click('详情');
  click('关闭卡牌详情');
  expect(screen.getByRole('button',{name:'展开行动栏'})).toHaveAttribute('aria-expanded','false');
  rerender(table(true));
  click('查看幽灵鲸');
  click('详情');
  click('关闭卡牌详情');
  expect(screen.getByRole('button',{name:'收起响应窗口'})).toHaveAttribute('aria-expanded','true');
  expect(submit).not.toHaveBeenCalled();
});

it('distinguishes passing once with options from the only legal move when folded',()=>{
  vi.stubGlobal('ResizeObserver',class { observe() {} disconnect() {} });
  vi.stubGlobal('CanvasRenderingContext2D',class {});
  vi.stubGlobal('innerWidth',390);
  const submit=vi.fn();
  const action={id:'p',kind:'pass',label:'让过'};
  const game=arrangePreview(catalog,3,[]);
  const renderTable=(solo:boolean,busy=false)=><Table catalog={catalog} connection="online" busy={busy} onAction={submit}
    view={{...game,legalActions:solo?[action]:[action,...game.legalActions]}}/>;
  const {rerender}=render(renderTable(false));
  expect(screen.queryByRole('button',{name:'让过'})).toBeNull();
  expect(screen.getByRole('button',{name:'本次让过'})).toBeEnabled();
  rerender(renderTable(true,true));
  expect(screen.getByRole('button',{name:'让过'})).toBeDisabled();
  rerender(renderTable(true));
  expect(submit).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole('button',{name:'让过'}));
  fireEvent.click(screen.getByRole('button',{name:'确认让过'}));
  expect(submit).toHaveBeenCalledExactlyOnceWith(action);
});

it('shows the remaining defense on open midnight characters, independently of shields and wounds',()=>{
  const actor={...testCard,defense:3,damage:1,shield:2,wounds:1};
  const {container,rerender}=render(<CardTile astral="midnight" fan={0} card={actor}/>);
  const badge=()=>container.querySelector('.astral-defense');
  expect(badge()).toHaveTextContent('2');
  expect(screen.getByRole('button')).toHaveAccessibleDescription('剩余防御 2，已受伤害 1');
  rerender(<CardTile astral="midnight" compact card={actor}/>);
  expect(badge()).toHaveAttribute('data-hit','true');
  expect(container.querySelector('.astral-counters')).toHaveTextContent('盾2 伤1');
  rerender(<CardTile astral="midnight" compact card={{...actor,damage:4}}/>);
  expect(badge()).toHaveTextContent('0');
  rerender(<CardTile astral="midnight" compact card={{...actor,faceDown:true}}/>);
  expect(badge()).toBeNull();
  expect(container.querySelector('.astral-counters')).toBeNull();
  rerender(<CardTile astral="midnight" fan={1} card={{...actor,kind:'spell'}}/>);
  expect(badge()).toBeNull();
  rerender(<CardTile astral fan={1} card={actor}/>);
  expect(badge()).toBeNull();
});

it('allows placement on a seventh task district while Kyoto holds a hidden card and six open characters',()=>{
  const seven=arrangePreview(catalog,7,[]);
  expect(seven.regions.slice(5).map(r=>[r.cardId,r.index,r.threshold])).toEqual([['BQ112',5,4],['BQ114',6,4]]);
  expect(seven.regions[1].characters.filter(c=>c.controller==='you')).toHaveLength(7);
  expect(seven.regions[1].characters.filter(c=>c.faceDown)).toHaveLength(1);
  const place=seven.legalActions.find(a=>a.cardId==='JZ64'&&a.region===6&&a.kind==='deploy')!;
  const next=arrangePreview(catalog,7,[place]);
  expect(next.regions[6].characters.at(-1)).toMatchObject({region:6,cardId:'JZ64',faceDown:false});
  const back=next.legalActions.find(a=>a.kind==='return'&&a.cardId===place.cardId)!;
  expect(arrangePreview(catalog,7,[place,back]).hand).toEqual(seven.hand);
});

it('opens a crowded side or a folded effect stack without resolving anything on a phone',async()=>{
  vi.stubGlobal('ResizeObserver',class { observe() {} disconnect() {} });
  vi.stubGlobal('CanvasRenderingContext2D',class {});
  vi.stubGlobal('innerWidth',390);
  localStorage.setItem('hegemony.motion','off');
  const game=arrangePreview(catalog,7,[]);
  const submit=vi.fn();
  const stack=['最先打出','第二张','堆顶技能'].map((label,i)=>({id:''+i,controller:'rival',label}));
  const {container}=render(<Table view={{...game,stack}} catalog={catalog} busy={false} connection="online" onAction={submit}/>);
  const click=(name:string)=>fireEvent.click(screen.getByRole('button',{name}));
  const open=await screen.findByRole('button',{name:'展开京都我方7张角色牌'});
  expect(open.closest('.hg-region-side')).toHaveAttribute('data-side','mine');
  expect(screen.getAllByTitle('任务地区')).toHaveLength(2);
  click('查看地区6 冰封古陵寝');
  expect(screen.getByText(/任务地区，赢取效果见牌文/)).toBeInTheDocument();
  expect(screen.queryByText(/赢得后 0 分/)).toBeNull();
  click('关闭卡牌详情');
  click('▷ 动效已关');
  expect(localStorage.getItem('hegemony.motion')).toBe('normal');
  fireEvent.click(open);
  expect(container.querySelectorAll('.hg-region')).toHaveLength(1);
  click('全场');
  expect(container.querySelectorAll('.hg-region')).toHaveLength(7);
  click('查看堆叠，3 层待结算');
  expect(container.querySelector('details.hg-stack')).toHaveProperty('open',true);
  expect(container.querySelector('.hg-stack ol')).toHaveAttribute('start','2');
  expect([...container.querySelectorAll('.hg-stack ol > li > strong')].map(el=>el.textContent)).toEqual(['第二张','最先打出']);
  expect(submit).not.toHaveBeenCalled();
});

it('folds idle instructions when a desktop shrinks, keeping an open inspection intact',()=>{
  vi.stubGlobal('ResizeObserver',class { observe() {} disconnect() {} });
  vi.stubGlobal('CanvasRenderingContext2D',class {});
  const query=Object.assign(new EventTarget(),{matches:false});
  vi.stubGlobal('matchMedia',()=>query);
  vi.stubGlobal('innerWidth',1170);
  render(<Table view={arrangePreview(catalog,3,[])} catalog={catalog} busy={false} connection="online" onAction={vi.fn()}/>);
  expect(screen.getByRole('button',{name:'收起行动栏'})).toBeInTheDocument();
  query.matches=true;
  act(()=>{query.dispatchEvent(new Event('change'))});
  expect(screen.getByRole('button',{name:'展开行动栏'})).toBeInTheDocument();
  fireEvent.click(screen.getByRole('button',{name:'查看幽灵鲸'}));
  act(()=>{query.dispatchEvent(new Event('change'))});
  expect(screen.getByRole('complementary',{name:'就近操作'})).toBeInTheDocument();
  fireEvent.click(screen.getByRole('button',{name:'详情'}));
  expect(screen.getByRole('button',{name:'关闭卡牌详情'})).toBeInTheDocument();
});

it('returns from both demos to the same seven-district arrangement and original motion preference',async()=>{
  vi.stubGlobal('ResizeObserver',class { observe() {} disconnect() {} });
  vi.stubGlobal('CanvasRenderingContext2D',class {});
  const ready=Promise.resolve(catalog);
  const fetch=vi.spyOn(api,'getCatalog').mockReturnValue(ready);
  const start=location.href;
  try{
    history.replaceState(null,'','?table=midnight&districts=7');
    const {container}=render(<AstralPreview initial="midnight"/>);
    await act(async()=>{await ready});
    const layout=screen.getByRole('combobox',{name:'试桌布局'});
    fireEvent.click(screen.getByRole('button',{name:'查看引路仙子'}));
    fireEvent.click(screen.getByRole('button',{name:'收回手牌'}));
    expect(container.querySelectorAll('.hg-hand .hg-card')).toHaveLength(7);
    fireEvent.change(layout,{target:{value:'stack'}});
    expect(location.search).toContain('demo=stack');
    fireEvent.click(screen.getByRole('button',{name:'查看堆叠，3 层待结算'}));
    expect(container.querySelector('.hg-stack ol')).toHaveTextContent(/京都的响应.*伦敦的行动/);
    expect(container.querySelectorAll('[data-card-actionable=true]')).toHaveLength(0);
    fireEvent.click(screen.getByRole('button',{name:'返回'}));
    expect(location.search).not.toContain('demo=stack');
    expect(layout).toHaveValue('7');
    expect(container.querySelectorAll('.hg-hand .hg-card')).toHaveLength(7);
    expect(container.querySelector('.hg-stack')).toBeNull();
    localStorage.setItem('hegemony.motion','off');
    fireEvent.change(layout,{target:{value:'snow'}});
    expect(location.search).toContain('demo=snow');
    expect(container.querySelectorAll('.hg-region')).toHaveLength(1);
    expect(screen.getByRole('button',{name:'查看地区2 京都'})).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button',{name:'动效·标准'}));
    expect(screen.getByRole('button',{name:'动效·快速'})).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button',{name:'返回'}));
    expect(screen.getByRole('button',{name:'▷ 动效已关'})).toBeInTheDocument();
    expect(localStorage.getItem('hegemony.motion')).toBe('off');
  }finally{
    history.replaceState(null,'',start);
    fetch.mockRestore();
  }
});
