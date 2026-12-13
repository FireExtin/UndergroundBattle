import { clamp, type BoardSize } from './astralLayout';

// Keep three full districts on portrait phones. A wider desk admits more at their natural size.
export function midnightColumns(width:number,total:number) {
  return Math.min(total,Math.max(3,Math.floor(width/112)));
}

// Leave a small strip of baize between each rank and its district, even on five-city tables.
export function midnightLayout(size:BoardSize,index:number,count:number,close:boolean,scroll=0) {
  const {width,fieldTop,fieldHeight:h}=size;
  const lane=width/count;
  const flanks=(close && lane>h*1.23) || (h<236 && lane>h*1.18);
  const room=lane*(flanks?.425:lane<178?.91:.78);
  const height=Math.min(h*(flanks?.72:close?.4:.337),Math.max(Math.min(h*.32,88),room*.62));
  const w=Math.min(room,height*1.68,close?580:428);
  const y=fieldTop+h*(flanks?.54:.505);
  const unit=Math.min(222,flanks?Math.min(lane*.285,h*.615):Math.min(h*(close?.249:.277),lane*1.066));
  return {x:lane*(index+.5)-scroll,y,lane,flanks,width:w,height,unit,close};
}

export function midnightRank(size:BoardSize,city:ReturnType<typeof midnightLayout>,n:number,yours:boolean,index:number) {
  const {lane,flanks}=city;
  const space=lane*(flanks?.235:.92);
  if(n>=3){
    // In a close-up the whole side belongs to this group. Find the widest non-overlapping grid.
    const h=size.fieldHeight;
    const free=flanks?h*.78:(h-city.height)/2-h*.043;
    function grid(count:number) {
      let cols=1,w=0;
      for(let c=1;c<=count;c++){
        const fit=Math.min(space/c,free*.724/Math.ceil(count/c));
        if(fit>w){cols=c;w=fit}
      }
      return {count,cols,width:Math.min(city.unit*.724,w*.936)};
    }
    const full=grid(n);
    // A compact grid gives the expand control a real slot, clear of the last health badge.
    const compact=!city.close&&full.width<45;
    const {cols,width,count}=compact?grid(n+1):full;
    if(city.close||width>=35){
      const rows=Math.ceil(count/cols),height=width/.724;
      const midX=lane*(flanks?(yours?.155:.845):.5);
      const midY=flanks?size.fieldTop+h*.555:city.y+(city.height*.5+free*.5+h*.015)*(yours?1:-1);
      function cell(i:number) {
        const row=Math.floor(i/cols);
        const perRow=Math.min(cols,count-cols*row);
        return {x:midX+(i%cols-(perRow-1)/2)*width*1.065,y:midY+(row-(rows-1)/2)*height*1.055};
      }
      return {...cell(index),width,height,gap:width*1.065,spread:compact?{...cell(n),cell:true,limit:0}:undefined};
    }
  }
  // On a landscape phone the slots beside a district are tall enough for two ranks.
  if(flanks&&space<100&&n===2){
    const height=Math.min(city.unit,size.fieldHeight*.36);
    const width=height*.724;
    const spacing=Math.min(height*1.04,(size.fieldHeight*.765-height)/(n-1));
    const y=size.fieldTop+size.fieldHeight*.575+spacing*(index-(n-1)/2);
    return {x:lane*(yours?.155:.845),y,width,height,gap:width,spread:undefined};
  }
  const width=Math.min(city.unit*.724,space/(n===1?1:n===2?1.78:2.32));
  const height=width/.724;
  const gap=Math.min(width*1.06,(space-width)/Math.max(n-1,1));
  const x=lane*(flanks?(yours?.155:.845):.5)+gap*(index-(n-1)/2);
  const spaceY=Math.min((height+city.height)*.5+size.fieldHeight*.052,(size.fieldHeight-height)*.46);
  const y=city.y+(flanks?(size.fieldHeight<236?size.fieldHeight*.108:0):spaceY)*(yours?1:-1);
  const outside=y+(height/2+20)*(yours?1:-1);
  const room=outside>size.fieldTop+16&&outside<size.fieldTop+size.fieldHeight-16;
  // On short fans the count and the last defense must sit side by side.
  const beside=!room&&height<62;
  const spread=n>=3?{
    x:lane*(flanks?(yours?.155:.845):.5)-(beside?11:0),
    y:room?outside:beside?y:y+height/2-38,
    cell:false,limit:beside?Math.max(22,width+gap*(n-1)-22):0,
  }:undefined;
  return {x,y,width,height,gap,spread};
}

export function raisedCity(rise:number,active:boolean,elapsed:number,still:boolean) {
  if(still)return active?1:0;
  return clamp(rise+(active?1:-1)*elapsed/(active?470:650),0,1);
}
