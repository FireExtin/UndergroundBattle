// The board and the backs are drawn once per scene, in texture coordinates.
type Ink = CanvasRenderingContext2D;
const tau = Math.PI * 2;
export function paper(width: number, height=width) {
  const canvas = document.createElement('canvas');
  canvas.width=width;canvas.height=height;
  return canvas.getContext('2d')!;
}
function circle(ctx: Ink,r: number,stroke: string,w=1) {
  ctx.strokeStyle=stroke;ctx.lineWidth=w;
  ctx.beginPath();ctx.arc(0,0,r,0,tau);ctx.stroke();
}
function compass(ctx: Ink,r:number,n:number,light:string,shade:string) {
  ctx.save();
  for(let i=0;i<n;i++){
    const y=i%2?r*.66:r;
    ctx.fillStyle=shade;ctx.beginPath();ctx.moveTo(0,0);ctx.lineTo(-r*.09,-r*.16);ctx.lineTo(0,-y);ctx.fill();
    ctx.fillStyle=light;ctx.beginPath();ctx.moveTo(0,0);ctx.lineTo(r*.09,-r*.16);ctx.lineTo(0,-y);ctx.fill();
    ctx.rotate(tau/n);
  }
  ctx.restore();
}
function clock(ctx:Ink,r:number,count:number,long:number,ink:string) {
  ctx.save();ctx.fillStyle=ink;
  for(let i=0;i<count;i++){
    ctx.fillRect(-.9,-r,i%5?1.5:3,i%5?long*.4:long);
    ctx.rotate(tau/count);
  }
  ctx.restore();
}
function eye(ctx:Ink) {
  ctx.save();ctx.strokeStyle='#edc17a';ctx.lineWidth=4;
  ctx.beginPath();ctx.moveTo(-66,0);ctx.quadraticCurveTo(0,-66,66,0);
  ctx.quadraticCurveTo(0,66,-66,0);ctx.stroke();
  circle(ctx,28,'#deb077',3);circle(ctx,18,'#edcc86',2);
  ctx.rotate(.38);compass(ctx,19,8,'#fff3c2','#b47f36');ctx.restore();
}

export function firmament() {
  const p=paper(2048);
  p.translate(1024,1024);
  const sky=p.createRadialGradient(0,-90,15,0,10,1240);
  sky.addColorStop(0,'#205054');sky.addColorStop(.33,'#14373e');sky.addColorStop(.69,'#0a1c28');sky.addColorStop(1,'#070b15');
  p.fillStyle=sky;p.fillRect(-1024,-1024,2048,2048);
  let seed=39479;
  const random=()=>((seed=(Math.imul(seed,1664525)+1013904223)>>>0)/4294967296);
  const image=p.getImageData(0,0,2048,2048);
  for(let i=0;i<image.data.length;i+=4){
    const x=i/4%2048,y=Math.floor(i/8192);
    const speck=random()*10-5+((x+y)%4<2?1.8:-1.8);
    for(let j=0;j<3;j++)image.data[i+j]+=speck;
  }
  p.putImageData(image,0,0);
  // A dark inlaid brass meridian, with a second zodiac ring outside it.
  for(const [r,w] of [[946,2],[931,4],[919,1],[912,1],[849,2],[844,7],[836,1],[802,3],[790,1],[608,2],[598,1],[580,3],[540,1],[332,1],[312,2],[145,1],[130,4]]){
    circle(p,r,'#060f1f83',w+3);circle(p,r,'#d6af6a65',w);
  }
  circle(p,879,'#060b1a66',59);
  clock(p,911,360,52,'#ffcb7c95');clock(p,596,240,38,'#eeb96455');
  compass(p,810,16,'#ecd39712','#02081133');
  for(let i=0;i<12;i++){
    p.save();p.rotate(i*Math.PI/6);
    p.strokeStyle='#ebbc6c45';p.lineWidth=1.5;p.beginPath();p.moveTo(0,-850);p.lineTo(0,850);p.stroke();
    p.translate(0,-822);compass(p,23,8,'#ffeaa0ba','#a4783d9e');
    p.restore();
  }
  for(let i=0;i<8;i++){
    p.save();p.rotate(i*Math.PI/8);
    p.beginPath();p.ellipse(0,0,720,320,0,0,tau);
    p.lineWidth=1.55;p.strokeStyle='#c9c49b32';p.stroke();p.restore();
  }
  for(let i=0;i<110;i++){
    let x=random()*1960-980,y=random()*1980-990;
    for(let j=0;j<4;j++){
      const nx=x+(random()-.5)*187,ny=y+(random()-.5)*157;
      p.beginPath();p.moveTo(x,y);p.lineTo(nx,ny);p.strokeStyle='#bacdc92c';p.lineWidth=1;p.stroke();
      p.beginPath();p.arc(x,y,1+random()*2.5,0,tau);p.fillStyle=j===1?'#ffd78bba':'#c7e9e386';p.fill();
      x=nx;y=ny;
    }
  }
  for(let i=0;i<1650;i++){
    p.fillStyle=i%7?'#dbe7d449':'#f8ce8b82';
    p.fillRect(random()*2048-1024,random()*2048-1024,2,2);
  }
  eye(p);
  return p.canvas;
}

export function runeRing() {
  const p=paper(512);
  p.translate(256,256);
  for(const r of [180,183,211,217,242])circle(p,r,'#fffbd2',r===217?3:1.4);
  clock(p,238,120,17,'white');
  for(let i=0;i<12;i++){
    p.save();p.rotate(tau*i/12);p.translate(0,-197);
    compass(p,15,8,'white','#fff9ca');p.restore();
  }
  return p.canvas;
}

export function halo(shadow=false) {
  const p=paper(256),g=p.createRadialGradient(128,128,0,128,128,128);
  if(shadow){
    g.addColorStop(0,'#000e');g.addColorStop(.55,'#000b');g.addColorStop(1,'#0000');
  }else{
    g.addColorStop(0,'#fffb');g.addColorStop(.3,'#ffffff85');g.addColorStop(.6,'#fff4');g.addColorStop(1,'#fff0');
  }
  p.fillStyle=g;p.fillRect(0,0,256,256);return p.canvas;
}

function foil(p: Ink) {
  const g=p.createLinearGradient(0,0,295,401);
  for(const [i,c] of ['#784627','#ffdf91','#af7539','#fce3ab','#7e5230','#fad381'].entries())g.addColorStop(i/5,c);
  return g;
}

export function cardBack(ruby=false) {
  const p=paper(300,424);
  const gold=foil(p);
  p.fillStyle=gold;p.beginPath();p.roundRect(0,0,300,424,18);p.fill();
  p.fillStyle=ruby?'#391d28':'#0a2f32';p.beginPath();p.roundRect(4,4,292,416,15);p.fill();
  p.strokeStyle=gold;p.lineWidth=2;p.strokeRect(14,14,272,396);p.strokeRect(20,20,260,384);
  p.translate(150,212);
  for(const j of [-1,1]){
    p.save();p.scale(1,j);
    p.strokeStyle='#e5bd6990';p.lineWidth=2;
    for(let i=0;i<5;i++){
      const a=8*i;
      p.beginPath();p.moveTo(-130,-187+a);p.lineTo(0,-67+a);p.lineTo(130,-187+a);p.stroke();
    }
    p.translate(0,-157);compass(p,30,8,'#f8cf86','#926134');p.restore();
  }
  p.fillStyle=ruby?'#201320':'#07181f';p.beginPath();p.arc(0,0,119,0,tau);p.fill();
  circle(p,118,'#eac173',4);circle(p,110,'#947043',2);circle(p,82,'#edcb8b',3);
  clock(p,108,80,22,'#f1c271');
  eye(p);return p.canvas;
}

// Keep the illustration large on the physical piece. The reader still uses the complete scan.
export function portrait(img: HTMLImageElement | null, color: string, unit: boolean) {
  const p=paper(320,448);
  const rim=foil(p);
  p.fillStyle=rim;p.beginPath();p.roundRect(0,0,320,448,19);p.fill();
  p.fillStyle='#0e1722';p.beginPath();p.roundRect(5,5,310,438,15);p.fill();
  p.save();p.beginPath();p.roundRect(12,12,296,424,12);p.clip();
  if(img){
    const w=img.naturalWidth,h=img.naturalHeight;
    const crop=unit?.64:.72;
    p.drawImage(img,w*(1-crop)/2,h*.114,w*crop,h*.474,12,12,296,unit?376:350);
  }else{
    p.fillStyle='#204049';p.fillRect(12,12,296,424);
    p.save();p.translate(160,207);clock(p,115,60,24,'#d2a567');eye(p);p.restore();
  }
  const glaze=p.createLinearGradient(0,0,0,445);
  glaze.addColorStop(0,'#070f1d33');glaze.addColorStop(.55,'#05151e00');
  glaze.addColorStop(.83,'#07141af5');glaze.addColorStop(1,'#040d15');
  p.fillStyle=glaze;p.fillRect(0,0,320,448);
  p.strokeStyle=color;p.lineWidth=6;p.beginPath();p.moveTo(12,100);p.lineTo(12,12);p.lineTo(308,12);p.lineTo(308,100);p.stroke();
  p.restore();
  p.strokeStyle=rim;p.lineWidth=2;p.strokeRect(13,13,294,422);
  p.translate(160,417);p.scale(1,.55);compass(p,22,4,'#ffda8e',color);p.resetTransform();
  return p.canvas;
}
