import { clamp, type Point } from './astralLayout';

const tau=Math.PI*2;
type Pen=CanvasRenderingContext2D;

// Snow spills onto the felt around the print, while the fixed lettering stays in front.
export function snowfall(p:Pen,radius:number,h:number,time:number,rise:number,still:boolean,card?:Point) {
  const scale=clamp(radius/105,.64,1.62);
  const half=radius*(1.04+.16*rise);
  const height=h*(1.16+.42*rise);
  p.save();
  const top=-h*(.07+.1*rise);
  p.translate(0,top);
  const cold=p.createRadialGradient(0,0,0,0,0,half*1.23);
  cold.addColorStop(0,'#41799100');
  cold.addColorStop(.64,'#84c9ff38');
  cold.addColorStop(1,'#6ddcf800');
  p.globalAlpha=.62+.38*rise;
  p.fillStyle=cold;
  p.fillRect(-half*1.24,-half*1.24,half*2.48,half*2.48);
  const count=Math.round(28+scale*14+rise*26);
  for(let i=0;i<count;i++){
    const z=i%7, near=z===6;
    const phase=(i*.7548777+time*(.000135+z*.000024))%1;
    const sway=Math.sin(i*7+time*.0012+phase*2.2)*.067+Math.sin(phase*tau+i)*.027;
    let x=half*((i*.618034%1-.5)*1.92+sway);
    let y=height*(phase-.5);
    if(card && !still && z>=3){
      const dx=x-card.x,dy=y+top-card.y;
      const wind=Math.max(0,1-Math.hypot(dx,dy*.79)/82);
      x+=Math.sign(dx)*wind*wind*8*z;
      y-=wind*3*z;
    }
    const r=scale*(near?2.65+rise*.45:.61+z*.185);
    const fade=clamp(Math.min(phase,1-phase)*6,0,1);
    p.globalAlpha=fade*(.39+z*.092)*(still?.7:1);
    p.fillStyle=z<3?'#c1eaff':'#f8fcff';
    p.beginPath();p.arc(x,y,near?r*.63:r,0,tau);p.fill();
    if(!near)continue;
    p.save();
    p.translate(x,y);p.rotate(time*.00057+i);
    p.strokeStyle='#e4faff';p.lineWidth=Math.max(.86,scale*.86);p.lineCap='round';
    p.beginPath();
    for(let j=0;j<6;j++){
      p.rotate(tau/6);p.moveTo(0,0);p.lineTo(0,-r*1.56);
      if(r>3){p.moveTo(-r*.38,-r*1.18);p.lineTo(0,-r*.83);p.lineTo(r*.38,-r*1.18)}
    }
    p.stroke();p.restore();
  }
  p.restore();
}

// Thin rain in the print, with expanding rings of light in the wet street.
export function nightRain(p:Pen,radius:number,h:number,time:number,rise:number) {
  p.save();
  const n=Math.round(26+radius*.1+rise*13);
  p.strokeStyle='#c4e3ff';
  for(let i=0;i<n;i++){
    const t=(i*.7548777+time*(.00095+i%4*.00018))%1;
    const x=radius*((i*.618034%1-.45)*2-t*.21),y=h*(t-.52);
    p.globalAlpha=(.18+.16*(i%3))*Math.sin(Math.PI*t);
    const q=h*(.047+.014*(i%5));
    p.lineWidth=i%4?.7:1.1;
    p.beginPath();p.moveTo(x,y);p.lineTo(x-q*.23,y+q);p.stroke();
  }
  for(let i=0;i<6;i++){
    const t=(i*.7548777+time*.0008)%1;
    p.globalAlpha=.54*(1-t);p.lineWidth=1;
    p.beginPath();p.ellipse(radius*((i*.618034%1-.5)*1.67),h*(.09+i%3*.081),.103*radius*t,.025*radius*t,0,0,tau);p.stroke();
  }
  p.restore();
}

// Feather the curtain to zero where it meets the neighbouring districts.
export function aurora(p:Pen,radius:number,h:number,time:number,rise:number) {
  p.save();
  p.globalCompositeOperation='screen';
  const t=time*.00081;
  const beam=p.createLinearGradient(0,-.78*h,0,-.3*h);
  beam.addColorStop(0,'#7f65ff00');beam.addColorStop(.42,'#9d98ff62');
  beam.addColorStop(.78,'#28f5ce');beam.addColorStop(1,'#60ffe600');
  p.fillStyle=beam;
  const step=radius/52;
  for(let i=-52;i<=52;i++){
    const u=i/52;
    const wave=.057*Math.sin(5*u+t)+.035*Math.sin(8*u-1.3*t);
    p.globalAlpha=rise*(1-u*u)*(.43+.17*Math.sin(43*u+t)+.06*Math.cos(18*u-t));
    p.fillRect(i*step,(-.78+.11*Math.sin(13*u+t))*h,step*1.14,h*(.38+wave-.11*Math.sin(13*u+t)));
  }
  p.restore();
}
