import { fireEvent, render, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { CityGallery } from './CityScene';
import { cities } from './cityPaint';
import { dialGeometry, modelGeometry, polarGeometry } from './miniature';
import { BattleForecast, regionModes } from './HandDrag';
import { snowfall, aurora, nightRain } from './midnightWeather';
import { Table } from './Table';
import { testCard, testView, testCatalog } from './testFixtures';
import type { View } from './types';

it('builds colored, non-flat geometry for the dial and each world district', () => {
  for(const mesh of [dialGeometry(),polarGeometry(true),polarGeometry(false),...cities.map(modelGeometry)]) {
    mesh.computeBoundingBox();
    const box = mesh.boundingBox!;
    expect(box.max.y-box.min.y).toBeGreaterThan(.5);
    expect(box.max.z-box.min.z).toBeGreaterThan(3);
    expect(mesh.attributes.position.count).toEqual(mesh.attributes.color.count);
    expect(mesh.attributes.position.count%3).toBe(0);
    mesh.dispose();
  }
});

it('previews different rituals without arming an action and clears them on city change', () => {
  const {container}=render(<CityGallery initial="京都" theatre/>);
  for(const name of ['调查','战斗','势力','秘密','响应']){
    fireEvent.click(screen.getByRole('button',{name}));
    expect(container.querySelector('.st-sigil')).toHaveAttribute('data-ritual',name);
  }
  fireEvent.click(screen.getByRole('button',{name:'伦敦'}));
  expect(screen.getByRole('heading')).toHaveTextContent('伦敦');
  expect(container.querySelector('.st-sigil')).toBeNull();
});

it('keeps the region action, its explicit confirmation and the panorama toggle separate', () => {
  const play={kind:'play',region:0,cardId:testCard.instanceId,id:'attach',label:'结附地区'};
  expect(regionModes([play],0)).toEqual(['play']);
  expect(regionModes([play],1)).toEqual([]);
  const view:View={...testView,status:'playing',hand:[testCard],legalActions:[play],regions:[{
    id:'region-a',index:0,name:'京都',cardId:'city',points:2,threshold:3,influence:[0,1],characters:[],
  }]};
  const submit=vi.fn();
  render(<Table view={view} catalog={testCatalog} busy={false} connection="online" onAction={submit}/>);
  fireEvent.click(screen.getByRole('button',{name:'查看地区1 京都'}));
  fireEvent.click(screen.getByRole('button',{name:'全景图'}));
  expect(screen.getByRole('button',{name:'立体模型'})).toBeInTheDocument();
  expect(submit).not.toHaveBeenCalled();
});

it('mounts one city per district and remembers the flat and motion settings', () => {
  const regions = ['京都','伦敦','纽约'].map((name,index)=>({
    name,index,id:'r'+index,cardId:'city',points:2,threshold:3,influence:[0,0],characters:[],
  }));
  const props = {view:{...testView,status:'playing' as const,regions},catalog:testCatalog,busy:false,connection:'online' as const,onAction:vi.fn()};
  const app = render(<Table {...props}/>);
  expect(app.container.querySelectorAll('.hg-board .world-miniature')).toHaveLength(3);
  fireEvent.click(screen.getByRole('button',{name:'立体城市'}));
  fireEvent.click(screen.getByRole('button',{name:'动效·标准'}));
  fireEvent.click(screen.getByRole('button',{name:'动效·快速'}));
  app.unmount();
  const second = render(<Table {...props}/>);
  expect(second.container.querySelector('.world-miniature')).toBeNull();
  expect(screen.getByRole('button',{name:'动效·关闭'})).toBeInTheDocument();
  expect(props.onAction).not.toHaveBeenCalled();
  localStorage.removeItem('hegemony.world');
  localStorage.removeItem('hegemony.motion');
});

it('compares team totals in viewer order and omits uncertain spending or concealed icons', () => {
  const totals = {investigation:2,combat:1,influence:3};
  const view:View = {...testView,regions:[{name:'纽约',index:0,id:'r',cardId:'world',points:1,threshold:3,
    influence:[0,0],characters:[],iconsByTeam:[totals,{...totals,combat:2}]}]};
  const action = {id:'a',kind:'deploy',region:0,label:'派遣'};
  const show = (kind:'deploy'|'conceal',option?:string) => <BattleForecast view={view} team={1} resources={5}
    drag={{card:{...testCard,effectiveCost:2},actions:[{...action,kind,option}],drop:{kind,region:0}}}/>;
  const {rerender} = render(show('deploy'));
  const forecast = screen.getByLabelText('拖牌预演');
  expect(forecast).toHaveTextContent('势力 3:3 → 4:3');
  expect(forecast).toHaveTextContent('战斗 2:1 → 2:1');
  expect(forecast).toHaveTextContent('预计耗费 2 · 剩余 3');
  rerender(show('deploy','pay-extra-1'));
  expect(forecast).not.toHaveTextContent('剩余');
  rerender(show('conceal'));
  expect(forecast).not.toHaveTextContent(/剩余|势力|无知路人/);
});

it('lets near snow drift beyond the print and brings the storm up in a close-up',()=>{
  const gradient={addColorStop:vi.fn()};
  const arc=vi.fn(),ellipse=vi.fn(),fillRect=vi.fn();
  const pen={save:vi.fn(),restore:vi.fn(),translate:vi.fn(),rotate:vi.fn(),moveTo:vi.fn(),lineTo:vi.fn(),
    beginPath:vi.fn(),fill:vi.fn(),stroke:vi.fn(),arc,ellipse,fillRect,
    createRadialGradient:()=>gradient,createLinearGradient:()=>gradient} as unknown as CanvasRenderingContext2D;
  snowfall(pen,90,100,0,0,true);
  const still=arc.mock.calls;
  arc.mockClear();
  snowfall(pen,90,100,1000,1,false);
  expect(arc.mock.calls.length).toBeGreaterThan(still.length);
  expect(arc.mock.calls.some(([,y])=>Math.abs(y)>50)).toBe(true);
  expect(arc.mock.calls[3][1]).not.toBe(still[3][1]);
  const drifting=arc.mock.calls;
  arc.mockClear();
  snowfall(pen,90,100,1000,1,false,{x:0,y:0});
  expect(arc.mock.calls[0]).toEqual(drifting[0]);
  expect(arc.mock.calls.some(([x,y],i)=>Math.abs(x)>Math.abs(drifting[i][0])&&y<drifting[i][1])).toBe(true);
  fillRect.mockClear();
  aurora(pen,90,100,1000,1);
  expect(fillRect.mock.calls.every(([,y,w,h])=>y<0&&w>0&&h>0)).toBe(true);
  nightRain(pen,90,100,1000,1);
  expect(ellipse).toHaveBeenCalled();
  expect(pen.save).toHaveBeenCalledTimes(vi.mocked(pen.restore).mock.calls.length);
});
