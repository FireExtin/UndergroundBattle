import type { Region } from './types';
import { cardScanUrl } from './cardScans';
import { isCity, type City } from './cityPaint';
import { counterGeometry, modelGeometry, polarGeometry } from './miniature';
import { printed, seal } from './midnightArt';
import { midnightLayout, midnightRank, raisedCity } from './midnightLayout';
import type { createStage } from './astralRenderer';
import { property, scaleAt, tablePoint, type BoardSize, type Lens } from './astralLayout';

// Cast the existing miniature in aged brass. Preserve its baked shading and lit windows.
function bronze(city:City) {
  const shape=modelGeometry(city), c=shape.attributes.color;
  for(let i=0;i<c.count;i++){
    const v=.26*c.getX(i)+.57*c.getY(i)+.17*c.getZ(i);
    const shine=Math.max(0,v-.17);
    c.setXYZ(i,.018+.75*v+1.64*shine,.021+.57*v+.73*shine,.02+.33*v+.06*shine);
  }
  return shape;
}

type Stage=ReturnType<typeof createStage>;
export function midnightDistrict(stage:Stage,region:Region,shadow:HTMLCanvasElement,mark:HTMLCanvasElement,redraw:()=>void) {
  const cam=stage.camera;
  const image=printed(null,true,'');
  const art=stage.sheet(image,4);
  const edge=stage.sheet(image,3);
  edge.material.color.set('#725539');
  const shade=stage.sheet(shadow,1,'shade');
  const winter=region.cardId==='BQ112'||region.cardId==='BQ114';
  const shape=isCity(region.name)?bronze(region.name):winter?polarGeometry(region.cardId==='BQ112'):null;
  const model=shape?stage.solid(shape,6):null;
  const loader=new Image();
  const url=cardScanUrl(region.cardId);
  if(url){
    loader.onload=()=>{
      image.getContext('2d')!.drawImage(printed(loader,true,''),0,0);
      stage.texture(image).needsUpdate=true;
      redraw();
    };
    loader.src=url;
  }
  const cylinder=counterGeometry();
  const counters=[true,false].map(mine=>{
    const top=seal(mine);
    return {mine,top,face:stage.sheet(top,11),rim:stage.solid(cylinder,10),shadow:stage.sheet(shadow,8,'shade')};
  });
  const seats=[stage.sheet(mark,1,'shade'),stage.sheet(mark,1,'shade')];
  const pieces=[shade,edge,art,...seats,...counters.flatMap(t=>[t.shadow,t.face,t.rim])];
  if(model)pieces.push(model);
  let last=performance.now(),until=0;
  return {
    kind:'print' as const,winter,pos:{x:0,y:0},radius:0,height:0,rise:0,
    awaken(now:number,duration:number){until=now+2.25*duration},
    vacant(yours:boolean,empty:boolean,city:ReturnType<typeof midnightLayout>,size:BoardSize,highlight:boolean) {
      const seat=seats[Number(yours)];
      seat.visible=empty;
      if(!empty)return;
      const rank=midnightRank(size,city,1,yours,0);
      seat.position.copy(tablePoint(cam,size,city.x-city.lane/2+rank.x,rank.y,0));
      const k=scaleAt(cam,size,seat.position);
      seat.rotation.copy(art.rotation);
      seat.scale.set(rank.width*k,rank.height*k/Math.sin(-cam.rotation.x),1);
      seat.material.opacity=highlight?.61:.23;
    },
    arrange(r:Region,team:number,size:BoardSize,city:ReturnType<typeof midnightLayout>,node:HTMLElement,
      lens:Lens & {orbit:number},active:boolean,now:number,duration:number,still:boolean) {
      const {width:w,height:h,x,y,lane}=city;
      this.pos={x,y};this.radius=w*.5;this.height=h;
      property(node,'--city-x',lane/2);property(node,'--city-y',y-size.fieldTop);
      property(node,'--city-d',w);property(node,'--print-h',h);
      const pos=tablePoint(cam,size,x,y,4);
      const k=scaleAt(cam,size,pos);
      const dir=Math.sin(lens.pitch);
      art.position.copy(pos);art.scale.set(w*k,k*h/dir,1);
      art.rotation.set(-Math.PI/2,0,lens.yaw,'YXZ');
      art.material.color.setScalar(r.destroyed?.41:1);
      for(const sheet of [edge,shade]){
        sheet.rotation.copy(art.rotation);
        sheet.scale.copy(art.scale);
        sheet.position.copy(pos);
      }
      edge.position.y-=3;
      shade.position.x+=3;shade.position.z+=5;shade.position.y-=5;
      shade.scale.multiplyScalar(1.29);
      const d=Math.min(lane*.232,Math.max(23,w*.158),h*.328,52);
      const offset=Math.min(w*(city.flanks?.45:.505),(lane-d)*.455);
      property(node,'--token-offset',offset);property(node,'--token-d',d);
      for(const {face,rim,shadow,mine} of counters){
        const n=r.influence[mine?team:1-team];
        const stack=Math.min(n,4)*.23;
        shadow.visible=rim.visible=!!n;
        face.material.opacity=n?1:.58;
        const at=tablePoint(cam,size,x+offset*(mine?-1:1),y+1,6+d*(1+stack)*.24);
        const a=scaleAt(cam,size,at)*d;
        rim.position.copy(at);rim.scale.set(a,a*(.62+stack),a);
        face.position.copy(at);face.position.y+=.3;
        face.scale.set(a,a,1);face.rotation.copy(art.rotation);
        shadow.position.copy(at);shadow.position.y-=d*.1;
        shadow.position.x+=d*.05;shadow.position.z+=d*.11;
        shadow.scale.set(a*1.27,a*1.26,1);shadow.rotation.copy(art.rotation);
      }

      const show=!r.destroyed && (active||(!still&&now<until));
      node.toggleAttribute('data-awake',show||this.rise>.55);
      const elapsed=Math.min(70,now-last)*580/duration;
      last=now;
      this.rise=raisedCity(this.rise,show,elapsed,still);
      const lift=this.rise*this.rise*(3-2*this.rise);
      if(model){
        model.visible=lift>0;
        if(model.visible){
          const u=k*Math.min(w*.108,h*.124);
          model.position.copy(pos);
          model.position.y+=1;
          model.position.z+=h*k*.037;
          model.rotation.y=.32+lens.orbit-lens.yaw*1.5;
          model.scale.set(u*(.5+.5*lift),u*lift*1.66,u*(.5+.5*lift));
          model.material.opacity=Math.min(1,lift*1.9);
        }
      }
      return this.rise!==Number(show) || (!still && now<until);
    },
    dispose(){
      loader.onload=null;
      for(const mesh of pieces)stage.remove(mesh);
      stage.release(image);
      for(const token of counters)stage.release(token.top);
    }
  };
}
