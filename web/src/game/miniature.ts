import { BoxGeometry, BufferGeometry, Color, CylinderGeometry, Float32BufferAttribute, Matrix4, Quaternion, SphereGeometry, Vector3 } from 'three';
import type { City } from './cityPaint';

const tau = 2 * Math.PI;
const gold = 0xd29a4e, gilt = 0xffdd8e, dark = 0x101e2b, trim = 0x73513a, slate = 0x273647;
const colors: Record<City, [number, number, number]> = {
  伦敦: [0xbb704b,0x29394c,0xffcf72], 佛罗伦萨:[0xf2cba4,0xb94030,0xffb54e],
  莫斯科:[0xc85249,0x308f92,0xffda70], 京都:[0xb7442b,0x2a2a44,0xffb0b8],
  上海:[0x374969,0x944379,0x7defff], 香港:[0x264068,0x346699,0x6dffdc],
  纽约:[0x505075,0x9993b4,0xffbe63], 切尔诺贝利:[0x43534f,0xaa5123,0xffb251],
  死者之城:[0xb15432,0xf1993b,0xffe698], 沉没的废墟:[0x216384,0x437994,0x6affff],
};

// All dimensions are in dial units. Bake the tiny facets into one draw call per moving part.
function workshop() {
  const positions: number[] = [], colors: number[] = [];
  const cube = new BoxGeometry();
  const sun = new Vector3(-.62,.77,.48).normalize();
  const matrix = new Matrix4(), rotation = new Quaternion(), up = new Vector3(0,1,0);
  const v = new Vector3(), normal = new Vector3(), shade = new Color();
  function stamp(shape: BufferGeometry, color: number, x: number,y:number,z:number,w:number,h:number,d:number, yaw=0, direction?: Vector3) {
    if(direction) rotation.setFromUnitVectors(up, direction);
    else rotation.setFromAxisAngle(up,yaw);
    matrix.compose(v.set(x,y,z),rotation,normal.set(w,h,d));
    const p=shape.attributes.position, n=shape.attributes.normal, index=shape.index!;
    for(let i=0;i<index.count;i++){
      const j=index.getX(i);
      v.fromBufferAttribute(p,j).applyMatrix4(matrix);
      normal.fromBufferAttribute(n,j).applyQuaternion(rotation);
      const lum = color === gilt || color === 0xffffff ? 1 : .49 + .65*Math.max(0,normal.dot(sun)) + .18*Math.max(0,normal.x);
      shade.setHex(color).multiplyScalar(lum);
      positions.push(v.x,v.y,v.z);colors.push(shade.r,shade.g,shade.b);
    }
  }
  const box=(x:number,y:number,z:number,w:number,h:number,d:number,c:number,a=0)=>stamp(cube,c,x,y,z,w,h,d,a);
  const drum=(x:number,y:number,z:number,r:number,h:number,c:number,top=r,sides=40,a=0)=>
    stamp(new CylinderGeometry(top,r,h,sides),c,x,y,z,1,1,1,a);
  const ball=(x:number,y:number,z:number,r:number,c:number)=>stamp(new SphereGeometry(1,10,7),c,x,y,z,r,r,r);
  function rod(x:number,y:number,z:number,X:number,Y:number,Z:number,r:number,c:number,depth=r) {
    const axis=new Vector3(X-x,Y-y,Z-z);
    stamp(cube,c,(x+X)/2,(y+Y)/2,(z+Z)/2,r,axis.length(),depth,0,axis.normalize());
  }
  function hoop(radius:number,height:number,c:number,thickness=.018) {
    for(let i=0;i<64;i++){
      const a=tau*i/64;
      box(radius*Math.sin(a),height,radius*Math.cos(a),radius*.1,thickness,thickness,c,a);
    }
  }
  function finish() {
    const geometry=new BufferGeometry();
    geometry.setAttribute('position',new Float32BufferAttribute(positions,3));
    geometry.setAttribute('color',new Float32BufferAttribute(colors,3));
    return geometry;
  }
  return {box,drum,ball,rod,hoop,finish};
}

export function counterGeometry() {
  const {drum,box,finish}=workshop();
  drum(0,-.12,0,.5,.22,trim);
  for(const h of [-.22,-.02])drum(0,h,0,.51,.035,gold);
  for(let i=0;i<36;i++){
    const a=tau*i/36;
    box(.49*Math.sin(a),-.12,.49*Math.cos(a),.041,.2,.026,i%4?gold:gilt,a);
  }
  return finish();
}

export function dialGeometry() {
  const {box,drum,hoop,finish}=workshop();
  drum(0,-.5,0,3.78,.26,dark,4.1,72);
  drum(0,-.38,0,4.12,.08,gold,4.18,72);
  drum(0,-.19,0,4.13,.32,slate,4.14,72);
  drum(0,-.026,0,4.18,.08,trim,4.22,72);
  drum(0,.015,0,4.12,.04,dark,4.12,72);
  for(const r of [4.18,4.08,3.73,3.62,3.25,3.19,2.91,2.2,1.53,.7])hoop(r,.05,r===4.18?gilt:gold,r===3.25?.05:.022);
  for(let i=0;i<120;i++) {
    const a=i*tau/120, x=Math.sin(a), z=Math.cos(a);
    box(x*3.89,.066,z*3.89,i%5?.022:.048,.024,i%5?.13:.31,i%5?gold:gilt,a);
    if(i%2===0)box(x*4.13,-.18,z*4.13,.12,.19,.105,i%10?trim:gold,a);
    if(i%10===0) {
      box(x*3.44,.068,z*3.44,.18,.05,.18,gilt,a+.785);
      box(x*3.44,.105,z*3.44,.104,.035,.104,0x20e9d4,a+.785);
    }
  }
  for(let i=0;i<12;i++){
    const a=tau*i/12;
    box(Math.sin(a)*1.455,.053,Math.cos(a)*1.455,5.04,.014,.014,trim,a);
  }
  return finish();
}

export function modelGeometry(city:City) {
  const {box,drum,ball,rod,finish}=workshop();
  const [wall,roof,light]=colors[city];
  let seed=city.charCodeAt(0);
  const rand=()=>((seed=(Math.imul(1664525,seed)+1013904223)>>>0)/4294967296);
  const modern=['纽约','上海','香港'].includes(city);
  const desert=city==='死者之城', ocean=city==='沉没的废墟', park=city==='切尔诺贝利';
  const ground=desert?0x853a27:ocean?0x094058:park?0x1e3b37:0x12505d;
  drum(0,.083,0,3.13,.075,ground,3.13,64);
  drum(0,.14,-.42,2.56,.12,desert?wall:ocean?0x16435a:slate,2.51,32);
  function block(x:number,z:number,w:number,d:number,h:number,c:number) {
    box(x,.2+h/2,z,w,h,d,c);
    box(x,.2+h,z,w+.04,.06,d+.04,roof);
    for(let y=.31;y<h+.12;y+=.21){
      for(let u=-w*.5+.085;u<w*.5-.04;u+=.155)
        if(rand()>.29){
          box(x+u,y,z+d/2,.065,.091,.015,light);
          box(x-u,y,z-d/2,.065,.091,.015,light);
        }
      if(rand()>.4)for(const side of [-1,1])box(x+side*w*.5,y,z,.015,.045,d*.7,light);
    }
  }
  if(!desert&&!ocean){
    for(let i=0;i<23;i++) {
      const a=(i/22-.5)*4.8, x=Math.sin(a)*2.17,z=-Math.cos(a)*2.15-.38;
      if(park||city==='京都'){
        const h=.48+rand()*.67;
        drum(x,.22+h*.5,z,.26,h,park?0x214443:0x356361,0,7);
        if(!park&&i%3===1){
          drum(x,.52,z,.065,.76,trim,.04,6);
          for(const b of [-1,1])ball(x+b*.16,h*.6+.21,z+b*.076,.225,b===1?light:0xe17b9d);
          ball(x,h*.6+.41,z,.223,0xffc7ce);
        }
      } else {
        const h=(.37+rand()*.68)*(modern?1.82:.78);
        block(x,z,.34,.43,h,i%3?slate:wall);
        if(!modern)drum(x,h+.35,z,.33,.27,roof,0,4,Math.PI/4);
      }
    }
    // Water and reflections on the near side.
    for(let i=0;i<48&&!park;i++){
      const z=2.17+rand()*.82;
      box((rand()-.5)*1.85*Math.sqrt(9-z*z),.128,z,.08+rand()*.21,.009,.023,i%4?0x40888a:light);
    }
  }
  if(city==='伦敦'){
    block(-.34,-.25,2.8,1.12,1.05,wall);
    for(let i=-4;i<=4;i++){
      const x=i*.31-.34;
      box(x,.73,.33,.052,1.13,.13,gold);
      drum(x,1.43,.33,.1,.37,roof,0,4);
    }
    for(const x of [-1.62,.93]){
      const y=x<0?1.72:2.96;
      block(x,.32,.64,.65,y-.2,wall);
      for(const h of [y-1,y-.52,y+.08])box(x,h,.32,.78,.08,.78,gold);
      box(x,y-.225,.32,.71,.52,.7,roof);
      for(let i=0;i<4;i++){
        const a=i*Math.PI/2, dx=Math.sin(a),dz=Math.cos(a);
        const X=x+dx*.364,Z=.32+dz*.364;
        ball(X,y-.225,Z,.19,gilt);
        for(let j=0;j<12;j++){
          const t=j*tau/12;
          box(X+dx*.128+dz*.145*Math.sin(t),y-.225+.145*Math.cos(t),Z+dz*.128-dx*.145*Math.sin(t),.014,.021,.014,dark);
        }
        rod(X+dx*.195,y-.225,Z+dz*.195,X+dx*.186,y-.067,Z+dz*.186,.022,dark);
        rod(X+dx*.195,y-.225,Z+dz*.195,X+dx*.178+.12*dz,y-.278,Z+dz*.178-.12*dx,.025,dark);
      }
      drum(x,y+.31,.32,.61,.43,roof,.25,4,.785);
      drum(x,y+.54,.32,.23,.14,gold,.23,4,.785);
      drum(x,y+.98,.32,.255,.79,roof,0,4,.785);ball(x,y+1.4,.32,.057,gilt);
    }
    box(0,.44,1.75,3.95,.16,.36,trim);
    for(let i=-3;i<=3;i++){
      box(i*.6,.29,1.75,.19,.34,.36,wall);
      box(i*.6,.68,1.91,.032,.36,.032,dark);ball(i*.6,.88,1.91,.058,gilt);
    }
  } else if(city==='京都'){
    box(0,1.75,-.35,.42,3.18,.42,wall);
    for(let i=0;i<5;i++){
      const y=.22+i*.62,w=1.71-i*.23;
      box(0,y+.25,-.35,w,.5,w,wall);box(0,y+.29,-.35,w+.02,.19,w+.02,light);
      for(let k=-2;k<=2;k++)box(w*k/5,y+.25,-.34+w/2,.05,.5,.05,roof);
      drum(0,y+.57,-.35,w*.97,.41,roof,w*.34,4,.785);
      drum(0,y+.375,-.35,w*.99,.048,gold,w*.98,4,.785);
    }
    drum(0,3.82,-.35,.085,1.08,gold,0,8);
    for(let i=0;i<6;i++)drum(0,3.46+i*.095,-.35,.119,.04,gilt,.12,8);
    for(const x of [-1.16,.14])drum(x,.94,1.62,.074,1.6,wall,.066,8);
    box(-.51,1.44,1.62,1.94,.08,.14,wall);box(-.51,1.77,1.62,2.17,.16,.21,wall);
    box(-.51,1.89,1.62,2.36,.095,.27,dark);
  } else if(city==='莫斯科'||city==='佛罗伦萨'){
    const moscow=city==='莫斯科';
    block(0,-.25,2.5,1.32,1.26,wall);
    for(const [x,z,r,h] of (moscow?[[0,-.38,.67,2.9],[-1.09,0,.46,2.15],[1.09,0,.48,2.23],[-.52,.65,.39,1.72],[.52,.65,.39,1.86]]:[[0,-.3,1.05,1.94]])){
      drum(x,h/2+.1,z,r*.81,h-.2,wall,r*.81,12);
      drum(x,h,z,r*.95,.12,gilt,r*.95,12);
      for(let j=0;j<12;j++)box(x+Math.sin(j*tau/12)*r*.81,h-.32,z+Math.cos(j*tau/12)*r*.81,.088,.35,.07,light,j*tau/12);
      ball(x,h+.34*r,z,r,x===0&&moscow?gold:x<0?wall:roof);
      drum(x,h+1.33*r,z,r*.73,r*1.06,moscow?gold:roof,.04,12);
      drum(x,h+1.97*r,z,.045,.5,gilt,0,8);
    }
    if(!moscow){block(1.39,.59,.5,.5,2.28,wall);drum(1.39,2.92,.59,.49,.9,roof,0,4,.785)}
  } else if(modern){
    for(const [x,z,h] of [[-1.46,0,1.67],[1.51,-.5,2.13],[1,.46,2.86],[-.93,-.96,2.36]]){
      block(x,z,.55,.61,h,wall);
      for(const j of [-1,1])box(x+j*.27,h/2+.2,z+.31,.03,h,.03,light);
      if(city==='香港')for(let k=0;k<h-.55;k+=.55)
        rod(x-.27,.2+k,z+.325,x+.27,.75+k,z+.325,.028,0xffffff);
    }
    if(city==='上海'){
      for(const i of [-1,0,1])rod(-.5+i*.62,.16,.55,-.5,1.48,.55,.13,wall);
      drum(-.5,2.52,.55,.13,3.7,light,.024,9);
      for(const [y,r] of [[1.32,.53],[2.94,.39],[3.65,.16]]){
        ball(-.5,y,.55,r,0xe04692);drum(-.5,y,.55,r+.014,.055,gilt);
      }
    } else {
      for(const [w,h] of [[.98,2.61],[.78,3.05],[.48,3.42],[.21,3.69]])block(-.18,-.14,w,w,h,wall);
      drum(-.18,4,-.14,.07,.78,gilt,.012,8);
      if(city==='纽约'){
        box(0,.61,1.7,4.15,.12,.32,dark);
        for(const x of [-1.44,1.44])box(x,.86,1.7,.18,1.46,.37,wall);
        for(let i=-10;i<=10;i++){
          const y=.77+.81*(i/10)**2;
          box(i*.144,(y+.64)/2,1.7,.027,y-.64,.04,gold);
          ball(i*.144,y,1.7,.037,gilt);
        }
      }
    }
  } else if(park){
    for(const x of [-1.59,-1.14]) {
      drum(x,1.7,-1,.14,3,slate,.09,10);
      for(let j=0;j<4;j++)drum(x,3.13-j*.27,-1,.12,.13,roof,.12,10);
      ball(x,3.24,-1,.064,light);
    }
    for(const z of [0,.44])for(const x of [-.94,1.56])rod(x,.15,z,.31,2,z,.09,trim);
    for(let i=0;i<20;i++){
      const a=i*tau/20, x=.31+Math.sin(a)*1.54,y=2+Math.cos(a)*1.54;
      for(const z of [0,.44]){
        rod(.31,2,z,x,y,z,.025,trim);
        rod(x,y,z,.31+Math.sin(a+tau/20)*1.54,2+Math.cos(a+tau/20)*1.54,z,.062,trim);
      }
      box(x,y-.12,.22,.29,.19,.45,roof);
    }
    ball(.31,2,.23,.29,gold);
  } else if(desert){
    for(const [x,z,r] of [[-.95,.52,1.36],[1.35,.5,.87],[.3,-.8,1.89]]){
      drum(x,.2+r*.82,z,r,r*1.65,wall,0,4,.785);
      drum(x,.2+r*1.5,z,r*.21,r*.33,gilt,0,4,.785);
    }
    for(const x of [-1.72,1.72]){
      drum(x,1.12,1.66,.27,1.93,dark,.16,4,.785);
      drum(x,2.33,1.66,.16,.48,gilt,0,4,.785);
      for(let i=0;i<6;i++)box(x,.66+i*.21,1.827,.07,.12,.045,light);
    }
  } else {
    for(const [x,z,h] of [[0,-.65,2.35],[-1.56,.78,1.26],[1.56,.78,1.26]]){
      const r=h*.466;
      for(const sign of [-1,1]){
        drum(x+sign*r,h/2+.1,z,.19,h-.2,wall,.15,9);
        for(const y of [.32,h-.11])box(x+sign*r,y,z,.46,.17,.45,roof);
      }
      for(let i=0;i<14;i++){
        const a=i*Math.PI/14,b=(i+1)*Math.PI/14;
        rod(x+r*Math.cos(a),h+r*Math.sin(a),z,x+r*Math.cos(b),h+r*Math.sin(b),z,.33,i%2?wall:roof);
      }
      ball(x,h+r,z+.19,.144,light);
    }
    for(let i=0;i<5;i++)box(0,.22+i*.09,1.92-i*.32,2.18-i*.16,.2,.35,roof);
  }
  return finish();
}

// Two fold-out winter districts share a frosted brass base.
export function polarGeometry(tomb:boolean) {
  const {drum,box,rod,ball,hoop,finish}=workshop();
  const snow=0xcce5f6, ice=0x77b3d8, deep=0x225072;
  drum(0,.127,0,3.04,.24,0x92b7d1,2.96,48);
  hoop(3.01,.082,trim,.091);hoop(2.98,.23,gold,.065);
  for(let i=0;i<24;i++){
    const a=tau*i/24;
    box(2.76*Math.sin(a),.255,2.76*Math.cos(a),.058,.024,i%3?.12:.21,i%3?snow:gilt,a);
  }
  if(tomb){
    for(let i=0;i<10;i++){
      const w=3.52-i*.315,y=.36+i*.25;
      box(0,y,-.44,w,.24,w,i%2?0x397896:deep);
      box(0,y+.136,-.44,w+.055,.04,w+.055,ice);
      for(const side of [-1,1])box(side*w*.46,y,-.43+w*.5,.095,.245,.056,snow);
      box(0,y+.058,1.57-i*.169,.51,.14,.52,0x98d6ec);
    }
    box(0,2.91,-.44,.49,.47,.49,slate);
    box(0,2.93,-.19,.265,.38,.02,gilt);
    box(0,3.15,-.44,.64,.09,.64,gold);
    ball(0,3.34,-.44,.16,0xffffff);
    for(const s of [-1,1])for(const z of [1.65,2.14]){
      drum(s*.72,.64,z,.13,.83,deep,.078,4);
      ball(s*.72,1.13,z,.095,gilt);
    }
  }else{
    for(const [x,z,w] of [[-.93,.08,1.7],[1.13,-.85,1.3]]){
      const front=z+w*.55;
      box(x,.84,z,w,1.2,w*1.1,0x754535);
      for(const side of [-1,1]){
        for(let i=0;i<7;i++)box(x,1.46+i*.09,z+side*w*.535,w*(1-i/7),.097,.065,trim);
      }
      for(const s of [-1,1]){
        for(let i=-2;i<=2;i++){
          const t=z+i*w*.258;
          rod(x+s*w*.58,1.44,t,x,2.19,t,.135,i===-2?0xadcfe0:snow,w*.26);
        }
        box(x+s*w*.525,1.327,z,.11,.11,w*1.24,slate);
        rod(x+s*w*.58,1.43,z+w*.65,x,2.18,z+w*.65,.071,0x82bdd3);
        box(x+s*w*.31,.97,front,.29,.38,.05,gilt);
        box(x+s*w*.31,.97,front+.04,.036,.4,.03,trim);
        box(x+s*w*.5,.97,z,.06,.37,.48,gilt);
      }
      box(x,.72,front,.37,.93,.05,dark);
      box(x+.36,2.12,z-.34,.2,.76,.24,slate);
      box(x+.36,2.5,z-.34,.28,.07,.32,snow);
    }
    for(const [x,z,k] of [[-2.28,-.8,.83],[-1.93,-1.56,1],[2.13,.75,1.16],[1.76,1.53,.69],[-1.52,1.61,.73]]){
      box(x,.52,z,.1,.58,.1,trim);
      for(let i=0;i<3;i++){
        const r=(.51-i*.088)*k,y=.38+(.44+i*.38)*k;
        drum(x,y,z,r,k,deep,0,7);
        drum(x,y+.12*k,z,r*.84,k*.91,snow,0,7);
      }
    }
    for(let i=0;i<6;i++)box(-.93+i*.16,.262,1.12+i*.287,.62,.05,.185,0x7596a7,.54);
  }
  return finish();
}
