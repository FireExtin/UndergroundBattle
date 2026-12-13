import { useState } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { Matrix4, PerspectiveCamera } from 'three';
import raw from '../../../rust-game/data/cards.json';
import { aim, cityLayout, cityMood, cornersOf, effectTargets, faceOf, handLayout, project, rankLayout,
  scaleAt, seated, tablePoint, type BoardSize } from './astralLayout';
import { arrangePreview } from './AstralPreview';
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
    }
  });
});

it('keeps buried faces and their print off the surface even for the controller',()=>{
  const secret={...testCard,faceDown:true};
  expect(faceOf(testCard)).toBeTruthy();
  expect(faceOf(secret)).toBeUndefined();
  expect(faceOf({...testCard,kind:'asset'})).toBeUndefined();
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
afterEach(()=>{vi.unstubAllGlobals();localStorage.removeItem('hegemony.board')});
it('lets the player inspect one city then restore all and switch surfaces without submitting a move',async()=>{
  vi.stubGlobal('ResizeObserver',class {});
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
    vi.stubGlobal('ResizeObserver',class {});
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
  vi.stubGlobal('ResizeObserver',class {});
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
  vi.stubGlobal('ResizeObserver',class {});
  vi.stubGlobal('CanvasRenderingContext2D',class {});
  vi.stubGlobal('innerWidth',390);
  const game=arrangePreview(catalog,3,[]);
  const submit=vi.fn();
  const table=(respond:boolean)=><Table view={{...game,stack:respond?[{id:'e',label:'效果',controller:'rival'}]:[]}}
    catalog={catalog} busy={false} connection="online" onAction={submit}/>;
  const {rerender}=render(table(false));
  const click=(name:string)=>fireEvent.click(screen.getByRole('button',{name}));
  click('查看幽灵鲸');
  click('关闭卡牌详情');
  expect(screen.getByRole('button',{name:'展开行动栏'})).toHaveAttribute('aria-expanded','false');
  rerender(table(true));
  click('查看幽灵鲸');
  click('关闭卡牌详情');
  expect(screen.getByRole('button',{name:'收起响应窗口'})).toHaveAttribute('aria-expanded','true');
  expect(submit).not.toHaveBeenCalled();
});

it('offers a manual pass when folded only if that is the only legal move',()=>{
  vi.stubGlobal('ResizeObserver',class {});
  vi.stubGlobal('CanvasRenderingContext2D',class {});
  vi.stubGlobal('innerWidth',390);
  const submit=vi.fn();
  const action={id:'p',kind:'pass',label:'让过'};
  const game=arrangePreview(catalog,3,[]);
  const renderTable=(solo:boolean,busy=false)=><Table catalog={catalog} connection="online" busy={busy} onAction={submit}
    view={{...game,legalActions:solo?[action]:[action,...game.legalActions]}}/>;
  const {rerender}=render(renderTable(false));
  expect(screen.queryByRole('button',{name:'让过'})).toBeNull();
  rerender(renderTable(true,true));
  expect(screen.getByRole('button',{name:'让过'})).toBeDisabled();
  rerender(renderTable(true));
  expect(submit).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole('button',{name:'让过'}));
  expect(submit).toHaveBeenCalledExactlyOnceWith(action);
});
