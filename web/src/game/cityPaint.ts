// Paint each plane once. Only its transform changes when the camera moves.
export const cities = ['伦敦','佛罗伦萨','莫斯科','京都','上海','香港'] as const;
export type City = typeof cities[number];
export const isCity = (name: string): name is City => cities.some(city => city === name);
const palettes: Record<City, string[]> = {
  伦敦: ['#101633','#416386','#f4c9a0','#384768','#19283d','#ffe099'],
  佛罗伦萨: ['#401e4f','#ee7155','#ffdc93','#a85347','#501f2e','#fff4b4'],
  莫斯科: ['#0e1833','#46899d','#c7ede7','#396482','#192c4c','#ffcb75'],
  京都: ['#251143','#ac557f','#fca477','#673557','#241a39','#ffb064'],
  上海: ['#0e1043','#5e4b98','#ec81a5','#493874','#1a1945','#62ebff'],
  香港: ['#081535','#006886','#ff9a82','#254769','#0f1930','#ff737f'],
};
export function paint(canvas: HTMLCanvasElement, city: City, layer: number) {
  const g = canvas.getContext('2d')!;
  const [night, sky, horizon, haze, ink, light] = palettes[city];
  const modern = city === '上海' || city === '香港';
  const frost = city === '莫斯科';
  let seed = 919 + city.charCodeAt(0) + layer;
  const random = () => ((seed = Math.imul(seed, 1664525) + 1013904223 >>> 0) / 4294967296);
  const rect = (x:number,y:number,w:number,h:number,fill:string | CanvasGradient) => {g.fillStyle=fill;g.fillRect(x,y,w,h)};
  const orb = (x:number,y:number,r:number,fill:string | CanvasGradient) => {
    g.fillStyle=fill;g.beginPath();g.arc(x,y,r,0,2*Math.PI);g.fill();
  };
  const glow = (x:number,y:number,r:number,color:string) => {
    const halo=g.createRadialGradient(x,y,0,x,y,r);
    halo.addColorStop(0,color);halo.addColorStop(.29,color+'65');halo.addColorStop(1,color+'00');orb(x,y,r,halo);
  };
  function gradient(y:number,end:number,...colors:string[]) {
    const fade=g.createLinearGradient(0,y,0,end);
    colors.forEach((c,i)=>fade.addColorStop(i/(colors.length-1),c));return fade;
  }
  function path(d:string,fill:string,stroke?:string,width=1) {
    const p=new Path2D(d);g.fillStyle=fill;g.fill(p);
    if(stroke){g.lineWidth=width;g.strokeStyle=stroke;g.stroke(p)}
  }
  function windows(x:number,y:number,w:number,h:number,step:number,color=light) {
    for(let row=y+6;row<y+h-5;row+=step)
      for(let col=x+4;col<x+w-5;col+=step*.74)
        rect(col,row,step*.35,step*.49,random()>.65?color+(random()>.6?'ec':'80'):'#050c24a0');
  }
  function skyline(color:string,base:number,height:number,lit:boolean) {
    for(let x=-8;x<1200;) {
      const w=16+random()*42, h=(.22+random()*.78)*height, y=base-h;
      rect(x,y,w,h,color);
      rect(x,y,w*.22,h,'#08021c3e');
      if(modern) {
        rect(x+4,y-6,w*.65,6,color); rect(x+8,y-19,1,20,color);
        if(lit) rect(x+1,y,2,h,random()>.6?'#89ede9':'#eb5794');
      } else {
        path(`M${x-3} ${y}l${w*.45} -${w*.32}L${x+w+3} ${y}Z`,color,frost?'#b5dfef':'#ffcd8b47');
        rect(x+w*.7,y-13,5,14,color);
      }
      if(lit) windows(x,y,w,h,modern?9:13);
      x+=w-1;
    }
  }
  g.setTransform(canvas.width / 1200, 0, 0, canvas.height / 480, 0, 0);
  g.clearRect(0,0,1200,480);
  if(layer===0) {
    rect(0,0,1200,420,gradient(0,360,night,sky,horizon));
    for(let i=0;i<260;i++)orb(random()*1200,random()*256,random()*1.25,'#fff6db98');
    const sunX=city==='伦敦'?485:city==='京都'?662:453;
    const sunY=city==='佛罗伦萨'?187:135;
    glow(sunX,sunY,184,horizon);orb(sunX,sunY,city==='京都'?78:56,'#fff5ce');
    for(let i=0;i<78;i++){
      const x=random()*1310-160, y=52+random()*195;
      g.save();g.translate(x,y);g.scale(1,.075+random()*.1);
      const r=24+random()*146;
      orb(0,0,r,i%3===0?'#ffd5c12e':'#37285924');g.restore();
    }
    for(let i=0;i<3;i++) {
      let d='M0 410';
      for(let x=0;x<=1200;x+=12)d+=`L${x} ${226+i*40+Math.sin(x*.016+i)*18+random()*15-Math.cos(x*.012)*28}`;
      path(d+'L1200 410Z',haze+['52','89','bf'][i]);
    }
    skyline(haze,385,modern?152:100,false);
    return;
  }

  if(layer===1) {
    skyline(ink,389,modern?166:79,true);
    // Local landmark coordinates sit on a common waterfront.
    g.save(); g.translate(660,380);
    if(city==='伦敦'){
      for(let x=-365;x<195;x+=17){
        rect(x,-78,17,78,ink);rect(x,-88,3,17,ink);
        rect(x+6,-68,5,40,random()>.28?'#fbc981':'#925955');rect(x+6,-25,5,17,'#ffbc6377');
        if(x%5===0){rect(x-8,-116,18,116,ink);path(`M${x-10} -116l11-33 11 33Z`,ink)}
      }
      rect(-35,-225,70,225,ink);rect(22,-225,14,225,'#0b1524');
      for(let x=-29;x<25;x+=9)rect(x,-157,4,143,'#efb36774');
      for(const y of [-220,-167,-134,-44])rect(-40,y,80,5,'#b4844e');
      path('M-40 -222L-26 -252V-264L-16 -274 0 -345 16 -274 26 -264V-252L40 -222Z',ink,'#f5c17f',1.4);
      for(const x of [-34,34])path(`M${x-5} -220l5 -46 5 46Z`,ink);
      rect(-22,-262,44,12,'#bb8851');for(let x=-20;x<22;x+=7)rect(x,-262,3,12,ink);
      glow(-4,-194,64,'#fbbb57');orb(-4,-194,24,'#402637');orb(-4,-194,21,'#ffdf96');
      for(let i=0;i<12;i++){const a=i*Math.PI/6;orb(-4+17*Math.sin(a),-194+17*Math.cos(a),1.35,ink)}
      path('M-16 -202L-4 -194L5 -210','transparent',ink,2.8);
    } else if(city==='佛罗伦萨') {
      rect(-95,-150,190,155,ink);rect(-76,-149,150,140,'#ae563f');
      windows(-73,-133,140,110,22);
      path('M-104 -151 Q-99 -252 0 -282Q99 -252 104 -151Z','#b34835','#ffe0a1',3);
      path('M0 -282Q99 -252 104 -151H0Z','#682635');
      for(let x=-100;x<=100;x+=33)path(`M0 -282 Q${x} -233 ${x} -151`,'transparent','#ffc179',3);
      rect(-13,-302,26,24,ink);path('M-16 -301L0 -330 16 -301Z',ink);orb(0,-330,5,light);
      rect(-106,-155,212,10,'#ffbe79');
      for(const x of [-165,120]){
        const y=x<0?-215:-158;
        rect(x,y,50,-y,ink);windows(x,y,50,-y,16);
        for(let p=y;p<0;p+=45)rect(x-3,p,56,5,'#df8963');
        path(`M${x-4} ${y}l29 -53 29 53Z`,ink);
      }
    } else if(frost) {
      for(const [x,r,y,c] of [[-130,32,-136,'#42c4ad'],[117,40,-145,'#d5544d'],[-70,44,-200,'#e2654f'],[52,46,-211,'#609fc3'],[-11,54,-242,'#dc9645']] as const) {
        g.save();g.translate(x,y);g.scale(r/50,r/50);
        rect(-32,0,64,410,ink);rect(-28,2,42,390,'#883c48');
        windows(-28,8,47,360,18);
        for(let k=0;k<6;k++)rect(-36,k*56,72,5,'#cedee3');
        path('M-32 0Q-71 -36 -26 -67Q-6 -78 0 -105Q7 -78 26 -67Q71 -36 32 0Z',c,light,2);
        for(let k=-2;k<3;k++)path(`M0 -99Q${k*40} -37 ${k*14} 0`,'transparent','#ffe8b2',4);
        rect(-1,-125,2,25,light);rect(-8,-118,16,2,light);g.restore();
      }
    } else if(city==='京都') {
      rect(-2,-339,4,84,ink);
      for(let i=0;i<6;i++)orb(0,-304+i*7,6,ink);
      for(let i=0;i<5;i++){
        const w=60+i*14,y=-267+53*i;
        rect(-w*.55,y+10,w*1.1,66,ink);rect(-w*.43,y+32,w*.86,16,light);
        for(let x=-w*.44;x<w*.46;x+=9)rect(x,y+30,4,22,ink);
        path(`M${-w} ${y}Q${-w*.84} ${y+18} 0 ${y-27}Q${w*.84} ${y+18} ${w} ${y}Q0 ${y+50} ${-w} ${y}Z`,ink,'#ef9a64',1.6);
      }
    } else if(city==='上海') {
      rect(-95,-330,4,330,light);
      for(const x of [-1,0,1])path(`M-93 -104L${-93+x*60} 0`,'transparent',ink,10);
      for(const [y,r] of [[-125,33],[-238,24],[-287,10]]){
        orb(-93,y,r,'#db327a');rect(-93-r,y,2*r,4,'#fbe1ed');glow(-100,y-4,r,'#ff89ce');
      }
      path('M0 0Q32 -122 6 -296L57 -314Q105 -92 76 0Z',ink,light,3);
      for(let i=0;i<30;i++)rect(22,-282+i*9,35,3,'#739ded');
      path('M106 0V-199L152 -218V0Z',ink,'#fda3e8',3);
      rect(115,-195,29,25,sky);windows(107,-170,46,168,9);
    } else {
      for(const [x,h] of [[-190,212],[-80,300],[13,210],[125,249]]){
        rect(x,-h,69,h,ink);windows(x,-h,69,h,10);
        path(`M${x} 0v${-h}l69 48V0`,'transparent',light,3);
        for(let j=0;j<h-60;j+=72)path(`M${x} ${-j}l69 -72h-69l69 72Z`,'transparent','#9beeff',2);
        rect(x,-h-30,2,32,'#ffb964');
      }
    }
    g.restore();
    skyline('#11182c',398,50,true);
    rect(0,386,1200,94,gradient(386,480,haze,'#091723'));
    for(let i=0;i<640;i++)rect(random()*1200,386+random()*94,4+random()*24,1.4,random()>.25?'#10142865':light+'97');
    return;
  }
  // Near silhouettes frame the scene. The streetlights are separate from the skyline.
  const dark='#080f1e';
  if(city==='京都'){
    for(const x of [175,343])rect(x,182,19,298,'#681d30');
    rect(132,248,286,14,'#ae3526');rect(112,185,319,22,'#8c2426');
    path('M86 161Q266 193 459 161L443 187Q260 213 99 187Z',dark);
  }
  if(!modern){
    path('M-30 475V387H1230V475H1204Q1055 322 892 475H857Q686 322 520 475H491Q325 322 160 475H120Z',dark);
    rect(0,381,1200,3,'#c07a47');
    for(let x=0;x<1200;x+=14)rect(x,369,3,20,dark);
    rect(0,366,1200,4,dark);
  }
  for(const [x,y] of [[89,160],[1094,128],[974,244]]){
    rect(x-4,y,8,480-y,dark);
    path(`M${x-14} ${y-12}l14 -17 14 17 -5 30h-18Z`,dark);
    rect(x-9,y-10,18,21,light);rect(x-1,y-10,2,21,dark);
    glow(x,y,56,light);
  }
  for(const x of [0,1200]){
    for(let i=0;i<44;i++)orb(x+(x===0?1:-1)*random()*165,470-random()*68,10+random()*25,dark);
  }
}
