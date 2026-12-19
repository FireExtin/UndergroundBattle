import { Matrix4, PerspectiveCamera, Plane, Raycaster, Vector2, Vector3 } from 'three';
import type { Card, StackEffect } from './types';
import { cardScanUrl } from './cardScans';

export type BoardSize = {
  width: number; height: number;
  fieldTop: number; fieldHeight: number;
  handTop: number; handHeight: number;
};
export type Lens = { yaw: number; pitch: number };
export type Point = { x: number; y: number };
export const seated: Lens = {yaw: 0, pitch: .77};
export const clamp = (v: number, min: number, max: number) => Math.min(max, Math.max(min,v));

// The front of a secret stays off the table even when its controller may read it.
export function faceOf(card: Card) {
  return card.faceDown || card.kind === 'asset' ? undefined : cardScanUrl(card.cardId);
}

export function effectTargets(effect:StackEffect) {
  const ids=effect.targetSummaries?.filter(t=>t.status!=='missing').map(t=>t.instanceId)
    ?? effect.targets ?? (effect.targetId?[effect.targetId]:[]);
  return new Set(effect.region===undefined?ids:[...ids,'region:'+effect.region]);
}

export function cityMood(mine: number, theirs: number, threshold: number, destroyed: boolean) {
  return {
    color: destroyed ? '#a8846b' : mine > theirs ? '#4cffe1' : mine < theirs ? '#ff785d' : '#ffc970',
    near: !destroyed && threshold > 1 && Math.max(mine, theirs) >= threshold - 1,
    contested: !destroyed && mine > 0 && theirs > 0,
  };
}

export function lensLimits({width,fieldHeight}: BoardSize) {
  return Math.min(.23, .32*fieldHeight/width);
}

export function aim(camera: PerspectiveCamera, size: BoardSize, lens: Lens) {
  const {width,height} = size;
  const distance = height / (2 * Math.tan(camera.fov*Math.PI/360));
  const yaw = clamp(lens.yaw, -lensLimits(size), lensLimits(size));
  const pitch = clamp(lens.pitch,.6,1.35);
  camera.aspect = width/height;
  camera.far = distance*6;
  camera.position.setFromSphericalCoords(distance, Math.PI/2-pitch, yaw);
  camera.lookAt(0,0,0);
  camera.updateProjectionMatrix();
  camera.updateMatrixWorld();
}

export function property(el: HTMLElement, key: string, v:number) {
  const px=v.toFixed(1)+'px';
  if(el.style.getPropertyValue(key)!==px)el.style.setProperty(key,px);
}

const ray = new Raycaster(), plane = new Plane(new Vector3(0,1,0)), ndc = new Vector2();
// Lay out in a neutral view once. The live camera then orbits the same world positions.
export function tablePoint(camera: PerspectiveCamera, size: BoardSize, x: number, y: number, elevation = 0) {
  ray.setFromCamera(ndc.set(2*x/size.width-1, 1-2*y/size.height),camera);
  plane.constant = -elevation;
  return ray.ray.intersectPlane(plane,new Vector3())!;
}

export function project(camera: PerspectiveCamera, size: BoardSize, world: Vector3): Point {
  const p = world.clone().project(camera);
  return {x:(1+p.x)*size.width/2,y:(1-p.y)*size.height/2};
}

export function scaleAt(camera: PerspectiveCamera, size: BoardSize, point: Vector3) {
  return -point.clone().applyMatrix4(camera.matrixWorldInverse).z * 2*Math.tan(camera.fov*Math.PI/360)/size.height;
}

const m = new Matrix4();
const corners = [[-.5,.5],[.5,.5],[.5,-.5],[-.5,-.5]];
export function cornersOf(camera: PerspectiveCamera, size: BoardSize, matrix: Matrix4) {
  m.multiplyMatrices(camera.projectionMatrix,camera.matrixWorldInverse).multiply(matrix);
  return corners.map(([x,y])=>{
    const p=new Vector3(x,y,0).applyMatrix4(m);
    return {x:(1+p.x)*size.width/2,y:(1-p.y)*size.height/2};
  });
}

export function cityLayout(size: BoardSize, index: number, count: number, close: boolean) {
  const {width,fieldTop,fieldHeight:h} = size;
  const lane = width/count;
  const flanks = (close && width > h*1.32) || (h<247 && lane>h*1.02);
  const diameter = Math.min(lane*(flanks?.48:count>3?.86:.81), h*(flanks?.7:close?.5:.378));
  return {lane,x:lane*(index+.5),y:fieldTop+h*(flanks&&h>=247?.51:close?.446:.414),diameter,flanks};
}

// A rotating camera may move the scenery. Keep every rank inside its own playable lane.
export function rankLayout(size: BoardSize, lane: number, n: number, yours: boolean, index=0, flanks=false) {
  const {fieldHeight:h,fieldTop} = size;
  const height = Math.min(flanks?210:155, h*(flanks?.345:yours?.219:.184), lane*(flanks?.196:1.05));
  const width = height*.77;
  const space = flanks ? lane*.242 : lane*.94;
  const gap = Math.min(width+8,(space-width)/Math.max(n-1,1));
  const x = (flanks?(yours?.15:.85):.5)*lane + gap*(index-(n-1)/2);
  const y = fieldTop + h*(flanks?(h<247?yours?.674:.32:.51):yours?.86:.139);
  return {x,y,width,height,gap};
}

export function handLayout(size: BoardSize, index: number, count: number) {
  const {width,handTop,handHeight:h} = size;
  const span = width - (width<600?32:Math.min(width*.18,156));
  // Reserve a separate row below the cards for action hints on portrait phones.
  const limit = width < 600 ? Math.min(h*.65,Math.max(44,span/count)/.716) : h*.806;
  const cardHeight = Math.min(limit,213,width*.304);
  const cardWidth = cardHeight*.716;
  const spacing = Math.min(cardWidth*1.026, (span-cardWidth)/Math.max(1,count-1));
  const offset = index-(count-1)/2;
  const fan = offset/Math.max(2.5,(count-1)/2);
  return {x:width/2+offset*spacing,y:handTop+h*(.475+fan*fan*.054),width:cardWidth,height:cardHeight,fan,spacing};
}
