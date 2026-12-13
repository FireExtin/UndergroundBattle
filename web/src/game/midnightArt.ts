import { paper } from './astralArt';

type Pen=CanvasRenderingContext2D;
function metal(p:Pen,w:number,h:number) {
  const foil=p.createLinearGradient(0,0,w,h);
  ['#f1ce81','#9c6d37','#704623','#f3d699','#af7840','#5d321e','#f6cf7c'].forEach((color,i)=>foil.addColorStop(i/6,color));
  return foil;
}

function border(p:Pen,offset:number,radius:number) {
  p.beginPath();p.roundRect(offset,offset,p.canvas.width-2*offset,p.canvas.height-2*offset,radius);
}

// A rounded contact shadow follows the edges of the card, including when lifted.
export function paperShadow() {
  const p=paper(256);
  p.shadowColor='#000';p.shadowBlur=13;
  p.fillStyle='#000';border(p,27,12);p.fill();
  return p.canvas;
}

export function printed(img:HTMLImageElement|null,place:boolean,tint:string) {
  const p=place?paper(680,410):paper(340,470);
  const {width:w,height:h}=p.canvas;
  const foil=metal(p,w,h);
  p.fillStyle=foil;border(p,0,18);p.fill();
  p.fillStyle='#1c1512';border(p,4,15);p.fill();
  p.save();
  border(p,13,9);p.clip();
  if(img){
    const a=img.naturalWidth,b=img.naturalHeight;
    // The full rules and original print stay available in the card reader.
    if(place&&a<b){
      // Task districts are stored sideways on portrait player cards.
      p.save();p.translate(w-13,64);p.rotate(Math.PI/2);
      p.drawImage(img,.178*a,.09*b,.422*a,.845*b,0,0,h-106,w-26);
      p.restore();
    }else if(place)p.drawImage(img,.065*a,.178*b,.845*a,.422*b,13,64,w-26,h-106);
    else p.drawImage(img,.174*a,.115*b,.652*a,.46*b,13,13,w-26,h-95);
  }
  const glaze=p.createLinearGradient(0,0,0,h);
  glaze.addColorStop(0,place?'#17130feb':'#48261529');
  glaze.addColorStop(.16,place?'#241a11be':'#30251500');
  glaze.addColorStop(.31,'#221d1100');
  glaze.addColorStop(.62,'#19171100');
  glaze.addColorStop(.814,'#15110eee');
  glaze.addColorStop(1,'#120e0d');
  p.fillStyle=glaze;p.fillRect(0,0,w,h);
  if(!place){
    p.globalAlpha=.46;p.fillStyle=tint;p.fillRect(12,13,w-24,8);p.fillRect(13,h-25,w-26,8);
    p.globalAlpha=1;
  }
  p.restore();
  p.strokeStyle=foil;p.lineWidth=2.2;border(p,11,10);p.stroke();
  for(const sx of [-1,1])for(const sy of [-1,1]){
    p.save();
    p.translate(sx===1?0:w,sy===1?0:h);p.scale(sx,sy);
    p.beginPath();p.moveTo(58,12);p.lineTo(36,19);p.lineTo(16,39);p.lineTo(12,66);
    p.lineTo(12,12);p.closePath();p.fillStyle=foil;p.fill();
    p.fillStyle='#382012';p.beginPath();p.arc(21,21,4.5,0,Math.PI*2);p.fill();
    p.restore();
  }
  const light=p.createLinearGradient(0,0,w*.83,h*.41);
  light.addColorStop(0,'#ffe8b02b');light.addColorStop(.64,'#ffeacd00');light.addColorStop(1,'#0003');
  p.fillStyle=light;border(p,0,18);p.fill();
  return p.canvas;
}

export function seal(friendly:boolean) {
  const p=paper(160);
  const rim=metal(p,160,160);
  p.translate(80,80);
  function disk(radius:number,color:string|CanvasGradient) {
    p.beginPath();p.arc(0,0,radius,0,Math.PI*2);p.fillStyle=color;p.fill();
  }
  disk(80,rim);disk(75,'#271709');disk(71,rim);
  const enamel=p.createRadialGradient(-23,-40,8,0,0,73);
  enamel.addColorStop(0,friendly?'#58ae9b':'#d97c5a');
  enamel.addColorStop(.57,friendly?'#14554d':'#8e3324');
  enamel.addColorStop(1,friendly?'#052924':'#3e100f');
  disk(64,enamel);
  p.fillStyle='#ffdc89';
  for(let i=0;i<32;i++){
    p.fillRect(-2,-61,4,i%4?5:10);
    p.rotate(Math.PI/16);
  }

  return p.canvas;
}

// Worn foil registration marks on vacant seats, not another actionable card.
export function seatMark() {
  const p=paper(200,276);
  p.translate(100,138);
  p.strokeStyle='#eed698';p.lineWidth=2;
  for(const sx of [-1,1])for(const sy of [-1,1]){
    p.save();p.scale(sx,sy);p.beginPath();
    p.moveTo(40,134);p.lineTo(80,134);p.lineTo(96,118);p.lineTo(96,78);
    p.moveTo(63,126);p.lineTo(87,126);p.lineTo(87,103);
    p.stroke();p.restore();
  }
  p.beginPath();p.arc(0,0,31,0,Math.PI*2);p.stroke();
  p.beginPath();p.arc(0,0,14,0,Math.PI*2);p.stroke();
  p.beginPath();p.moveTo(-48,0);p.quadraticCurveTo(0,-41,48,0);
  p.quadraticCurveTo(0,41,-48,0);p.stroke();
  for(let i=0;i<16;i++){
    p.beginPath();p.moveTo(0,35);p.lineTo(0,i%4?40:54);p.stroke();p.rotate(Math.PI/8);
  }
  return p.canvas;
}

export function glint(p:Pen,vertices:{x:number;y:number}[],phase:number) {
  const [tl,tr,br,bl]=vertices;
  p.save();
  p.beginPath();p.moveTo(tl.x,tl.y);
  for(const pt of [tr,br,bl])p.lineTo(pt.x,pt.y);
  p.closePath();p.clip();
  const width=tr.x-tl.x, cx=tl.x+width*phase;
  const g=p.createLinearGradient(cx-width*.6,tl.y,cx+width*.3,tl.y+width*.26);
  g.addColorStop(0,'#f4e3aa00');g.addColorStop(.45,'#ffe9b337');
  g.addColorStop(.56,'#fff3c429');g.addColorStop(1,'#ffe9b300');
  p.globalCompositeOperation='lighter';
  p.fillStyle=g;p.fill();p.restore();
}
