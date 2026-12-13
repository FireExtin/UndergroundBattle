import { Color, Matrix4, Mesh, PerspectiveCamera, Vector3 } from 'three';

// Project the same mesh in software on devices without a WebGL 2 context.
export function painter(ctx: CanvasRenderingContext2D, mesh: Mesh, camera: PerspectiveCamera) {
  const {position, color}=mesh.geometry.attributes;
  const rgb=new Color(), mat=new Matrix4(), v=new Vector3();
  const xs=new Float32Array(position.count), ys=xs.slice(), zs=xs.slice();
  const fills:string[]=[], order:number[]=[];
  for(let i=0;i<position.count;i+=3) fills[i/3]=rgb.fromBufferAttribute(color,i).getStyle();
  return (w=ctx.canvas.width/2,h=ctx.canvas.height/2,left=0,top=0) => {
    mat.multiplyMatrices(camera.projectionMatrix,camera.matrixWorldInverse).multiply(mesh.matrixWorld);
    for(let i=0;i<position.count;i++){
      v.fromBufferAttribute(position,i).applyMatrix4(mat);
      xs[i]=(1+v.x)*w-left;ys[i]=(1-v.y)*h-top;zs[i]=v.z;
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
