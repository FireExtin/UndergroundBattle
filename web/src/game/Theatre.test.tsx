import { fireEvent, render, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { CityGallery } from './CityScene';
import { cities } from './cityPaint';
import { dialGeometry, modelGeometry } from './miniature';
import { regionModes } from './HandDrag';
import { Table } from './Table';
import { testCard, testView, testCatalog } from './testFixtures';
import type { View } from './types';

it('builds colored, non-flat geometry for the dial and each world district', () => {
  for(const mesh of [dialGeometry(),...cities.map(modelGeometry)]) {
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
