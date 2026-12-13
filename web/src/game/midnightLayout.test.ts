import { describe, expect, it } from 'vitest';
import { midnightLayout, midnightRank, raisedCity } from './midnightLayout';

describe.each([[312,246],[352,419],[382,510],[844,180],[926,408],[1180,584],[1734,906]])(
  'midnight at %i × %i', (width,h)=>{
  const size={width,fieldHeight:h,fieldTop:40,height:h+190,handTop:h+64,handHeight:126};
  it('fits the two ranks and the print in their lane, with room for all the cards',()=>{
    for(const count of [1,3,5])for(let i=0;i<count;i++){
      const city=midnightLayout(size,i,count,count===1);
      expect(city.x).toBeCloseTo(city.lane*(i+.5));
      expect(city.width).toBeLessThan(city.lane);
      for(const yours of [false,true])for(const n of [1,2,4,7]){
        const first=midnightRank(size,city,n,yours,0);
        const end=midnightRank(size,city,n,yours,n-1);
        expect(first.x-first.width/2).toBeGreaterThanOrEqual(0);
        expect(end.x+end.width/2).toBeLessThanOrEqual(city.lane);
        expect(first.y-first.height/2).toBeGreaterThan(size.fieldTop);
        expect(first.y+first.height/2).toBeLessThan(h+size.fieldTop);
        expect(first.gap).toBeGreaterThan(0);
        if(city.flanks){
          const space=yours?city.lane*.5-end.x:first.x-city.lane*.5;
          expect(space).toBeGreaterThan((city.width+first.width)*.5);
        }else{
          expect(Math.abs(first.y-city.y)).toBeGreaterThan((city.height+first.height)*.5);
        }
      }
    }
  });
  it('gives each of two crowded pieces a distinct touch target',()=>{
    const city=midnightLayout(size,0,3,false);
    const row=midnightRank(size,city,2,true,0);
    expect(row.gap).toBeGreaterThanOrEqual(40);
  });
});

it('opens, reverses in motion, settles, and honors reduced animation',()=>{
  const half=raisedCity(0,true,235,false);
  expect(half).toBeCloseTo(.5);
  expect(raisedCity(half,false,130,false)).toBeCloseTo(.3);
  expect(raisedCity(half,false,700,false)).toBe(0);
  expect(raisedCity(half,true,0,true)).toBe(1);
  expect(raisedCity(half,false,0,true)).toBe(0);
});
