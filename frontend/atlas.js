'use strict';
/* Original educational geometry. Software-projected, interactive 3D, no external assets. */
const ArkAtlas=(()=>{
const parts=[{"id":"base","name":"Основание","num":"01","color":"#5d7376","offset":[0,-0.8,0]},{"id":"deckbase","name":"Накладка основания","num":"02","color":"#70848a","offset":[0,-0.4,0]},{"id":"fasteners","name":"Декоративные крепления","num":"03","color":"#b49760","offset":[-0.5,-0.05,0]},{"id":"feet","name":"Опорные накладки","num":"04","color":"#293b3d","offset":[0,-1.15,0]},{"id":"collar","name":"Декоративное кольцо","num":"05","color":"#8a7959","offset":[0,0,0]},{"id":"pole","name":"Стойка","num":"06","color":"#879b9b","offset":[0,0.25,0]},{"id":"sleeve","name":"Муфта","num":"07","color":"#394e53","offset":[-0.35,0.55,0]},{"id":"extension","name":"Телескопическая вставка","num":"08","color":"#acb8b6","offset":[0,0.95,0]},{"id":"coupling","name":"Верхняя опора","num":"09","color":"#59676b","offset":[0,1.3,0]},{"id":"plate","name":"Площадка","num":"10","color":"#455d63","offset":[0,1.7,0]},{"id":"platefast","name":"Декоративные вставки площадки","num":"11","color":"#b7a16d","offset":[0,2.1,0]},{"id":"knob","name":"Декоративная ручка","num":"12","color":"#b39252","offset":[1.1,0.4,0]}];
function v(x,y,z){return [x,y,z]}
const add=(a,b)=>a.map((x,i)=>x+b[i]),sub=(a,b)=>a.map((x,i)=>x-b[i]),mul=(a,s)=>a.map(x=>x*s),dot=(a,b)=>a.reduce((s,x,i)=>s+x*b[i],0),cross=(a,b)=>[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]];
const norm=a=>mul(a,1/(Math.hypot(...a)||1));
let faces=[];let glbReady=false,glbRequested=false;
function face(part,vertices,color){faces.push({part,vertices,color})}
function cuboid(part,c,s,color){
 let [x,y,z]=s.map(n=>n/2),p=[v(-x,-y,-z),v(x,-y,-z),v(x,y,-z),v(-x,y,-z),v(-x,-y,z),v(x,-y,z),v(x,y,z),v(-x,y,z)].map(p=>add(p,c));
 [[0,3,2,1],[4,5,6,7],[0,4,7,3],[1,2,6,5],[0,1,5,4],[3,7,6,2]].forEach(f=>face(part,f.map(i=>p[i]),color));
}
function cylinder(part,center,r,height,color,segments=16,axis='y'){
 let bot=[],top=[];for(let i=0;i<segments;i++){let t=i*2*Math.PI/segments, x=Math.cos(t)*r,z=Math.sin(t)*r;let a=axis==='x'?v(-height/2,x,z):v(x,-height/2,z),b=axis==='x'?v(height/2,x,z):v(x,height/2,z);bot.push(add(a,center));top.push(add(b,center))}
 face(part,[...bot].reverse(),color);face(part,top,color);
 for(let i=0;i<segments;i++){let j=(i+1)%segments;face(part,[bot[i],bot[j],top[j],top[i]],color)}
}
function chamferPlate(part,c,w,h,d,bevel,color){
 let polygon=[[-w/2+bevel,-d/2],[w/2-bevel,-d/2],[w/2,-d/2+bevel],[w/2,d/2-bevel],[w/2-bevel,d/2],[-w/2+bevel,d/2],[-w/2,d/2-bevel],[-w/2,-d/2+bevel]];
 let low=polygon.map(([x,z])=>add(c,v(x,-h/2,z))),high=polygon.map(([x,z])=>add(c,v(x,h/2,z)));
 face(part,low,color);face(part,[...high].reverse(),color);
 for(let i=0;i<8;i++){let j=(i+1)%8;face(part,[low[i],high[i],high[j],low[j]],color)}
}
chamferPlate('base',[0,0,0],3.7,.24,2.55,.24,'#53666a');
chamferPlate('deckbase',[0,.18,0],3.15,.18,2.15,.22,'#70848a');
for(let x of [-1.25,1.25])for(let z of [-.78,.78]){
 cylinder('fasteners',[x,.32,z],.085,.08,'#b49760',8);
 cuboid('feet',[x,-.19,z],[.43,.15,.4],'#293b3d');
}
cylinder('collar',[0,.34,0],.54,.22,'#8a7959',20);cylinder('collar',[0,.49,0],.42,.09,'#465b62',20);
cylinder('pole',[0,1.12,0],.29,1.26,'#788d8d',20);
cylinder('sleeve',[0,1.56,0],.34,.24,'#394e53',20);
cylinder('extension',[0,1.84,0],.19,.55,'#acb8b6',18);
cylinder('coupling',[0,2.08,0],.29,.15,'#59676b',16);
for(let z of [-.17,.17])cuboid('pole',[0,.96,z],[.12,.54,.035],'#455c60');
chamferPlate('plate',[0,2.24,0],2.65,.18,1.60,.14,'#5d757b');
chamferPlate('plate',[0,2.36,0],2.48,.08,1.46,.13,'#33494e');
for(let x of [-.94,.94])for(let z of [-.49,.49])cylinder('platefast',[x,2.43,z],.07,.05,'#b7a16d',8);
for(let x of [-.6,-.3,0,.3,.6])cuboid('platefast',[x,2.415,0],[.025,.014,.85],'#708c8c');
cylinder('knob',[.4,1.48,0],.165,.28,'#6a603f',14,'x');cylinder('knob',[.64,1.48,0],.24,.23,'#b49760',16,'x');
for(let i=0;i<12;i++){let t=i*Math.PI/6,x=.64,y=1.48+Math.cos(t)*.235,z=Math.sin(t)*.235;cuboid('knob',[x,y,z],[.19,.05,.05],'#d3b87c')}
function rgb(hex,k){let n=parseInt(hex.slice(1),16);return 'rgb('+[n>>16,(n>>8)&255,n&255].map(x=>Math.max(0,Math.min(255,Math.round(x*k)))).join(',')+')'}
async function loadAsset(){
 if(glbRequested)return;glbRequested=true;
 try{
  const response=await fetch('./assets/edu-001.glb');if(!response.ok)throw Error('Asset not available');
  const bytes=await response.arrayBuffer(),dv=new DataView(bytes);
  if(dv.getUint32(0,true)!==0x46546c67||dv.getUint32(4,true)!==2||dv.getUint32(8,true)!==bytes.byteLength)throw Error('Invalid GLB header');
  const jn=dv.getUint32(12,true),bp=20+jn;if(bp+8>bytes.byteLength||dv.getUint32(16,true)!==0x4e4f534a||dv.getUint32(bp+4,true)!==0x004e4942||dv.getUint32(bp,true)!==bytes.byteLength-bp-8)throw Error('Invalid GLB chunks');
  const json=JSON.parse(new TextDecoder().decode(new Uint8Array(bytes,20,jn)));let meshFaces=[];
  for(const node of json.nodes){
   const part=node.extras?.part;if(!parts.some(p=>p.id===part))throw Error('Unknown component');
   for(const primitive of json.meshes[node.mesh].primitives){
    const access=json.accessors[primitive.attributes.POSITION],view=json.bufferViews[access.bufferView];
    if(access.type!=='VEC3'||access.componentType!==5126||primitive.indices!==undefined||access.count%3!==0||view.byteStride||primitive.mode!==4)throw Error('Unsupported asset primitive');
    let off=bp+8+(view.byteOffset||0)+(access.byteOffset||0);
    if(off<bp+8||off+access.count*12>bytes.byteLength)throw Error('Invalid geometry bounds');
    const rgba=json.materials[primitive.material].pbrMetallicRoughness.baseColorFactor;
    const color='#'+rgba.slice(0,3).map(v=>Math.max(0,Math.min(255,Math.round(v*255))).toString(16).padStart(2,'0')).join('');
    for(let i=0;i<access.count;i+=3){let vertices=[];for(let j=0;j<3;j++){let v=[];for(let k=0;k<3;k++)v.push(dv.getFloat32(off+(i+j)*12+k*4,true));if(!v.every(Number.isFinite))throw Error('Invalid position');vertices.push(v)}meshFaces.push({part,vertices,color});}
   }
  }
  if(meshFaces.length<100)throw Error('Unexpected mesh content');
  faces=meshFaces;glbReady=true;draw();
 }catch(e){glbRequested=false;console.warn('GLB not loaded, preview geometry used',e);}
}
let readOnly=false,angle=-.67,elev=.48,zoom=1,exploded=false,selected='base',drag=null,canvas,ctx,callbacks={},hit=[];
function attach(el,part,onSelect){readOnly=false;canvas=el;ctx=el.getContext('2d');selected=part;callbacks={onSelect};canvas.tabIndex=0;
 canvas.onpointerdown=e=>{drag={x:e.clientX,y:e.clientY,a:angle,b:elev,moved:false};canvas.setPointerCapture(e.pointerId)};
 canvas.onpointermove=e=>{if(!drag)return;if(Math.abs(e.clientX-drag.x)+Math.abs(e.clientY-drag.y)>4)drag.moved=true;if(drag.moved){angle=drag.a+holoDelta(e.clientX-drag.x,0)[0]*.012;elev=Math.max(.12,Math.min(1.25,drag.b+holoDelta(0,e.clientY-drag.y)[1]*.009));draw()}};
 canvas.onpointerup=e=>{if(drag&&!drag.moved){let [x,y]=holoCanvasPoint(canvas,e);let f=[...hit].reverse().find(h=>ctx.isPointInPath(h.path,x,y));if(f){selected=f.part;callbacks.onSelect(f.part)}}drag=null};
 canvas.onkeydown=e=>{if(e.key==='ArrowLeft'||e.key==='ArrowRight'){angle+=(e.key==='ArrowLeft'?-.13:.13);draw();e.preventDefault()}};
 canvas.onwheel=e=>{e.preventDefault();zoom=Math.max(.65,Math.min(1.65,zoom-e.deltaY*.001));draw()};draw();loadAsset();
}
function projectionState(){return {part:selected,angle:Math.atan2(Math.sin(angle),Math.cos(angle)),elevation:elev,zoom,exploded,ready:glbReady,faces:glbReady?faces.length:0}}
async function attachReadOnly(el,p){readOnly=true;canvas=el;ctx=el.getContext("2d");canvas.tabIndex=-1;canvas.onpointerdown=null;canvas.onpointermove=null;canvas.onpointerup=null;canvas.onwheel=null;canvas.onkeydown=null;selected=p.part;angle=p.angle;elev=p.elevation;zoom=p.zoom;exploded=p.exploded;draw();await loadAsset();draw();return projectionState()}
function draw(){if(!canvas||!canvas.isConnected||!ctx)return;let r=canvas.getBoundingClientRect();let dpr=Math.min(devicePixelRatio||1,2);canvas.width=Math.max(1,Math.floor(r.width*dpr));canvas.height=Math.max(1,Math.floor(r.height*dpr));let W=canvas.width,H=canvas.height,scale=Math.min(W/6.4,H/4.5)*zoom;
 if(readOnly&&!glbReady){ctx.fillStyle="#061219";ctx.fillRect(0,0,W,H);ctx.fillStyle="#c4a56a";ctx.font="14px Consolas";ctx.fillText("EDU-001 / WAITING FOR GLB",14,24);return}let ca=Math.cos(angle),sa=Math.sin(angle),ce=Math.cos(elev),se=Math.sin(elev);
 function project(p){p=sub(p,[0,1.15,0]);let x=p[0]*ca-p[2]*sa,z=p[0]*sa+p[2]*ca,y=p[1]*ce-z*se,depth=p[1]*se+z*ce;let s=1+depth*.035;return [W*.5+x*scale*s,H*.54-y*scale*s,depth]}
 ctx.clearRect(0,0,W,H);let grad=ctx.createRadialGradient(W*.5,H*.48,0,W*.5,H*.48,W*.65);grad.addColorStop(0,'#1c3234');grad.addColorStop(1,'#0b1218');ctx.fillStyle=grad;ctx.fillRect(0,0,W,H);
 ctx.strokeStyle='#7fa9a91a';ctx.lineWidth=dpr;for(let i=-6;i<=6;i++){for(let j of [0,1]){let a=j?project([i*.6,-.25,-3.6]):project([-3.6,-.25,i*.6]),b=j?project([i*.6,-.25,3.6]):project([3.6,-.25,i*.6]);ctx.beginPath();ctx.moveTo(a[0],a[1]);ctx.lineTo(b[0],b[1]);ctx.stroke()}}
 let shadow=project([0,-.3,0]);ctx.save();ctx.translate(shadow[0],shadow[1]);ctx.scale(1,.48);let g=ctx.createRadialGradient(0,0,0,0,0,scale*2);g.addColorStop(0,'#0009');g.addColorStop(1,'#0000');ctx.fillStyle=g;ctx.fillRect(-scale*2,-scale*2,scale*4,scale*4);ctx.restore();
 let sorted=faces.map(f=>{let off=exploded?parts.find(p=>p.id===f.part).offset:[0,0,0],world=f.vertices.map(v=>add(v,off)),pr=world.map(project),normal=norm(cross(sub(world[1],world[0]),sub(world[2],world[0]))),light=.58+.6*Math.abs(dot(normal,norm([-.7,1,.4])));return {...f,pr,depth:pr.reduce((s,p)=>s+p[2],0)/pr.length,light}}).sort((a,b)=>a.depth-b.depth);
 hit=[];for(let f of sorted){let path=new Path2D();path.moveTo(f.pr[0][0],f.pr[0][1]);f.pr.slice(1).forEach(p=>path.lineTo(p[0],p[1]));path.closePath();ctx.fillStyle=rgb(f.color,f.light*(f.part===selected?1.18:1));ctx.fill(path);ctx.lineWidth=(f.part===selected?1.25:.7)*dpr;ctx.strokeStyle=f.part===selected?'#9ef2d4a0':'#0a161bb0';if(!glbReady)ctx.stroke(path);hit.push({path,part:f.part})}
 ctx.font=(10*dpr)+'px Consolas, monospace';ctx.fillStyle='#8faeaa';ctx.fillText('ARK / ATLAS   EDU-001   '+(glbReady?'GLB 2.0':'PREVIEW'),14*dpr,24*dpr);ctx.fillStyle='#bba36f';ctx.fillText('01—12   ·   '+Math.round(zoom*100)+'%  ·  '+(exploded?'EXPLODED':'ASSEMBLED'),14*dpr,H-18*dpr);ctx.fillStyle='#71dcc4';ctx.fillText('◆  '+parts.find(p=>p.id===selected).num,W-65*dpr,24*dpr);if(!readOnly&&typeof publishEduPanels==='function')publishEduPanels();
}
window.addEventListener('resize',draw);
return {attach,attachReadOnly,projectionState,draw,isGlbReady:()=>glbReady,rotate:a=>{angle=a*Math.PI/180;draw()},toggle:()=>{exploded=!exploded;draw();return exploded},reset:()=>{angle=-.67;elev=.48;zoom=1;exploded=false;draw()},zoomBy:x=>{zoom=Math.min(1.65,Math.max(.65,zoom+x));draw()}};
})();