// Transient props are painted outside the scrolling wells and never receive input.
function prop(cls:string,x:number,y:number) {
  const el=document.createElement('div');
  el.className=cls;el.setAttribute('aria-hidden','true');
  el.style.left=x+'px';el.style.top=y+'px';
  document.body.append(el);
  return el;
}
function fly(el:HTMLElement,frames:Keyframe[],duration:number) {
  const anim=el.animate(frames,{duration,easing:'cubic-bezier(.19,.68,.23,1)'});
  anim.onfinish=anim.oncancel=()=>el.remove();
}

export function dealCard(target:HTMLElement,rect:DOMRect,deck:DOMRect,url:string,speed=1) {
  const el=prop('st-deal',rect.x,rect.y);
  el.style.width=rect.width+'px';el.style.height=rect.height+'px';
  const art=document.createElement('img'), back=document.createElement('span');
  art.alt='';art.src=url;back.className='st-card-back';back.textContent='✧';
  el.append(art,back);
  const x=deck.x+deck.width/2-rect.x-rect.width/2, y=deck.y+deck.height/2-rect.y-rect.height/2;
  fly(el,[
    {transform:`perspective(900px) translate(${x}px,${y}px) rotateY(180deg) rotateZ(16deg) scale(.37)`},
    {transform:`perspective(900px) translate(${.52*x}px,${.5*y-64}px) rotateY(99deg) rotateZ(8deg) scale(.99)`,offset:.38},
    {transform:'perspective(900px) translateY(-12px) scale(1.09)',offset:.82},
    {transform:'perspective(900px)'}
  ],570*speed);
  target.animate([{opacity:0},{opacity:0,offset:.8},{opacity:1}],570*speed);
}

export function impact(rect:DOMRect,kind:'burn'|'land'|'secret',tint?:string,speed=1) {
  if(!rect.width||!rect.height||!Element.prototype.animate)return;
  const el=prop('st-impact',rect.x+rect.width/2,rect.y+rect.height/2);
  el.style.color=kind==='burn'?'#ff8837':kind==='secret'?'#cd87ff':tint||'#ffe493';
  const n=kind==='burn'?27:17;
  for(let i=0;i<n;i++){
    const t=i*2*Math.PI/n, x=Math.cos(t)*rect.width,y=Math.sin(t)*rect.height*.67;
    const dot=document.createElement('i');
    el.append(dot);
    dot.animate([
      {transform:`translate(${x*.25}px,${y*.25}px)`,opacity:1},
      {transform:`translate(${x}px,${y-(kind==='burn'?55:0)}px) rotate(${i*67}deg) scale(0)`,opacity:0}
    ],{duration:(510+i%4*95)*speed,easing:'ease-out'});
  }
  const ring=document.createElement('b');
  el.append(ring);
  ring.animate([{transform:'translate(-50%,-50%) rotateX(64deg) scale(.12)'},{transform:'translate(-50%,-50%) rotateX(64deg) scale(1.5)',opacity:0}],650*speed);
  fly(el,[{opacity:1},{opacity:0}],840*speed);
}

export function trail(x:number,y:number,secret:boolean,tint?:string) {
  if(!Element.prototype.animate||window.matchMedia?.('(prefers-reduced-motion: reduce)').matches)return;
  const dot=prop('st-trail',x,y);
  dot.style.color=secret?'#d598ff':tint||'#ffd282';
  fly(dot,[{opacity:.95},{opacity:0,transform:'translateY(21px) scale(.2)'}],330);
}
