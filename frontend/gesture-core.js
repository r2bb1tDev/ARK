'use strict';
// HoloStation input core: pure math only. No camera, files, IPC, mouse injection or DOM.
globalThis.ArkGestureCore=(()=>{
 const finite=n=>typeof n==='number'&&Number.isFinite(n);
 const clamp=(n,lo,hi)=>Math.max(lo,Math.min(hi,n));
 function sampleFromLandmarks(points,aspect=1){
  if(!Array.isArray(points)||points.length!==21||!finite(aspect)||aspect<.4||aspect>3||points.some(p=>!p||!finite(p.x)||!finite(p.y)||p.x<-.2||p.x>1.2||p.y<-.2||p.y>1.2))return null;
  const d=(a,b)=>Math.hypot((points[a].x-points[b].x)*aspect,points[a].y-points[b].y);
  const palm=(d(0,9)+d(5,17))/2;if(palm<.025||palm>1.2)return null;
  const x=(points[4].x+points[8].x)/2,y=(points[4].y+points[8].y)/2,ratio=d(4,8)/palm;
  if(x<0||x>1||y<0||y>1||!finite(ratio))return null;return{x,y,ratio};
 }
 class Clutch{
  constructor(){this.mode='orbit';this.reset()}
  reset(){this.lastT=null;this.armed=false;this.grabbed=false;this.count=0;this.since=0;this.last=null;this.state='waiting-open'}
  setMode(mode){if(!['orbit','zoom'].includes(mode))throw Error('Invalid gesture mode');this.mode=mode;this.reset()}
  lost(t){this.reset();if(finite(t))this.lastT=t;return null}
  feed(sample,t){
   if(!finite(t)||this.lastT!==null&&(t<=this.lastT||t-this.lastT>250))return this.lost(t);
   this.lastT=t;
   if(!sample||!finite(sample.x)||!finite(sample.y)||!finite(sample.ratio)||sample.x<0||sample.x>1||sample.y<0||sample.y>1||sample.ratio<0||sample.ratio>10)return this.lost(t);
   if(sample.ratio>=.48){this.armed=true;this.grabbed=false;this.count=0;this.last=null;this.state='ready';return null}
   if(!this.armed){this.state='waiting-open';return null}
   if(!this.grabbed){
    if(sample.ratio>.28){this.count=0;this.state='ready';return null}
    if(!this.count)this.since=t;this.count++;this.state='arming';
    if(this.count>=3&&t-this.since>=70){this.grabbed=true;this.last=sample;this.state='clutched'}return null;
   }
   let dx=sample.x-this.last.x,dy=sample.y-this.last.y;
   if(Math.hypot(dx,dy)>.18)return this.lost(t);
   if(Math.hypot(dx,dy)<.005)return null;
   this.last=sample;dx=clamp(dx,-.05,.05);dy=clamp(dy,-.05,.05);
   return this.mode==='orbit'?{yaw:dx*4,pitch:dy*3,zoomFactor:1}:{yaw:0,pitch:0,zoomFactor:Math.exp(-dy*4)};
  }
 }
 return Object.freeze({sampleFromLandmarks,Clutch});
})();
