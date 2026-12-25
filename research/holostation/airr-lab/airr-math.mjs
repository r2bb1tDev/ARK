// Ideal passive 2D AIRR ray construction, not a physical brightness or resolution simulation.
export const DEFAULT=Object.freeze({sourceWidth:70,distance:50,sourceTiltDeg:0,aperture:120,retroX:90,retroTop:5,retroBottom:115,reflectance:.5,retroEfficiency:.7,sourceSamples:5,raySamples:41});
function number(v,lo,hi,name){if(typeof v!=='number'||!Number.isFinite(v)||v<lo||v>hi)throw Error('Invalid '+name);return v}
export function normalize(input){
 const p={};for(const [k,lo,hi]of [['sourceWidth',1,300],['distance',5,300],['sourceTiltDeg',-75,75],['aperture',10,500],['retroX',10,600],['retroTop',0,300],['retroBottom',1,600],['reflectance',.01,.99],['retroEfficiency',0,1],['sourceSamples',1,9],['raySamples',3,61]])p[k]=number(input[k],lo,hi,k);
 if(p.distance<=1+Math.abs(Math.sin(p.sourceTiltDeg*Math.PI/180))*p.sourceWidth/2)throw Error("Source intersects or approaches the splitter plane");if(!Number.isInteger(p.sourceSamples)||!Number.isInteger(p.raySamples)||p.retroX<=p.aperture/2||p.retroBottom<=p.retroTop)throw Error('Retro reflector must lie beyond right aperture edge, with positive vertical extent');return p
}
export function trace(input){
 const p=normalize(input),samples=[],segments=[];let total=0,accepted=0,maxError=0;
 for(let a=0;a<p.sourceSamples;a++){
  const u=p.sourceSamples===1?0:-p.sourceWidth/2+a*p.sourceWidth/(p.sourceSamples-1),theta=p.sourceTiltDeg*Math.PI/180,sx=u*Math.cos(theta),sy=-p.distance+u*Math.sin(theta),local=-sy,source=[sx,sy],image=[sx,local],angles=[];let count=0;
  for(let b=0;b<p.raySamples;b++){
   const px=-p.aperture/2+b*p.aperture/(p.raySamples-1),dx=px-sx;total++;
   if(dx<=1e-10)continue;const t=(p.retroX-px)/dx,y=-local*t;
   if(t<=0||y>-p.retroTop||y<-p.retroBottom)continue;
   const hit=[px,0],retro=[p.retroX,y],focusX=px-dx/local*local,err=Math.abs(focusX-sx),angle=Math.atan2(-dx,local)*180/Math.PI;
   count++;accepted++;maxError=Math.max(maxError,err);angles.push(angle);segments.push({sample:a,ray:b,source,hit,retro,image,focusErrorMm:err,angleDeg:angle});
  }
  samples.push({sourceXmm:sx,sourceYmm:sy,imageXmm:sx,imageYmm:local,accepted:count,total:p.raySamples,angleMinDeg:angles.length?Math.min(...angles):null,angleMaxDeg:angles.length?Math.max(...angles):null})
 }
 const all=samples.every(s=>s.accepted>0);let common=null;if(all){const min=Math.max(...samples.map(s=>s.angleMinDeg)),max=Math.min(...samples.map(s=>s.angleMaxDeg));if(min<=max)common={min,max,width:max-min}}
 const idealThroughput=p.reflectance*(1-p.reflectance)*p.retroEfficiency;
 return {schema:'ARK-AIRR-IDEAL-2D-1',profile:p,sourcePlaneYmm:-p.distance,imagePlaneYmm:p.distance,sourceTiltDeg:p.sourceTiltDeg,imageTiltDeg:-p.sourceTiltDeg,raysSampled:total,acceptedRays:accepted,acceptedFraction:accepted/total,idealPathThroughput:idealThroughput,sampledPathWeight:accepted/total*idealThroughput,commonSampledAngleDeg:common,maxIdealFocusErrorMm:maxError,samples,segments,scope:'IDEAL_2D_GEOMETRY_NOT_PHYSICAL_MEASUREMENT',volumetric:false,measuredBrightness:false}
}