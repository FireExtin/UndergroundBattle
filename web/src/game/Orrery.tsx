import { useEffect, useRef } from 'react';
import { AdditiveBlending, BufferGeometry, CanvasTexture, Color, Float32BufferAttribute, Matrix4, Mesh, MeshBasicMaterial, PerspectiveCamera, Points, PointsMaterial, Scene, Vector3, WebGLRenderer } from 'three';
import { dialGeometry, modelGeometry } from './miniature';
import type { City } from './cityPaint';

// Project the same mesh in software on devices without a WebGL 2 context.
function painter(ctx: CanvasRenderingContext2D, mesh: Mesh, camera: PerspectiveCamera) {
  const {position, color}=mesh.geometry.attributes;
  const rgb=new Color(), mat=new Matrix4(), v=new Vector3();
  const xs=new Float32Array(position.count), ys=xs.slice(), zs=xs.slice();
  const fills:string[]=[], order:number[]=[];
  for(let i=0;i<position.count;i+=3) fills[i/3]=rgb.fromBufferAttribute(color,i).getStyle();
  return () => {
    const w=ctx.canvas.width/2,h=ctx.canvas.height/2;
    mat.multiplyMatrices(camera.projectionMatrix,camera.matrixWorldInverse).multiply(mesh.matrixWorld);
    for(let i=0;i<position.count;i++){
      v.fromBufferAttribute(position,i).applyMatrix4(mat);
      xs[i]=(1+v.x)*w;ys[i]=(1-v.y)*h;zs[i]=v.z;
    }
    order.length=0;
    for(let i=0;i<position.count;i+=3) {
      if((xs[i+1]-xs[i])*(ys[i+2]-ys[i]) >= (ys[i+1]-ys[i])*(xs[i+2]-xs[i]))continue;
      zs[i]+=zs[i+1]+zs[i+2];order.push(i);
    }
    order.sort((a,b)=>zs[b]-zs[a]);
    for(const i of order){
      ctx.fillStyle=fills[i/3];ctx.beginPath();ctx.moveTo(xs[i],ys[i]);ctx.lineTo(xs[i+1],ys[i+1]);ctx.lineTo(xs[i+2],ys[i+2]);ctx.fill();
    }
  };
}

function sparkMap() {
  const c=document.createElement('canvas');c.width=c.height=32;
  const ctx=c.getContext('2d')!, g=ctx.createRadialGradient(16,16,0,16,16,16);
  g.addColorStop(0,'white');g.addColorStop(.18,'#ffffffe0');g.addColorStop(.44,'#ffffff46');g.addColorStop(1,'#ffffff00');
  ctx.fillStyle=g;ctx.fillRect(0,0,32,32);return new CanvasTexture(c);
}

export default function Orrery({city, tone, active=false}: {city?:City; tone:string; active?:boolean}) {
  const canvas=useRef<HTMLCanvasElement>(null);
  const params=useRef({tone,active});
  useEffect(()=>{params.current={tone,active}},[tone,active]);
  useEffect(()=>{
    const node=canvas.current!, calm=matchMedia('(prefers-reduced-motion: reduce)');
    const context=node.getContext('webgl2',{alpha:true,antialias:true,powerPreference:'low-power'});
    const renderer=context ? new WebGLRenderer({canvas:node,context,alpha:true,antialias:true}) : null;
    const ctx=renderer?null:node.getContext('2d')!;
    node.dataset.renderer=renderer?'webgl':'canvas';
    const camera=new PerspectiveCamera(34,1,.1,100), scene=new Scene();
    const material=new MeshBasicMaterial({vertexColors:true});
    const base=new Mesh(dialGeometry(),material), model=city?new Mesh(modelGeometry(city),material):null;
    scene.add(base);if(model)scene.add(model);
    const project=ctx?[base,...(model?[model]:[])].map(m=>painter(ctx,m,camera)):[];
    const dust=new BufferGeometry(), coords=new Float32Array(190*3);
    dust.setAttribute('position',new Float32BufferAttribute(coords,3));
    const sprite=sparkMap(), lights=new PointsMaterial({size:.17,map:sprite,transparent:true,depthWrite:false,blending:AdditiveBlending});
    const stars=new Points(dust,lights);stars.frustumCulled=false;scene.add(stars);
    const point=new Vector3();
    let resizePending=true;
    let yaw=0,target=0,pitch=.43,tilt=.43,tracking:number|undefined,px=0,py=0;
    let distance=14, auto=true, frame=0,last=-200,clock=0,visible=true,dirty=true;
    const move=(e:PointerEvent)=>{
      if(!city){
        target=(e.clientX/innerWidth-.5)*.22;
        tilt=.71+(e.clientY/innerHeight-.5)*.14;
      } else if(e.pointerId===tracking){
        target+=(e.clientX-px)*5/node.clientWidth;
        tilt=Math.max(.17,Math.min(1.15,tilt+(e.clientY-py)*2/node.clientHeight));
        px=e.clientX;py=e.clientY;dirty=true;
      }
    };
    const down=(e:PointerEvent)=>{
      if(!city||!e.isPrimary)return;
      node.setPointerCapture(e.pointerId);tracking=e.pointerId;px=e.clientX;py=e.clientY;auto=false;
    };
    const release=()=>{tracking=undefined};
    const reset=()=>{auto=true;target=0;tilt=.43;dirty=true};
    const start=performance.now();
    function render(time:number){
      frame=requestAnimationFrame(render);
      const {active,tone}=params.current;
      if(!visible||document.hidden||time-last<(renderer?(city?32:42):(city?65:100)))return;
      if(resizePending)resize();
      if(calm.matches&&!dirty&&lights.color.getHexString()===tone.slice(1))return;
      dirty=false;last=time;
      if(!calm.matches)clock=(time-start)/1000;
      const k=calm.matches?1:.18;
      yaw+=(target-yaw)*k;pitch+=(tilt-pitch)*k;
      const elev=city?pitch:calm.matches?.72:pitch;
      const range=distance+(city?Math.max(0,elev-.43)*6:0);
      camera.position.set(0,Math.sin(elev)*range+(city?1.13:0),Math.cos(elev)*range);
      camera.lookAt(0,city?1.13:0,0);camera.updateMatrixWorld();
      const angle=city?yaw+(auto?.25+Math.sin(clock*.39)*.45:0):clock*.042+(calm.matches?0:yaw);
      base.rotation.y=angle;
      if(model){
        model.rotation.y=angle;
        model.scale.y=calm.matches?1:1-Math.pow(Math.max(0,1-clock/.72),3);
      }
      lights.color.set(tone);lights.size=active?.3:.19;
      const positions=dust.attributes.position;
      for(let i=0;i<positions.count;i++){
        const u=(i*.618+clock*(active?.58:.12))%1;
        const a=i*2.4+clock*(i%2?-.24:.22),r=i%3?3.46+.22*Math.sin(i):4.26;
        if(!active && i%3===0 && (city==='京都'||city==='莫斯科'||city==='沉没的废墟')) {
          const rise=city==='沉没的废墟'?u:1-u;
          positions.setXYZ(i,3*Math.sin(a*1.5)+Math.cos(u*11)*.36,rise*4.64,2.55*Math.cos(a));
        } else positions.setXYZ(i,r*Math.sin(a),.13+u*u*(active?4.1:1.8),r*Math.cos(a));
      }
      positions.needsUpdate=true;
      if(renderer)renderer.render(scene,camera);
      else {
        scene.updateMatrixWorld();ctx!.clearRect(0,0,node.width,node.height);
        project.forEach(draw=>draw());
        ctx!.fillStyle=tone;
        for(let i=0;i<positions.count;i++){
          point.fromBufferAttribute(positions,i).project(camera);
          const size=node.height*(active?.005:.003)*(1+i%3*.28);
          ctx!.fillRect((1+point.x)*node.width/2,(1-point.y)*node.height/2,size,size);
        }
      }
    }
    function resize(){
      resizePending=false;
      const w=node.clientWidth,h=node.clientHeight;
      if(!w||!h)return;
      const dpi=Math.min(devicePixelRatio,city?1.75:1.22);
      if(renderer)renderer.setSize(Math.round(w*dpi),Math.round(h*dpi),false);
      else {node.width=w*dpi;node.height=h*dpi}
      camera.aspect=w/h;camera.updateProjectionMatrix();
      distance=city?Math.max(14,15.6/camera.aspect):Math.max(5.95,9.6/camera.aspect);dirty=true;
    }
    const observer=new ResizeObserver(()=>{resizePending=true});
    const visibility=new IntersectionObserver(([entry])=>{visible=entry.isIntersecting});
    observer.observe(node);visibility.observe(node);
    const surface=city?node:window;
    surface.addEventListener('pointermove',move as EventListener);
    node.addEventListener('pointerdown',down);node.addEventListener('lostpointercapture',release);
    node.addEventListener('dblclick',reset);calm.addEventListener('change',reset);
    frame=requestAnimationFrame(render);
    return ()=>{
      cancelAnimationFrame(frame);observer.disconnect();visibility.disconnect();
      surface.removeEventListener('pointermove',move as EventListener);
      node.removeEventListener('pointerdown',down);node.removeEventListener('lostpointercapture',release);
      node.removeEventListener('dblclick',reset);calm.removeEventListener('change',reset);
      material.dispose();base.geometry.dispose();model?.geometry.dispose();dust.dispose();sprite.dispose();lights.dispose();renderer?.dispose();
    };
  },[city]);
  return <canvas ref={canvas} className="orrery-canvas" aria-hidden="true" />;
}
