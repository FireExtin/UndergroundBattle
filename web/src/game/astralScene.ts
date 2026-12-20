import { PerspectiveCamera, Vector3 } from 'three';
import type { Card, CardDefinition, Region, StackEffect, View } from './types';
import type { Drag } from './HandDrag';
import { dialGeometry, modelGeometry } from './miniature';
import { cardScanUrl } from './cardScans';
import { cityWeather, isCity } from './cityPaint';
import { aurora, snowfall, nightRain } from './midnightWeather';
import { midnightDistrict } from './midnightScene';
import { glint, paperShadow, printed, seatMark } from './midnightArt';
import { midnightColumns, midnightLayout, midnightRank } from './midnightLayout';
import { cardBack, firmament, halo, portrait, runeRing } from './astralArt';
import { createStage, slowFrames, type Piece } from './astralRenderer';
import {
  aim, cityLayout, cityMood, clamp, cornersOf, effectTargets, faceOf, handLayout, lensLimits, project,
  rankLayout, scaleAt, seated, tablePoint, property, type BoardSize, type Point,
} from './astralLayout';

export type BattleFrame = {
  view: View; team: number; definitions: Map<string, CardDefinition>;
  quality: 'auto' | 'low' | 'high'; onSlow: () => void;
  focus: number | null; motion: string; selected: Set<string>; targets: Set<string>;
  hovered: string | null; region: number | null; drag?: Drag; effect?:StackEffect;
};
const dyes:Record<string,string> = {红:'#ff825e',黄:'#ffdc68',绿:'#85ef9c',蓝:'#6dcfff',紫:'#db93ff',黑:'#bbade0',白:'#fffbe6'};
const tau = 2*Math.PI;
const lerp = (a:number,b:number,t:number)=>a+(b-a)*t;
const ease = (t:number)=>1-Math.pow(1-clamp(t,0,1),3);

export type DistrictPage={first:number;visible:number;overview:boolean};
export function makeBoard(root: HTMLElement, canvas: HTMLCanvasElement, fx: HTMLCanvasElement, onLoss:()=>void, midnight:boolean,
  onPage:(range:DistrictPage|null)=>void) {
  const stage=createStage(canvas,onLoss), cam=stage.camera;
  const home=new PerspectiveCamera(cam.fov,1,1);
  const ink=fx.getContext('2d')!;
  const table=root.closest('main')!,field=root.querySelector<HTMLElement>('.hg-board')!,hand=root.querySelector<HTMLElement>('.hg-hand')!;
  const reduced=matchMedia('(prefers-reduced-motion: reduce)');
  const back=cardBack(),rival=cardBack(true),shadow=halo(true),light=halo(),ring=runeRing();
  const felt=midnight?null:stage.sheet(firmament(),0);
  const contact=midnight?paperShadow():shadow, mark=midnight?seatMark():null;
  const seat=midnight?{yaw:0,pitch:1.09}:seated;
  const lens={...seat,orbit:0}, angle={...seat,orbit:0};
  let data: BattleFrame, size: BoardSize, bounds: DOMRect;
  let resizing=true, dirty=true, moving=false, connected=true, request=0,last=0;
  let pointer:Point|null=null;
  let calm=false, duration=550, dpi=1;
  const districts=new Map<string,ReturnType<typeof district>>();
  const figures=new Map<string,ReturnType<typeof figure>>();
  const drift:Array<{x:number;y:number;start:number;color:string;kind:string}>=[];
  const stats=new Map<string,number>();
  const values:Array<{id:string;start:number;label:string;color:string}>=[];
  const spell=figure();
  let casting='',castAt=0;
  const covers=Array.from({length:12},(_,i)=>stage.sheet(rival,40+i));
  const decks=[rival,back].map((image,j)=>({
    shade:stage.sheet(shadow,2,'shade'),
    leaves:Array.from({length:5},(_,i)=>stage.sheet(image,27+j*5+i)),
  }));

  // One scroll offset drives both the DOM targets and their projected pieces.
  let page:DistrictPage|null=null,overview=false,returnTo=0,sliding=false;
  function layoutPage(count:number) {
    const capacity=midnightColumns(size.width,count);
    sliding=capacity<count&&!overview;
    const visible=sliding?capacity:count;
    field.toggleAttribute('data-sliding',sliding);
    const lane=size.width/visible;
    if(sliding)property(field,'--slot',lane);
    if(sliding&&returnTo){
      field.scrollLeft=returnTo*lane;
      returnTo=0;
    }
    const first=sliding?Math.round(field.scrollLeft/lane):0;
    if(capacity===count){
      if(page)onPage(page=null);
    }else if(!page||first!==page.first||visible!==page.visible||page.overview!==overview){
      page={first,visible,overview};
      onPage(page);
    }
    return visible;
  }
  function slide(step:number) {
    const lane=size.width/page!.visible;
    const first=Math.round(field.scrollLeft/lane);
    field.scrollTo({left:(first+step)*lane,behavior:calm?'instant':'smooth'});
  }
  function allDistricts() {
    if(!overview)returnTo=page!.first;
    overview=!overview;dirty=true;
  }
  function scroll(){dirty=true}
  function district(r: Region) {
    if(mark)return midnightDistrict(stage,r,contact,mark,()=>{dirty=true});
    const base=stage.solid(dialGeometry(),8);
    const model=isCity(r.name)?stage.solid(modelGeometry(r.name),9):null;
    const shade=stage.sheet(shadow,1,'shade');
    const glow=stage.sheet(light,2,'glow');
    const circle=stage.sheet(ring,4,'glow');
    const art=model?null:stage.sheet(back,9);
    return {kind:'dial' as const,base,model,shade,glow,circle,art,birth:performance.now(),pos:{x:0,y:0},radius:0,
      dispose(){for(const part of [base,model,shade,glow,circle,art])if(part)stage.remove(part)}};
  }
  function figure() {
    const body=stage.sheet(back,20);
    const edge=stage.sheet(back,19);
    const shade=stage.sheet(contact,17,'shade');
    const glow=stage.sheet(light,18,'glow');
    let portraitImage:HTMLCanvasElement|undefined, key='', loader: HTMLImageElement|undefined;
    function unload(){
      if(loader)loader.onload=null;
      if(portraitImage)stage.release(portraitImage);
      loader=undefined;portraitImage=undefined;
    }
    function face(url:string|undefined, unit: boolean, tint: string, secret: boolean) {
      const next=secret?'back':[url,unit,tint].join('/');
      if(key===next)return;
      unload();key=next;
      if(secret){body.material.map=stage.texture(back);return}
      const makePortrait=(img:HTMLImageElement|null)=>midnight?printed(img,false,tint):portrait(img,tint,unit);
      portraitImage=makePortrait(null);
      const texture=stage.texture(portraitImage);
      body.material.map=texture;
      if(!url)return;
      const img=new Image();loader=img;
      img.onload=()=>{
        if(!connected||key!==next)return;
        portraitImage!.getContext('2d')!.drawImage(makePortrait(img),0,0);
        texture.needsUpdate=true;
        dirty=true;
      };
      img.src=url;
    }
    return {body,edge,shade,glow,face,zone:'',down:false,start:0,from:new Vector3(),flip:false,hover:0,
      dispose(){unload();for(const part of [body,edge,shade,glow])stage.remove(part)}};
  }

  function measure() {
    bounds=root.getBoundingClientRect();
    const f=field.getBoundingClientRect(), h=hand.getBoundingClientRect();
    size={width:bounds.width,height:bounds.height,fieldTop:f.top-bounds.top,fieldHeight:f.height,
      handTop:h.top-bounds.top,handHeight:h.height};
    if(!size.width||!size.height||!size.fieldHeight)return;
    resizing=false;
    const low=data.quality==='low';
    stage.resize(size,low);aim(home,size,seat);
    dpi=Math.min(low?1:1.65,window.devicePixelRatio||1);
    fx.width=Math.round(size.width*dpi);fx.height=Math.round(size.height*dpi);ink.setTransform(dpi,0,0,dpi,0,0);
    property(root,'--field-top',size.fieldTop);
    property(root,'--field-h',size.fieldHeight);
    if(felt){
      const diameter=Math.max(size.width*1.65,size.height*2.48);
      felt.scale.set(diameter,diameter,1);felt.rotation.x=-Math.PI/2;
      felt.position.copy(tablePoint(home,size,size.width/2,size.fieldTop+size.fieldHeight*.43,-14));
    }
    dirty=true;
  }

  function flat(mesh: Piece, position: Vector3, w: number, h: number, y: number, rotation=0) {
    mesh.position.copy(position);mesh.position.y=y;
    mesh.scale.set(w,h,1);mesh.rotation.set(-Math.PI/2,0,rotation);
  }
  function seatDecks() {
    const {width:w,fieldTop:top,fieldHeight:h,handTop,handHeight}=size;
    const enemyCount=data.view.players.filter(p=>p.team!==data.team).reduce((s,p)=>s+p.handCount,0);
    const total=Math.min(covers.length,enemyCount);
    const card=Math.min(h*.114,w*.082);
    covers.forEach((mesh,i)=>{
      mesh.visible=i<total && (!midnight||h>320);
      if(!mesh.visible)return;
      const offset=i-(total-1)/2;
      const x=w*.5+offset*Math.min(card*.51,w*.48/total);
      mesh.position.copy(tablePoint(cam,size,x,top-card*(midnight?.32:.095)-Math.abs(offset)*1.05,20+i*.25));
      mesh.rotation.set(-lens.pitch,0,-offset*.06);
      const a=card*scaleAt(cam,size,mesh.position);
      mesh.scale.set(a*.71,a,1);
    });
    decks.forEach(({leaves,shade},side)=>{
      const show=w>600 && h>245 && (side===1 || !data.effect && !midnight && w/data.view.regions.length>232);
      shade.visible=show;leaves.forEach(l=>l.visible=show);
      if(!show)return;
      const b=Math.min(h*.17,w*.073,handHeight*.56,102);
      const px=side?b*(midnight?1.24:.7):w-b*.69,py=side?handTop+handHeight*.55:top+h*.143;
      const pos=tablePoint(cam,size,px,py,7);
      const u=b*scaleAt(cam,size,pos);
      flat(shade,pos,u*1.72,u*1.93,.1);shade.material.opacity=.85;
      leaves.forEach((leaf,i)=>{
        flat(leaf,pos,u*.72,u,1+i*1.75,side?.14:-.14);
        leaf.material.color.setScalar(i===4?1:i%2?.5:1.4);
      });
    });
  }
  function placeSpell(now:number){
    const {effect}=data;
    const {body,glow,edge,shade}=spell;
    const {width:w,fieldTop:top,fieldHeight:h}=size;
    const room=w/data.view.regions.length;
    const large=room>=228&&h>245;
    body.visible=glow.visible=!!effect&&large;
    edge.visible=shade.visible=false;
    if(!effect){casting='';return}
    if(!large)return;
    if(casting!==effect.id){casting=effect.id;castAt=now}
    const t=calm?1:ease((now-castAt)/duration);
    if(t<1)moving=true;
    const b=Math.min(room*.26,h*.21,109);
    const x=w-b*.54,y=top+h*.176;
    const front=cardScanUrl(effect.cardId);
    const color=spellColor(effect);
    spell.face(front,true,color,!front);
    body.position.copy(tablePoint(cam,size,x+b*(1-t),y,27));
    const k=scaleAt(cam,size,body.position)*b;
    body.scale.set(k*.716,k,1);body.rotation.set(-lens.pitch+.23,0,.125+(1-t)*.4);
    body.material.depthTest=body.material.depthWrite=false;
    body.renderOrder=205;
    glow.renderOrder=204;
    glow.position.copy(body.position);glow.rotation.copy(body.rotation);
    glow.scale.set(k*1.65,k*1.93,1);glow.material.color.set(color);
  }
  function spellColor(effect:StackEffect){
    if(effect.cardId==='JZ54')return '#ff6144';
    return data.view.players.find(p=>p.id===effect.controller)?.team===data.team?'#7af6e0':'#ffac82';
  }
  function arrangeCity(r:Region,i:number,n:number,now:number) {
    const state=districts.get(r.id)!;
    const close=data.focus!==null;
    const node=field.querySelector<HTMLElement>('#hg-region-'+r.index)!;
    const hot=data.drag?.drop?.region===r.index||data.region===r.index;
    const called=data.view.step.startsWith('region:'+r.index+':')||data.view.stack.some(s=>s.region===r.index);
    if(state.kind==='print'){
      const layout=midnightLayout(size,i,n,close,sliding?field.scrollLeft:0);
      if(state.arrange(r,data.team,size,layout,node,lens,hot||called||close,now,duration,calm))moving=true;
      return layout;
    }
    const {base,model,glow,shade,circle,art}=state;
    const layout=cityLayout(size,i,n,close);
    const {x,y,diameter,lane,flanks}=layout;
    const rest=project(cam,size,tablePoint(home,size,x,y,5));
    const padX=Math.min((lane-diameter)*.38,lane*.075);
    const padY=size.fieldHeight*.025;
    const pos=tablePoint(cam,size,clamp(rest.x,x-padX,x+padX),clamp(rest.y,y-padY,y+padY),5);
    const mood=cityMood(r.influence[data.team],r.influence[1-data.team],r.threshold,r.destroyed??false);
    const scale=diameter*scaleAt(cam,size,pos)*(hot?1.045:1);
    const t=calm?1:ease((now-state.birth-i*duration*.115)/duration);
    if(t<1 && stage.hardware)moving=true;
    const rise=stage.hardware?t:1;
    base.position.copy(pos);base.scale.setScalar(scale/8.5);
    base.position.y-=(1-rise)*scale*.16;
    if(model){
      model.position.copy(base.position);model.scale.copy(base.scale);
      model.rotation.y=.31+i*.12-lens.yaw*1.7+lens.orbit+(stage.hardware&&!calm&&(called||hot||close)?Math.sin(now*.00078)*.37:0);
      model.scale.y*=Math.max(.004,r.destroyed?.16:rise*1.3);
      model.material.color.setScalar(r.destroyed?.38:hot||called?1.54:1.16);
      if(stage.hardware&&(called||hot||close)&&!calm)moving=true;
    }else if(art){
      flat(art,pos,scale*.4,scale*.57,7,-.12);
    }
    const color=called?'#ffd16f':hot?'#6fffe4':mood.color;
    flat(shade,pos,scale*1.62,scale*1.6,-11);
    flat(glow,pos,scale*1.93,scale*1.93,-7);
    glow.material.color.set(color);glow.material.opacity=hot||called?.85:.47;
    flat(circle,pos,scale*1.26,scale*1.26,-4);
    circle.material.color.set(color);circle.material.opacity=hot||called||mood.near?.97:.64;
    const screen=project(cam,size,pos);
    const wide=scale/scaleAt(cam,size,pos);
    state.pos=screen;state.radius=wide*.5;
    property(node,'--city-x',screen.x-i*lane);
    property(node,'--city-y',screen.y-size.fieldTop);
    property(node,'--city-d',wide);
    const foot=project(cam,size,pos.clone().add(new Vector3(0,0,scale*.48))).y;
    const labelHeight=lane<114&&size.fieldHeight>380?96:size.fieldHeight<315?48:65;
    property(node,'--city-foot',Math.min(foot-size.fieldTop-3,size.fieldHeight*(flanks?.98:.735)-labelHeight));
    node.style.setProperty('--city-tint',color);
    return layout;
  }

  function putHit(node:HTMLElement,mesh:Piece,x0:number,y0:number,depth:number) {
    mesh.updateMatrixWorld();
    const [a,b,c,d]=cornersOf(cam,size,mesh.matrixWorld);
    const midX=(a.x+b.x+c.x+d.x)/4,midY=(a.y+b.y+c.y+d.y)/4;
    const w=.5*(Math.hypot(a.x-b.x,a.y-b.y)+Math.hypot(c.x-d.x,c.y-d.y));
    const h=.5*(Math.hypot(a.x-d.x,a.y-d.y)+Math.hypot(c.x-b.x,c.y-b.y));
    property(node,'--px',midX-x0);property(node,'--py',midY-y0);
    property(node,'--pw',w);property(node,'--ph',h);
    node.style.setProperty('--roll',Math.atan2(b.y-a.y,b.x-a.x).toFixed(3)+'rad');
    node.style.zIndex=String(depth);
  }

  function placeCard(card:Card,index:number,count:number,now:number,district?:{i:number;city:ReturnType<typeof arrangeCity>;r:Region;yours:boolean}) {
    const f=figures.get(card.instanceId)!;
    const {body,edge,glow,shade}=f;
    const held=data.drag?.card.instanceId===card.instanceId&&!!pointer;
    const focus=!data.drag&&(data.selected.has(card.instanceId)||data.hovered===card.instanceId);
    const target=data.targets.has(card.instanceId);
    const unit=!!district;
    const secret=card.faceDown||!!(held&&data.drag?.drop?.kind==='conceal');
    const tint=secret?'#b993ff':dyes[(card.color||data.definitions.get(card.cardId || '')?.color||'').replace(/色$/,'')]||'#f7ce76';
    f.face(secret?undefined:faceOf(card),unit,tint,secret);
    let pos: Vector3,w:number,h:number,roll=0,laneLeft=0,tilt=0,visible:number;
    const zone=district?.r.id||'hand';
    const frameDelta=clamp((now-last)/95,.02,1);
    f.hover=calm?Number(focus):lerp(f.hover,Number(focus),frameDelta);
    if(Math.abs(f.hover-Number(focus))>.01)moving=true;
    if(district){
      const {i,city,yours}=district;
      laneLeft=city.x-city.lane/2;
      const row='unit' in city?midnightRank(size,city,count,yours,index):rankLayout(size,city.lane,count,yours,index,city.flanks);
      pos=tablePoint(cam,size,laneLeft+row.x,row.y,7+index*.15);
      const k=scaleAt(cam,size,pos);
      w=row.width*k;h=row.height*k;
      roll=card.exhausted?-.34:midnight?.024*Math.sin(i*9+index*5+(yours?3:1)):0;
      tilt=-lens.pitch-(midnight?.19:.24);
      visible=row.gap;
    }else{
      const fan=handLayout(size,index,count);
      pos=tablePoint(cam,size,fan.x,fan.y-fan.height*.094*f.hover,35+index*.9);
      const k=scaleAt(cam,size,pos);
      w=fan.width*k;h=fan.height*k;
      tilt=-lens.pitch+.12+.1*f.hover;
      roll=-fan.fan*.126*(1-f.hover);
      visible=fan.spacing;
    }
    if(f.zone!==zone||f.down!==card.faceDown){
      f.flip=f.down!==card.faceDown;
      f.from.copy(f.zone?body.position:tablePoint(cam,size,district&&!district.yours?size.width*.92:size.width*.08,
        district&&!district.yours?size.fieldTop:size.handTop+size.handHeight*.6,15));
      f.start=now;f.zone=zone;f.down=card.faceDown;
    }
    const elapsed=calm?1:clamp((now-f.start)/duration,0,1);
    const k=1+f.hover*(unit?.13:midnight?.102:.085);
    body.position.copy(pos);body.rotation.set(tilt,midnight?lens.yaw*.8:0,roll,'YXZ');body.scale.set(w*k,h*k,1);
    const depth=held?250:focus?180:index*2+60;
    const node=(unit?field:hand).querySelector<HTMLElement>('[data-card-instance="'+CSS.escape(card.instanceId)+'"]')!;
    putHit(unit?node.parentElement!:node,body,laneLeft,unit?size.fieldTop:size.handTop,depth);
    property(node,'--visible-w',focus||index===count-1?size.width:visible);
    node.toggleAttribute('data-narrow',!focus&&index<count-1&&visible<46);
    const rowWidth=w/scaleAt(cam,size,pos);
    node.toggleAttribute('data-small',unit&&rowWidth<64);
    if(midnight&&unit){
      node.toggleAttribute('data-obscured',!focus&&index<count-1&&visible<rowWidth*.8);
      node.toggleAttribute('data-tiny',rowWidth<(data.focus===null?35:31));
    }
    node.toggleAttribute('data-landing',!held&&elapsed<.35);
    if(held&&pointer){
      body.position.copy(tablePoint(cam,size,pointer.x,Math.max(14,pointer.y-58),60));
      const b=scaleAt(cam,size,body.position)*Math.min(108,size.height*.16);
      body.scale.set(b*.72,b,1);
      const turn=midnight&&!calm?parseFloat(table.style.getPropertyValue('--bank')||'0')*Math.PI/280:0;
      body.rotation.set(-lens.pitch+.17,turn,midnight?clamp(.24*(.5-pointer.x/size.width),-.13,.13)-turn*.6:-.09);
    }else if(elapsed<1){
      moving=true;
      body.position.lerpVectors(f.from,pos,ease(elapsed));
      body.position.y+=Math.sin(Math.PI*elapsed)*h*.55;
      if(f.flip)body.rotation.y=-Math.PI*(1-elapsed);
      body.rotation.z+=.16*Math.sin(elapsed*Math.PI);
    }
    body.renderOrder=depth;
    body.material.depthTest=false;
    body.material.depthWrite=body.material.depthTest;
    edge.position.copy(body.position);edge.position.y-=3.4;
    edge.rotation.copy(body.rotation);edge.scale.copy(body.scale);edge.renderOrder=depth-.5;
    edge.material.color.set('#a78656');edge.material.depthTest=edge.material.depthWrite=body.material.depthTest;
    const shine=target||focus||held;
    if(midnight){
      shade.position.copy(body.position);
      shade.position.y-=held?18:5+8*f.hover;
      shade.position.x+=held?9:2+4*f.hover;
      shade.position.z+=held?12:3+4*f.hover;
      shade.rotation.copy(body.rotation);
      shade.scale.copy(body.scale).multiplyScalar(1.27+.08*f.hover);
      shade.renderOrder=depth-1;
      shade.material.depthTest=false;
    }else{
      flat(shade,body.position,w*1.92,h*1.7,0,roll);shade.position.z+=h*.08;
    }
    flat(glow,body.position,w*1.98,h*1.8,1,roll);
    glow.material.color.set(target?'#ffe595':tint);glow.material.opacity=shine?.88:.2;
    glow.visible=shine||!midnight&&(!unit||!secret);
  }
  function render(now:number) {
    moving=false;
    const u=calm?1:clamp((now-last)/115,.02,1);
    for(const key of ['yaw','pitch','orbit'] as const) {
      lens[key]=lerp(lens[key],angle[key],u);
      if(Math.abs(lens[key]-angle[key])>.0006)moving=true;
    }
    aim(cam,size,lens);seatDecks();placeSpell(now);
    const regions=data.view.regions.filter(r=>data.focus===null||r.index===data.focus);
    const slots=midnight?layoutPage(regions.length):regions.length;
    regions.forEach((r,i)=>{
      if(!r.cardId)return;
      const city=arrangeCity(r,i,slots,now);
      const district=districts.get(r.id)!;
      const mine=(c: Card)=>data.view.players.find(p=>p.id===c.controller)?.team===data.team;
      for(const yours of [false,true]){
        const cards=r.characters.filter(c=>mine(c)===yours);
        if(district.kind==='print'&&'unit' in city){
          district.vacant(yours,!cards.length,city,size,yours&&data.drag?.drop?.region===r.index);
          if(cards.length>=3&&!city.close){
            const side=yours?'mine':'opponent';
            const node=field.querySelector<HTMLElement>('#hg-region-'+r.index+' .hg-region-side[data-side='+side+']');
            const {spread}=midnightRank(size,city,cards.length,yours,0);
            if(node){
              node.toggleAttribute('data-packed',!!spread);
              if(spread){
                node.toggleAttribute('data-cell',spread.cell);
                node.toggleAttribute('data-slim',!!spread.limit&&spread.limit<40);
                property(node,'--mid-limit',spread.limit||city.lane);
                property(node,'--mid-x',spread.x);
                property(node,'--mid-y',spread.y-size.fieldTop);
              }
            }
          }
        }
        cards.forEach((c,j)=>placeCard(c,j,cards.length,now,{i,city,r,yours}));
      }
    });
    data.view.hand.forEach((card,i)=>placeCard(card,i,data.view.hand.length,now));
    stage.render();
    last=now;dirty=false;
  }

  function trace(a:Point,b:Point,color:string,elapsed:number) {
    const dx=b.x-a.x,dy=b.y-a.y;
    const cx=(a.x+b.x)/2-dy*.13,cy=(a.y+b.y)/2-Math.abs(dx)*.27;
    ink.save();ink.lineCap='round';ink.strokeStyle=color;
    ink.shadowBlur=9;ink.shadowColor=color;
    ink.beginPath();ink.moveTo(a.x,a.y);ink.quadraticCurveTo(cx,cy,b.x,b.y);
    ink.lineWidth=5;ink.globalAlpha=.32;ink.stroke();
    ink.globalAlpha=1;ink.lineWidth=1.5;ink.stroke();
    ink.fillStyle='#fff8cb';
    for(let i=0;i<4;i++){
      const u=(i/4+elapsed*.001)%1,v=1-u;
      ink.beginPath();ink.arc(a.x*v*v+2*cx*u*v+b.x*u*u,a.y*v*v+2*cy*u*v+b.y*u*u,2.1,0,tau);ink.fill();
    }
    ink.restore();
  }
  function cast(effect:StackEffect,time:number) {
    const {width:w,fieldTop:top,fieldHeight:h}=size;
    const source=spell.body.visible ? project(cam,size,spell.body.position) : {x:w*.71,y:top-4};
    const color=spellColor(effect);
    for(const id of effectTargets(effect)){
      const region=data.view.regions.find(r=>r.id===id||'region:'+r.index===id);
      const district=region&&districts.get(region.id);
      const figure=figures.get(id);
      let aim=district?.pos??(figure&&project(cam,size,figure.body.position));
      if(!aim){
        const key=CSS.escape(id);
        const el=root.querySelector<HTMLElement>('[data-player-zone="'+key+'"], [data-attachment-instance="'+key+'"], [data-card-instance="'+key+'"]');
        if(!el)continue;
        const rect=el.getBoundingClientRect();
        if(!rect.width)continue;
        const x=el.hasAttribute('data-player-zone')?Math.min(68,rect.width*.25):rect.width/2;
        aim={x:rect.left-bounds.left+x,y:clamp(rect.top-bounds.top+rect.height/2,top,top+h)};
      }
      trace(source,aim,color,time);
      ink.save();
      ink.translate(aim.x,aim.y);ink.rotate(-time*.00048);ink.globalAlpha=.86;
      const R=district?district.radius*1.15:figure?figure.body.scale.x/scaleAt(cam,size,figure.body.position)*.74:25;
      ink.strokeStyle=color;ink.lineWidth=2;ink.shadowColor=color;ink.shadowBlur=8;
      for(let i=0;i<6;i++){
        ink.beginPath();ink.arc(0,0,R,0,.63);ink.stroke();ink.rotate(tau/6);
      }
      ink.restore();
    }
  }
  function weather(air:ReturnType<typeof cityWeather>,radius:number,time:number){
    ink.save();
    const scale=clamp(radius/95,.56,1.7);
    if(air==='mist'){
      for(let i=0;i<3;i++){
        ink.globalAlpha=.12;
        const x=radius*(.47*Math.sin(time*.0005+i*2)-.93);
        ink.drawImage(light,x,radius*(i*.17-.59),radius*1.86,radius*.44);
      }
    }else{
      const rain=air==='rain',sun=air==='sun',rising=air==='bubbles'||sun;
      ink.fillStyle=air==='petals'?'#ff9da8':sun?'#ffc565':'#ccfaff';
      ink.strokeStyle='#b4e9ff';
      for(let i=0;i<(rain?29:17);i++){
        const t=(i*.807+time*(rain?.00093:.0002)*(1+i%3*.23))%1;
        const drift=rain?-.28*t:Math.sin(i+t*tau)*.13;
        const x=radius*((i*.618%1-.5)*1.87+drift);
        const y=radius*((rising?1-t:t)*1.5-1.19);
        ink.globalAlpha=(rain?.32:.67)*Math.sin(t*Math.PI);
        ink.beginPath();
        if(rain){ink.moveTo(x,y);ink.lineTo(x-2*scale,y+9*scale);ink.lineWidth=.84;ink.stroke()}
        else if(air==='petals'){ink.ellipse(x,y,3*scale,1.55*scale,i+t*tau,0,tau);ink.fill()}
        else if(air==='bubbles'){ink.arc(x,y,(1+i%4)*scale,0,tau);ink.lineWidth=.8;ink.stroke()}
        else {ink.arc(x,y,scale*(i%3*.55+1),0,tau);ink.fill()}
      }
    }
    ink.restore();
  }
  function lights(now:number) {
    const {width:w,height:h}=size;
    ink.clearRect(0,0,w,h);
    const time=calm?0:now;
    const heldCard=data.drag&&pointer&&figures.get(data.drag.card.instanceId);
    const origin=heldCard?project(cam,size,heldCard.body.position):undefined;
    for(const r of data.view.regions){
      if(data.quality==='low')break;
      const city=districts.get(r.id);
      if(!city)continue;
      const {pos:p,radius}=city;
      if(city.kind==='print'){
        const h=city.height;
        if(p.x+radius*1.6<0||p.x-radius*1.6>w)continue;
        ink.save();
        ink.translate(p.x,p.y);
        const air=r.name==='京都'?'snow':cityWeather(r.name);
        if(city.winter&&city.rise)aurora(ink,radius,h,time,city.rise);
        if(air==='snow')snowfall(ink,radius,h,time,city.rise,calm,origin&&{x:origin.x-p.x,y:origin.y-p.y});
        ink.beginPath();ink.roundRect(-radius*.962,-h*.46,radius*1.924,h*.92,6);ink.clip();
        ink.globalCompositeOperation='lighter';
        if(air==='rain')nightRain(ink,radius,h,time,city.rise);
        else if(air!=='snow'){
          ink.save();ink.translate(0,h*.18);ink.scale(1,h/(radius*2.24));
          weather(air,radius,time);ink.restore();
        }
        if(r.name==='伦敦'||r.name==='京都'){
          const a=r.name==='伦敦'?-radius*.62:radius*.47;
          ink.globalAlpha=.42+.10*Math.sin(time*.004)+.04*Math.sin(time*.011);
          ink.drawImage(light,a-h*.13,-h*.18,h*.26,h*.26);
        }
        if(city.rise){
          ink.globalAlpha=city.rise*.13;ink.drawImage(light,-radius*.76,-h*.06,1.52*radius,h*.41);
          ink.globalAlpha=city.rise*.22;ink.scale(1,.48);ink.rotate(time*.00049);
          const d=Math.min(h*1.12,1.51*radius);
          ink.drawImage(ring,-d/2,-d/2,d,d);
        }
        ink.restore();
        continue;
      }
      const mood=cityMood(r.influence[data.team],r.influence[1-data.team],r.threshold,r.destroyed??false);
      const step=data.view.step.match(/^region:(\d+):(\w+)/);
      const fight=Number(step?.[1])===r.index;
      const at=data.drag?.drop?.region===r.index;
      const aura=data.view.stack.some(e=>e.region===r.index)||fight||at||mood.near;
      const tint=fight?(step?.[2]==='combat'?'#ff784b':step?.[2]==='influence'?'#ffd07d':'#93eeff'):at?'#8affdc':mood.color;
      const R=radius*1.04;
      ink.save();
      ink.translate(p.x,p.y);
      const k=Math.sin(lens.pitch);
      ink.lineCap='round';ink.lineWidth=aura?2.6:1.3;
      for(const side of [0,1]){
        const n=r.influence[side===0?data.team:1-data.team];
        if(!n)continue;
        ink.strokeStyle=side===0?'#4bffda':'#ff8869';ink.shadowColor=ink.strokeStyle;ink.shadowBlur=7;
        const from=side*Math.PI+.08;
        ink.beginPath();ink.ellipse(0,0,R,R*k,0,from,from+(Math.PI-.16)*Math.min(1,n/Math.max(1,r.threshold)));ink.stroke();
      }
      ink.restore();ink.save();
      ink.translate(p.x,p.y);
      if(aura){
        ink.save();ink.scale(1,k);ink.rotate(time*.00032);
        ink.globalAlpha=.6;ink.drawImage(ring,-R*1.12,-R*1.12,R*2.24,R*2.24);ink.restore();
        const g=ink.createLinearGradient(0,-R*1.43,0,R*.15);
        g.addColorStop(0,tint+'00');g.addColorStop(1,tint+'51');ink.fillStyle=g;
        ink.beginPath();ink.moveTo(-R*.61,-R*1.43);ink.lineTo(-R*.36,0);
        ink.lineTo(R*.36,0);ink.lineTo(R*.61,-R*1.43);ink.fill();
      }
      ink.globalCompositeOperation='lighter';
      if(!r.destroyed)weather(cityWeather(r.name),R,time);
      const count=aura?36:12;
      for(let i=0;i<count;i++){
        const v=(i*.618+time*(aura?.00032:.00011))%1;
        const a=i*2.4+time*.00019;
        const x=R*Math.cos(a)*(.94+.18*Math.sin(i)),y=k*R*Math.sin(a)-R*v*(aura?1.58:.88);
        ink.fillStyle=mood.contested?(i%2?'#ffa290':'#87ffe0'):tint;
        ink.globalAlpha=.84*Math.sin(v*Math.PI);
        const s=i%3===0?1.9:1.15;
        ink.fillRect(x,y,s,s);
      }
      ink.restore();
    }

    if(midnight&&!calm&&data.quality!=='low'){
      for(const [id,figure] of figures){
        const held=id===data.drag?.card.instanceId;
        if(held||figure.hover>.02&&figure.hover<.985){
          glint(ink,cornersOf(cam,size,figure.body.matrixWorld),held&&pointer?pointer.x/w:figure.hover*2-.5);
        }
      }
      ink.save();
      ink.fillStyle='#ffe3a7';
      for(let i=0;i<32;i++){
        const v=(i*.379+time*.00003)%1;
        ink.globalAlpha=Math.sin(v*Math.PI)*.33;
        const x=(i*.618%1)*w+12*Math.sin(i+time*.0005);
        ink.beginPath();ink.arc(x,h*(1-v),.4+i%3*.4,0,tau);ink.fill();
      }
      ink.restore();
    }
    if(data.effect&&!data.drag)cast(data.effect,time);
    const drop=data.drag?.drop;
    if(data.drag&&pointer&&origin){
      const color=drop?.kind==='conceal'?'#ba8aff':data.drag.card.cardId==='JZ54'?'#ff634a':drop?'#6affd8':'#efcb81';
      const hand=handLayout(size,data.view.hand.findIndex(c=>c.instanceId===data.drag!.card.instanceId),data.view.hand.length);
      trace(hand,origin,color,time);
      trace(origin,pointer,color,time);
      ink.strokeStyle=color;ink.lineWidth=1.8;
      ink.beginPath();ink.ellipse(pointer.x,pointer.y,21,13,0,0,tau);ink.stroke();
    }
    for(let i=drift.length-1;i>=0;i--){
      const q=drift[i],t=(now-q.start)/duration;
      if(t>=1||calm){drift.splice(i,1);continue}
      ink.save();ink.translate(q.x,q.y);ink.globalAlpha=1-t;
      ink.fillStyle=ink.strokeStyle=q.color;
      ink.shadowColor=q.color;ink.shadowBlur=8;
      const width=25+ease(t)*Math.min(h*.12,92);
      ink.lineWidth=2;ink.beginPath();ink.ellipse(0,0,width,width*.62,0,0,tau);ink.stroke();
      for(let j=0;j<23;j++){
        const a=j*tau/23,rad=width*(.65+.4*Math.sin(j*4));
        ink.fillRect(rad*Math.cos(a),rad*.56*Math.sin(a)-(q.kind==='burn'?95:20)*t,2.3,3.8);
      }
      ink.restore();
    }
    for(let i=values.length-1;i>=0;i--){
      const e=values[i],t=(now-e.start)/(duration*1.8);
      const unit=figures.get(e.id);
      if(t>=1||!unit||calm){values.splice(i,1);continue}
      const {x,y}=project(cam,size,unit.body.position);
      ink.save();ink.font='bold 21px sans-serif';ink.globalAlpha=1-t*t;ink.textAlign='center';
      ink.lineWidth=4;ink.strokeStyle='#030813';ink.fillStyle=e.color;
      ink.strokeText(e.label,x,y-16-40*t);ink.fillText(e.label,x,y-16-40*t);ink.restore();
    }
  }

  function refreshMotion() {
    calm=reduced.matches||data.motion==='off';
    duration=data.motion==='fast'?245:580;dirty=true;
  }
  function update(frame: BattleFrame) {
    const restored = data?.view.practice?.branch !== frame.view.practice?.branch;
    const previous = restored ? undefined : data;
    if (restored) {
      drift.length = 0;
      values.length = 0;
      stats.clear();
    }
    if(previous?.quality!==frame.quality)resizing=true;
    data=frame;refreshMotion();
    const {view,focus}=data;
    if(!data.drag)pointer=null;
    const regions=view.regions.filter(r=>r.cardId&&(focus===null||focus===r.index));
    const cards=[...view.hand,...regions.flatMap(r=>r.characters)];
    const now=performance.now();
    for(const [id,state] of districts){
      if(!regions.some(r=>r.id===id)){
        if(previous?.focus===focus)drift.push({...state.pos,start:now,color:'#ffcc70',kind:'score'});
        state.dispose();districts.delete(id);
      }
    }
    for(const r of regions)if(!districts.has(r.id))districts.set(r.id,district(r));
    for(const [id,unit] of figures){
      if(!cards.some(c=>c.instanceId===id)){
        if(previous?.focus===focus && unit.zone!=='hand' && size)
          drift.push({...project(cam,size,unit.body.position),start:now,color:'#ff7843',kind:'burn'});
        unit.dispose();figures.delete(id);stats.delete(id);
      }
    }
    for(const card of cards){
      const id=card.instanceId;
      if(!figures.has(id))figures.set(id,figure());
      const damage=card.faceDown?0:card.damage??0;
      const old=stats.get(id)??damage;
      if(old!==damage)values.push({id,start:now,label:(old>damage?'+':'')+(old-damage),color:old>damage?'#7bffca':'#ff9473'});
      stats.set(id,damage);
    }
    if(previous?.focus!==focus||!previous){
      if(midnight&&focus!==null&&sliding)returnTo=page!.first;
      lens.yaw=angle.yaw=0;
      lens.orbit=angle.orbit=0;
      angle.pitch=focus===null?seat.pitch:midnight?.81:.67;
    }
    if(previous?.drag!==frame.drag&&frame.drag)readPointer();
    if(previous&&previous.view.version!==view.version&&previous.focus===focus){
      const next=view.stack.at(-1);
      for(const r of regions){
        const before=previous?.view.regions.find(a=>a.id===r.id);
        if(before?.characters.length!==r.characters.length||
            (next?.region===r.index&&next.id!==previous?.view.stack.at(-1)?.id)||
            (midnight&&r.characters.some(c=>before.characters.find(old=>old.instanceId===c.instanceId)?.faceDown!==c.faceDown))){
          const city=districts.get(r.id)!;
          if(city.kind==='print')city.awaken(now,duration);
          drift.push({...city.pos,start:now,color:'#ffe78d',kind:'land'});
        }
      }
    }
  }
  function readPointer() {
    if(!bounds)return;
    pointer={x:parseFloat(table.style.getPropertyValue('--fly-x'))-bounds.left,
      y:parseFloat(table.style.getPropertyValue('--fly-y'))-bounds.top};
    dirty=true;
  }
  let start:{x:number;y:number;id:number;yaw:number;pitch:number;orbit:number;offset:number}|undefined, dragged=false;
  function down(e:PointerEvent){
    dragged=false;
    if(!e.isPrimary||e.button!==0||!(e.target instanceof Element)||!field.contains(e.target)||
      e.target.closest('.hg-mounted-object,.astral-zoom,.astral-nav')||(!sliding&&e.target.closest('.hg-region-piece'))||data.drag)return;
    start={x:e.clientX,y:e.clientY,id:e.pointerId,offset:field.scrollLeft,...angle};
  }
  function move(e:PointerEvent){
    if(data.drag){pointer={x:e.clientX-bounds.left,y:e.clientY-bounds.top};dirty=true;return}
    if(!start||start.id!==e.pointerId)return;
    const dx=e.clientX-start.x,dy=e.clientY-start.y;
    if(!dragged&&Math.hypot(dx,dy)<7)return;
    if(!dragged){root.setPointerCapture(e.pointerId);dragged=true}
    if(sliding){field.scrollLeft=start.offset-dx;return}
    const lim=lensLimits(size);
    if(data.focus!==null)angle.orbit=start.orbit+dx/size.width*tau*1.5;
    else angle.yaw=clamp(start.yaw-dx/size.width*.7,-lim,lim);
    angle.pitch=clamp(start.pitch-dy/size.fieldHeight,midnight?.77:.6,1.35);
    dirty=true;
  }
  const up=()=>{
    if(start&&dragged&&sliding)slide(0);
    start=undefined;
  };
  function click(e:MouseEvent){
    if(dragged&&e.detail){dragged=false;e.stopPropagation();e.preventDefault()}
  }
  function cameraMode(overhead:boolean) {
    angle.orbit=angle.yaw=0;angle.pitch=overhead?1.34:seat.pitch;dirty=true;
  }
  const observer=new ResizeObserver(()=>{resizing=true});
  for(const box of [root,field,hand])observer.observe(box);
  if(midnight)field.addEventListener('scroll',scroll);
  root.addEventListener('pointerdown',down);
  root.addEventListener('pointermove',move);
  window.addEventListener('pointerup',up);window.addEventListener('pointercancel',up);
  root.addEventListener('click',click,true);
  reduced.addEventListener('change',refreshMotion);
  const slow=slowFrames();
  let effectsAt=0;
  function tick(now:number){
    if(!connected)return;
    request=requestAnimationFrame(tick);
    if(slow(data?.quality==='auto'&&!document.hidden?now:null))data.onSlow();
    if(!data||document.hidden)return;
    if(resizing)measure();
    if(resizing)return;
    const draw=dirty||moving&&now-last>=(stage.hardware?25:70);
    if(draw)render(now);
    const animated=data.quality!=='low'||drift.length||values.length;
    if(draw||(!calm&&animated&&now-effectsAt>(stage.hardware?45:75))){lights(now);effectsAt=now}
  }
  request=requestAnimationFrame(tick);
  return {update,cameraMode,slide,allDistricts,dispose(){
    connected=false;
    observer.disconnect();cancelAnimationFrame(request);
    if(midnight){
      field.removeEventListener('scroll',scroll);
      field.removeAttribute('data-sliding');field.style.removeProperty('--slot');
    }
    root.removeEventListener('pointerdown',down);
    root.removeEventListener('pointermove',move);
    window.removeEventListener('pointerup',up);window.removeEventListener('pointercancel',up);
    root.removeEventListener('click',click,true);reduced.removeEventListener('change',refreshMotion);
    spell.dispose();figures.forEach(f=>f.dispose());districts.forEach(city=>city.dispose());stage.dispose();
  }};
}
