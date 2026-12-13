import { clamp, type BoardSize } from './astralLayout';

// Leave a small strip of baize between each rank and its district, even on five-city tables.
export function midnightLayout(size:BoardSize,index:number,count:number,close:boolean) {
  const {width,fieldTop,fieldHeight:h}=size;
  const lane=width/count;
  const flanks=(close && lane>h*1.23) || (h<236 && lane>h*1.18);
  const room=lane*(flanks?.425:lane<178?.91:.78);
  const height=Math.min(h*(flanks?.72:close?.4:.337),Math.max(Math.min(h*.32,88),room*.62));
  const w=Math.min(room,height*1.68,close?580:428);
  const y=fieldTop+h*(flanks?.54:.505);
  const unit=Math.min(222,flanks?Math.min(lane*.285,h*.615):Math.min(h*(close?.249:.277),lane*1.066));
  return {x:lane*(index+.5),y,lane,flanks,width:w,height,unit};
}

export function midnightRank(size:BoardSize,city:ReturnType<typeof midnightLayout>,n:number,yours:boolean,index:number) {
  const {lane,flanks}=city;
  const space=lane*(flanks?.235:.92);
  // On a landscape phone the slots beside a district are tall enough for two ranks.
  if(flanks&&space<100&&n>1){
    const height=Math.min(city.unit,size.fieldHeight*.36);
    const width=height*.724;
    const spacing=Math.min(height*1.04,(size.fieldHeight*.765-height)/(n-1));
    const y=size.fieldTop+size.fieldHeight*.575+spacing*(index-(n-1)/2);
    return {x:lane*(yours?.155:.845),y,width,height,gap:width};
  }
  const width=Math.min(city.unit*.724,space/(n===1?1:n===2?1.78:2.32));
  const height=width/.724;
  const gap=Math.min(width*1.06,(space-width)/Math.max(n-1,1));
  const x=lane*(flanks?(yours?.155:.845):.5)+gap*(index-(n-1)/2);
  const spaceY=Math.min((height+city.height)*.5+size.fieldHeight*.052,(size.fieldHeight-height)*.46);
  const y=city.y+(flanks?(size.fieldHeight<236?size.fieldHeight*.108:0):spaceY)*(yours?1:-1);
  return {x,y,width,height,gap};
}

export function raisedCity(rise:number,active:boolean,elapsed:number,still:boolean) {
  if(still)return active?1:0;
  return clamp(rise+(active?1:-1)*elapsed/(active?470:650),0,1);
}
