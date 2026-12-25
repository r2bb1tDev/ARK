'use strict';
// HoloStation reference assembly drawn from exact native STL triangles and measured profile.
// Display/acrylic are dimensional reference boxes, not printable models or optical simulation.
let holoOrbit={yaw:-.55,pitch:.43,zoom:1,explode:0,selected:''},holoViewHits=[],holoViewObserver=null,holoViewFrame=0,holoRenderedFaces=0,holoAutoAttempted=false;
const holoViewWords={
ru:{title:'Интерактивная 3D-сборка',note:'Выбор, вращение, разнесение. Только опоры печатаются; акрил и экран показаны для ориентира.',left:'Левая опора STL',right:'Правая опора STL',display:'Дисплей (референс)',acrylic:'Акрил (референс)',all:'Вся сборка',explode:'Разнесение',reset:'Сброс',empty:'Рассчитайте корректную геометрию, чтобы показать сборку.',turn:'Вращение'},
en:{title:'Interactive 3D assembly',note:'Select, rotate, explode. Only rails are printable; acrylic and display are dimensional references.',left:'Left rail STL',right:'Right rail STL',display:'Display reference',acrylic:'Acrylic reference',all:'Whole assembly',explode:'Explode',reset:'Reset',empty:'Calculate valid geometry to show assembly.',turn:'Rotate'},
sv:{title:'Interaktiv 3D-montering',note:'Välj, rotera, dela upp. Endast stöden skrivs ut; akryl och skärm visas som referenser.',left:'Vänster stöd STL',right:'Höger stöd STL',display:'Skärmreferens',acrylic:'Akrylreferens',all:'Hela monteringen',explode:'Dela upp',reset:'Återställ',empty:'Beräkna giltig geometri för att visa monteringen.',turn:'Rotera'}};
function hvw(){return holoViewWords[state.lang]||holoViewWords.ru}
function holoAssemblyUI(){const w=hvw();return '<div class="holo-view-panel"><div class="dash-section-title"><div><div class="eyebrow">ARK / HOLOSTATION / GEOMETRY</div><h3>'+safe(w.title)+'</h3></div><span class="tag">STL / mm</span></div><div class="holo-canvas-wrap"><canvas id="holo-assembly-canvas" tabindex="0" aria-label="'+safe(w.title)+'"></canvas></div><div class="holo-view-toolbar"><button id="holo-zoom-out" class="secondary" type="button">−</button><button id="holo-zoom-in" class="secondary" type="button">+</button><button id="holo-view-reset" class="secondary" type="button">'+safe(w.reset)+'</button><label>'+safe(w.explode)+' <input id="holo-explode" type="range" min="0" max="100" value="'+Math.round(holoOrbit.explode*100)+'"></label></div><div class="holo-part-buttons">'+['all','left','right','display','acrylic'].map(k=>'<button class="'+((holoOrbit.selected||'all')===k?'primary':'secondary')+'" type="button" data-holo-part="'+k+'">'+safe(w[k])+'</button>').join('')+'</div><p id="holo-view-detail" class="note">'+safe(w.note)+'</p></div>'}
function holoDecodeRail(stl){
 const b=new Uint8Array(stl),dv=new DataView(b.buffer);if(b.length<84)throw Error('Missing STL preview');const N=dv.getUint32(80,true);if(N>128||b.length!==84+50*N)throw Error('Invalid STL preview');
 const faces=[];for(let i=0;i<N;i++){const pts=[];for(let j=0;j<3;j++){const pos=96+50*i+12*j,flat=[dv.getFloat32(pos,true),dv.getFloat32(pos+4,true),dv.getFloat32(pos+8,true)];if(flat.some(x=>!Number.isFinite(x)))throw Error('Invalid STL vertex');pts.push([flat[2],flat[0],flat[1]])}faces.push(pts)}return faces;
}
function holoAssemblyFaces(plan,p){
 if(!plan?.preview_stl)return [];
 const rail=holoDecodeRail(plan.preview_stl);if(rail.length!==plan.triangles)throw Error('STL triangle count mismatch');
 const list=[],add=(part,tri)=>list.push({part,pts:tri});
 for(const t of rail){add('left',t);add('right',t.map(([x,y,z])=>[x+p.plateWidthMm-p.railWidthMm,y,z]))}
 const box=(part,verts)=>{for(const t of [[0,2,1],[0,3,2],[4,5,6],[4,6,7],[0,1,5],[0,5,4],[1,2,6],[1,6,5],[2,3,7],[2,7,6],[3,0,4],[3,4,7]])add(part,t.map(i=>verts[i]))};
 const run=plan.projected_plate_depth_mm,x=(p.plateWidthMm-p.screenWidthMm)/2,y=p.frontFootMm+(run-p.screenDepthMm)/2,W=p.screenWidthMm,D=p.screenDepthMm,H=p.screenBodyHeightMm,e=H+p.screenClearanceMm,F=p.frontFootMm,A=p.plateWidthMm,T=p.plateThicknessMm/Math.sqrt(2);
 box('display',[[x,y,0],[x+W,y,0],[x+W,y+D,0],[x,y+D,0],[x,y,H],[x+W,y,H],[x+W,y+D,H],[x,y+D,H]]);
 const a=[[0,F,e],[A,F,e],[A,F+run,e+run],[0,F+run,e+run]];box('acrylic',[...a,...a.map(([x,y,z])=>[x,y-T,z+T])]);
 return list;
}
function scheduleHoloView(){if(holoViewFrame)return;holoViewFrame=requestAnimationFrame(()=>{holoViewFrame=0;holoViewDraw()})}
function holoViewDraw(){if(typeof publishHoloPanels==="function")publishHoloPanels();
 const c=$('#holo-assembly-canvas');if(!c)return;const r=c.getBoundingClientRect(),dpr=Math.min(devicePixelRatio||1,2);c.width=Math.max(1,Math.round(r.width*dpr));c.height=Math.max(1,Math.round(r.height*dpr));const ctx=c.getContext('2d'),W=c.width,H=c.height;ctx.clearRect(0,0,W,H);ctx.fillStyle='#061219';ctx.fillRect(0,0,W,H);
 holoViewHits=[];holoRenderedFaces=0;const w=hvw();
 if(!holoPlan){ctx.fillStyle='#9ab5b7';ctx.font=(14*dpr)+'px Segoe UI';ctx.textAlign='center';ctx.fillText(w.empty,W/2,H/2);return}
 let faces;try{faces=holoAssemblyFaces(holoPlan,holoProfile)}catch(e){ctx.fillStyle='#dca27c';ctx.fillText(String(e),12,20);return}if(!faces.length)return;
 const [L,h,rw]=holoPlan.rail_print_bounds_mm,p=holoProfile,center=[p.plateWidthMm/2,L/2,h/2];
 const cy=Math.cos(holoOrbit.yaw),sy=Math.sin(holoOrbit.yaw),cp=Math.cos(holoOrbit.pitch),sp=Math.sin(holoOrbit.pitch),scale=Math.min(W/(p.plateWidthMm+L*.55),H/(h+L*.65))*holoOrbit.zoom*.82;
 const project=v=>{let [x,y,z]=v.map((a,i)=>a-center[i]),X=x*cy-y*sy,Y=x*sy+y*cy;return [W/2+X*scale,H/2-(z*cp-Y*sp)*scale,Y*cp+z*sp]};
 const line=(a,b,color,width=1)=>{ctx.beginPath();ctx.moveTo(a[0],a[1]);ctx.lineTo(b[0],b[1]);ctx.strokeStyle=color;ctx.lineWidth=width;ctx.stroke()};
 for(let k=0;k<=p.plateWidthMm;k+=25)line(project([k,0,0]),project([k,L,0]),'#28484a');
 for(let k=0;k<=L;k+=25)line(project([0,k,0]),project([p.plateWidthMm,k,0]),'#28484a');
 const expl=holoOrbit.explode,offset={left:[-48*expl,0,0],right:[48*expl,0,0],display:[0,-35*expl,0],acrylic:[0,12*expl,52*expl]};
 const projected=faces.map(f=>{const pts=f.pts.map(v=>project(v.map((x,i)=>x+offset[f.part][i])));return {part:f.part,pts,depth:pts.reduce((a,x)=>a+x[2],0)/3}}).sort((a,b)=>a.depth-b.depth);
 const styles={left:['#25434b','#80b8ae'],right:['#25434b','#80b8ae'],display:['#132f46','#78aabb'],acrylic:['rgba(91,223,230,.16)','#7de0dc']};
 for(const f of projected){const path=new Path2D();path.moveTo(f.pts[0][0],f.pts[0][1]);path.lineTo(f.pts[1][0],f.pts[1][1]);path.lineTo(f.pts[2][0],f.pts[2][1]);path.closePath();const selected=holoOrbit.selected===f.part;ctx.fillStyle=selected?(f.part==='acrylic'?'rgba(234,197,105,.27)':'#405755'):styles[f.part][0];ctx.fill(path);ctx.strokeStyle=selected?'#f4cb7c':styles[f.part][1];ctx.lineWidth=selected?1.6*dpr:.75*dpr;ctx.stroke(path);holoViewHits.push({part:f.part,path})}
 holoRenderedFaces=projected.length;
 ctx.textAlign='left';ctx.fillStyle='#a9d8d1';ctx.font=(12*dpr)+'px Consolas';ctx.fillText('ARK / '+holoRenderedFaces+' TRI / '+(holoOrbit.selected?w[holoOrbit.selected]:w.all),12*dpr,23*dpr);
 const detail=$('#holo-view-detail');if(detail)detail.textContent=holoPartInfo(holoOrbit.selected,holoProfile,holoPlan);
}
function holoSelectPart(part){holoOrbit.selected=part==='all'?'':part;for(const b of document.querySelectorAll('[data-holo-part]')){const on=(holoOrbit.selected||'all')===b.dataset.holoPart;b.classList.toggle('primary',on);b.classList.toggle('secondary',!on)}holoViewDraw()}
function bindHoloAssembly(){
 if(holoViewObserver){holoViewObserver.disconnect();holoViewObserver=null}
 if(state.page!=='overview'&&!(state.page==='atlas'&&atlasMode==='holo'))return;const c=$('#holo-assembly-canvas');if(!c)return;
 holoViewObserver=new ResizeObserver(scheduleHoloView);holoViewObserver.observe(c);
 let drag=null;c.onpointerdown=e=>{drag={x:e.clientX,y:e.clientY,yaw:holoOrbit.yaw,pitch:holoOrbit.pitch,moved:false};try{c.setPointerCapture(e.pointerId)}catch(e){}};
 c.onpointermove=e=>{if(!drag)return;const [dx,dy]=holoDelta(e.clientX-drag.x,e.clientY-drag.y);if(Math.abs(dx)+Math.abs(dy)>4)drag.moved=true;if(drag.moved){holoOrbit.yaw=drag.yaw+dx*.009;holoOrbit.pitch=Math.max(-1.3,Math.min(1.3,drag.pitch+dy*.008));scheduleHoloView()}};
 c.onpointerup=e=>{if(drag&&!drag.moved){const [x,y]=holoCanvasPoint(c,e),ctx=c.getContext('2d'),hit=[...holoViewHits].reverse().find(h=>ctx.isPointInPath(h.path,x,y));if(hit)holoSelectPart(hit.part)}drag=null};c.onpointercancel=()=>{drag=null};
 c.onwheel=e=>{e.preventDefault();holoOrbit.zoom=Math.max(.4,Math.min(2.5,holoOrbit.zoom*Math.exp(-e.deltaY*.001)));scheduleHoloView()};
 c.onkeydown=e=>{if(['ArrowLeft','ArrowRight','ArrowUp','ArrowDown'].includes(e.key)){e.preventDefault();if(e.key==='ArrowLeft')holoOrbit.yaw-=.12;if(e.key==='ArrowRight')holoOrbit.yaw+=.12;if(e.key==='ArrowUp')holoOrbit.pitch=Math.max(-1.3,holoOrbit.pitch-.12);if(e.key==='ArrowDown')holoOrbit.pitch=Math.min(1.3,holoOrbit.pitch+.12);holoViewDraw()}};
 $('#holo-zoom-out').onclick=()=>{holoOrbit.zoom=Math.max(.4,holoOrbit.zoom/1.15);holoViewDraw()};$('#holo-zoom-in').onclick=()=>{holoOrbit.zoom=Math.min(2.5,holoOrbit.zoom*1.15);holoViewDraw()};
 $('#holo-view-reset').onclick=()=>{holoOrbit={yaw:-.55,pitch:.43,zoom:1,explode:0,selected:''};$('#holo-explode').value='0';holoSelectPart('all')};
 $('#holo-explode').oninput=e=>{holoOrbit.explode=Number(e.target.value)/100;holoViewDraw()};for(const b of document.querySelectorAll('[data-holo-part]'))b.onclick=()=>holoSelectPart(b.dataset.holoPart);
 holoViewDraw();
 if(!holoPlan&&!holoAutoAttempted){holoAutoAttempted=true;const epoch=++holoEpoch;(async()=>{try{const result=await invoke('holostation_plan',{profile:{...holoProfile}});if(epoch!==holoEpoch)return;holoPlan=result;holoPlanError='';if(state.page==='overview'||(state.page==='atlas'&&atlasMode==='holo'))render()}catch(e){if(epoch!==holoEpoch)return;holoPlanError=String(e);if($('#holo-plan-status'))$('#holo-plan-status').textContent=holoPlanError}})()}
}

function holoPartInfo(part,profile,plan){
 const w=hvw();if(!plan)return w.empty;
 const lang=state.lang,dim=xs=>xs.map(n=>Number(n).toFixed(1)).join(' × ')+' mm',rail=dim(plan.rail_print_bounds_mm),display=dim([profile.screenWidthMm,profile.screenDepthMm,profile.screenBodyHeightMm]),acrylic=dim([profile.plateWidthMm,profile.plateLengthMm,profile.plateThicknessMm]);
 const ru={all:'Сборка: две печатные опоры, существующий экран и прозрачный акрил под 45°. Экран отражается в пластине. Физическая оптика ещё не испытывалась.',left:'Печатный держатель: '+rail+'. Материал — PETG как пример, по инструкции принтера. Опора держит лёгкий акрил, не корпус экрана.',right:'Печатный держатель: '+rail+'. Материал — PETG как пример, по инструкции принтера. Опора держит лёгкий акрил, не корпус экрана.',display:'Экран: '+display+'. Существующий исправный дисплей, используется в допустимом горизонтальном положении и отражает изображение. Не печатается.',acrylic:'Прозрачный акрил: '+acrylic+'. Угол 45°. Отражает изображение дисплея; не является свободной объёмной голограммой. Не печатается.'};
 const en={all:'Two printed rails, an existing display and clear acrylic at 45°. The plate reflects the display. Physical optics not tested.',left:'Printable rail: '+rail+'. PETG is an example, follow the printer guidance. Supports light acrylic, not the screen.',right:'Printable rail: '+rail+'. PETG is an example, follow the printer guidance. Supports light acrylic, not the screen.',display:'Display: '+display+'. Existing compatible display positioned horizontally as permitted. Not printable.',acrylic:'Clear acrylic: '+acrylic+'. At 45° it reflects display content, not a free-air hologram. Not printable.'};
 const sv={all:'Två utskrivna stöd, befintlig skärm och klar akryl i 45°. Plattan speglar skärmen. Fysisk optik ej testad.',left:'Utskrivbart stöd: '+rail+'. PETG är ett exempel; följ skrivarens instruktioner. Bär lätt akryl, inte skärmen.',right:'Utskrivbart stöd: '+rail+'. PETG är ett exempel; följ skrivarens instruktioner. Bär lätt akryl, inte skärmen.',display:'Skärm: '+display+'. Befintlig kompatibel skärm i tillåtet horisontellt läge. Ej utskrivbar.',acrylic:'Klar akryl: '+acrylic+'. Vid 45° speglar plattan skärmens innehåll, inte ett hologram i fri luft. Ej utskrivbar.'};
 return ({ru,en,sv}[lang]||ru)[part||'all']||w.note;
}
