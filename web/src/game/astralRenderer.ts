import {
  AdditiveBlending, CanvasTexture, DoubleSide, Matrix4, Mesh, MeshBasicMaterial, NormalBlending,
  PerspectiveCamera, PlaneGeometry, Scene, SRGBColorSpace, Vector3, WebGLRenderer, type BufferGeometry,
} from 'three';
import { paper } from './astralArt';
import { type BoardSize, type Point, cornersOf, project, scaleAt } from './astralLayout';
import { painter } from './meshPainter';

export type Piece = Mesh<BufferGeometry,MeshBasicMaterial>;

// Software projection for browsers without WebGL 2. Subdivide the cloth so its rings
// retain perspective, while a small card needs only the two triangles on its face.
function paintQuad(c: CanvasRenderingContext2D, image: HTMLCanvasElement, mesh:Piece, camera:PerspectiveCamera, size:BoardSize) {
  const cells=mesh.renderOrder===0?12:1;
  const dx=image.width/cells, dy=image.height/cells;
  function triangle(origin:Point, right:Point, bottom:Point, x:number,y:number,s:number) {
    c.save();
    c.transform((right.x-origin.x)/dx,(right.y-origin.y)/dx,(bottom.x-origin.x)/dy,(bottom.y-origin.y)/dy,origin.x,origin.y);
    const pad = .6*dx/Math.max(Math.hypot(right.x-origin.x,right.y-origin.y),1);
    c.beginPath();c.moveTo(-pad,-pad);c.lineTo(dx+pad*2,-pad);c.lineTo(-pad,dy+pad*2);c.closePath();c.clip();
    c.scale(s,s);c.drawImage(image,-x,-y);c.restore();
  }
  if(cells===1){
    const [a,b,d,e]=cornersOf(camera,size,mesh.matrixWorld);
    triangle(a,b,e,0,0,1);triangle(d,e,b,dx,dy,-1);
    return;
  }
  // Subdivide in world space. Interpolating the four screen corners would slide
  // the compass away from its centre as the camera tilts.
  const matrix=new Matrix4().multiplyMatrices(camera.projectionMatrix,camera.matrixWorldInverse).multiply(mesh.matrixWorld);
  const rows=Array.from({length:cells+1},(_,j)=>Array.from({length:cells+1},(_,i)=>{
    const v=new Vector3(i/cells-.5,.5-j/cells,0).applyMatrix4(matrix);
    return {x:(1+v.x)*size.width/2,y:(1-v.y)*size.height/2,z:v.z};
  }));
  for(let i=0;i<cells;i++)for(let j=0;j<cells;j++){
    const a=rows[j][i],b=rows[j][i+1],d=rows[j+1][i+1],e=rows[j+1][i];
    if(Math.max(a.z,b.z,d.z,e.z)>1 || Math.min(a.y,b.y)>size.height || Math.max(d.y,e.y)<0)continue;
    triangle(a,b,e,i*dx,j*dy,1);
    triangle(d,e,b,(i+1)*dx,(j+1)*dy,-1);
  }
}

// Measure animation callbacks, not the deliberately throttled redraws.
export function slowFrames() {
  let previous: number | null = null, count = 0;
  return (now: number | null) => {
    count = previous !== null && now !== null && now - previous > 65 ? count + 1 : 0;
    previous = now;
    return count === 6;
  };
}

export function createStage(canvas: HTMLCanvasElement, onLoss: () => void) {
  const context=canvas.getContext('webgl2',{alpha:true,antialias:true,powerPreference:'low-power'});
  const gl=context ? new WebGLRenderer({canvas,context,alpha:true,antialias:true}) : undefined;
  const ink=gl ? null : canvas.getContext('2d')!;
  canvas.dataset.renderer=gl?'webgl':'software';
  canvas.addEventListener('webglcontextlost',onLoss);
  const scene=new Scene(), camera=new PerspectiveCamera(33,1,1);
  const square=new PlaneGeometry(1,1);
  const textures=new Map<HTMLCanvasElement,CanvasTexture>();
  const pieces: Piece[]=[];
  const software=new Map<Piece,()=>void>();
  let size: BoardSize;
  let dpi=1;
  function resize(next:BoardSize, low:boolean) {
    size=next;
    dpi=Math.min(window.devicePixelRatio||1,low?1:gl?2:1.55,Math.sqrt(3_200_000/(size.width*size.height)));
    const w=Math.round(size.width*dpi),h=Math.round(size.height*dpi);
    if(gl)gl.setSize(w,h,false);
    else {canvas.width=w;canvas.height=h;ink!.imageSmoothingQuality='medium'}
  }
  function texture(image: HTMLCanvasElement) {
    let item=textures.get(image);
    if(!item){
      item=new CanvasTexture(image);item.colorSpace=SRGBColorSpace;
      if(gl)item.anisotropy=Math.min(4,gl.capabilities.getMaxAnisotropy());
      textures.set(image,item);
    }
    return item;
  }
  function add(geometry:BufferGeometry,material:MeshBasicMaterial,order:number) {
    const mesh=new Mesh(geometry,material);
    mesh.renderOrder=order;scene.add(mesh);pieces.push(mesh);return mesh;
  }
  function sheet(image:HTMLCanvasElement,order:number,blend:'glow'|'shade'|'solid'='solid') {
    return add(square,new MeshBasicMaterial({
      map:texture(image),side:DoubleSide,transparent:true,depthWrite:blend==='solid',
      blending:blend==='glow'?AdditiveBlending:NormalBlending,alphaTest:blend==='solid'?.14:0
    }),order);
  }
  function solid(geometry:BufferGeometry,order:number) {
    const mesh=add(geometry,new MeshBasicMaterial({vertexColors:true,transparent:true}),order);
    if(ink){
      const layer=paper(1);
      const paint=painter(layer,mesh,camera);
      const last=new Matrix4(),next=new Matrix4();
      geometry.computeBoundingSphere();
      let left=0,top=0;
      software.set(mesh,()=>{
        next.multiplyMatrices(camera.projectionMatrix,camera.matrixWorldInverse).multiply(mesh.matrixWorld);
        if(!last.equals(next)){
          last.copy(next);
          const sphere=geometry.boundingSphere!;
          const centre=mesh.localToWorld(sphere.center.clone());
          const pos=project(camera,size,centre);
          const radius=Math.ceil(sphere.radius * mesh.matrixWorld.getMaxScaleOnAxis() * 1.28 * dpi / scaleAt(camera,size,centre));
          left=Math.floor(pos.x*dpi)-radius;top=Math.floor(pos.y*dpi)-radius;
          layer.canvas.width=layer.canvas.height=radius*2;
          paint(canvas.width/2,canvas.height/2,left,top);
        }
        ink.drawImage(layer.canvas,left/dpi,top/dpi,layer.canvas.width/dpi,layer.canvas.height/dpi);
      });
    }
    return mesh;
  }
  function remove(mesh: Piece) {
    pieces.splice(pieces.indexOf(mesh),1);
    scene.remove(mesh);software.delete(mesh);
    if(mesh.geometry!==square && !pieces.some(p=>p.geometry===mesh.geometry))mesh.geometry.dispose();
    mesh.material.dispose();
  }
  function release(image:HTMLCanvasElement) {
    textures.get(image)?.dispose();textures.delete(image);
  }
  const tinted=new Map<string,HTMLCanvasElement>();
  function render() {
    scene.updateMatrixWorld();
    if(gl){gl.render(scene,camera);return}
    ink!.setTransform(dpi,0,0,dpi,0,0);
    ink!.clearRect(0,0,size.width,size.height);
    pieces.sort((a,b)=>a.renderOrder-b.renderOrder);
    for(const mesh of pieces){
      if(!mesh.visible)continue;
      const mat=mesh.material;
      ink!.globalAlpha=mat.opacity;
      ink!.globalCompositeOperation=mat.blending===AdditiveBlending?'lighter':'source-over';
      if(!mat.map){software.get(mesh)!();continue}
      let image=mat.map.image as HTMLCanvasElement;
      if(mat.color.getHex()!==0xffffff) {
        const key=mat.map.uuid+mat.color.getHexString();
        const cached=tinted.get(key);
        if(!cached){
          const layer=paper(image.width,image.height);
          layer.drawImage(image,0,0);layer.globalCompositeOperation='source-in';
          layer.fillStyle=mat.color.getStyle();layer.fillRect(0,0,image.width,image.height);
          tinted.set(key,layer.canvas);image=layer.canvas;
        }else image=cached;
      }
      paintQuad(ink!,image,mesh,camera,size);
    }
  }
  function dispose() {
    canvas.removeEventListener('webglcontextlost',onLoss);
    for(const mesh of [...pieces])remove(mesh);
    square.dispose();textures.forEach(t=>t.dispose());textures.clear();tinted.clear();
    gl?.dispose();
  }
  return {camera,resize,render,dispose,remove,sheet,solid,texture,release,hardware:!!gl};
}
