import fs from 'node:fs';import path from 'node:path';import crypto from 'node:crypto';
const out=path.resolve('frontend/assets'),segments=48;
const parts=[
 {code:'SLEEVE',name:'SLEEVE_OD28_ID16.5_L20_mm',r:14,ri:8.25,y0:0,y1:20,color:[.21,.68,.63,1]},
 {code:'PIN',name:'PIN_D16_L32_mm',r:8,ri:0,y0:-6,y1:26,color:[.76,.58,.30,1]},
 {code:'COLLAR-A',name:'COLLAR_A_OD24_ID16.5_L4_mm',r:12,ri:8.25,y0:-4,y1:0,color:[.35,.49,.59,1]},
 {code:'COLLAR-B',name:'COLLAR_B_OD24_ID16.5_L4_mm',r:12,ri:8.25,y0:20,y1:24,color:[.35,.49,.59,1]},
];
const doc={asset:{version:'2.0',generator:'ARK MECH-001 original educational pivot model'},scene:0,scenes:[{nodes:[0,1,2,3]}],nodes:[],meshes:[],materials:[],bufferViews:[],accessors:[],buffers:[],extras:{model:'MECH-001',revision:'R1',units:'metres',physical_validation:'NOT_ESTABLISHED',manufacturing_approval:false}};
function mesh(p){
 const point=(r,y,i)=>{const a=2*Math.PI*(i%segments)/segments;return [Math.fround(r*Math.cos(a)/1000),Math.fround(y/1000),Math.fround(r*Math.sin(a)/1000)]};
 const t=[];const quad=(a,b,c,d)=>t.push(a,b,c,a,c,d);
 for(let i=0;i<segments;i++){const j=i+1,a=point(p.r,p.y0,i),b=point(p.r,p.y0,j),c=point(p.r,p.y1,i),d=point(p.r,p.y1,j);quad(a,c,d,b);
  if(p.ri){const ai=point(p.ri,p.y0,i),bi=point(p.ri,p.y0,j),ci=point(p.ri,p.y1,i),di=point(p.ri,p.y1,j);quad(ai,bi,di,ci);quad(c,ci,di,d);quad(a,b,bi,ai)}
  else{t.push([0,Math.fround(p.y1/1000),0],d,c,[0,Math.fround(p.y0/1000),0],a,b)}
 }
 return t;
}
let chunks=[],off=0;for(const p of parts){const tris=mesh(p),flat=tris.flat(),buf=Buffer.alloc(flat.length*4);flat.forEach((v,i)=>buf.writeFloatLE(v,i*4));const i=doc.nodes.length;doc.nodes.push({name:p.name,mesh:i,extras:{part:p.code,nominal_outer_mm:p.r*2,nominal_bore_mm:p.ri*2,nominal_length_mm:p.y1-p.y0}});doc.meshes.push({name:p.name,primitives:[{attributes:{POSITION:i},material:i,mode:4}]});doc.materials.push({name:p.code,pbrMetallicRoughness:{baseColorFactor:p.color,metallicFactor:.2,roughnessFactor:.75},doubleSided:true});doc.bufferViews.push({buffer:0,byteOffset:off,byteLength:buf.length,target:34962});doc.accessors.push({bufferView:i,componentType:5126,count:tris.length,type:'VEC3',min:[-p.r,p.y0,-p.r].map(v=>Math.fround(v/1000)),max:[p.r,p.y1,p.r].map(v=>Math.fround(v/1000))});chunks.push(buf);off+=buf.length}
const bin=Buffer.concat(chunks);doc.buffers=[{byteLength:bin.length}];let j=Buffer.from(JSON.stringify(doc));if(j.length%4)j=Buffer.concat([j,Buffer.alloc(4-j.length%4,0x20)]);const header=Buffer.alloc(20);header.write('glTF');header.writeUInt32LE(2,4);header.writeUInt32LE(28+j.length+bin.length,8);header.writeUInt32LE(j.length,12);header.writeUInt32LE(0x4e4f534a,16);const bh=Buffer.alloc(8);bh.writeUInt32LE(bin.length);bh.writeUInt32LE(0x004e4942,4);const model=Buffer.concat([header,j,bh,bin]);
const modelName='mech-001.glb';fs.writeFileSync(path.join(out,modelName),model);
const bytes=fs.readFileSync(path.join(out,modelName)), parsed=JSON.parse(bytes.subarray(20,20+bytes.readUInt32LE(12))), bo=28+bytes.readUInt32LE(12);
const reports=[];for(let i=0;i<parts.length;i++){let p=parts[i],a=parsed.accessors[i],v=parsed.bufferViews[a.bufferView],edges=new Map(),lo=[Infinity,Infinity,Infinity],hi=[-Infinity,-Infinity,-Infinity],vol=0;
 for(let n=0;n<a.count;n+=3){let pts=[];for(let q=0;q<3;q++){let xyz=[0,1,2].map(k=>bytes.readFloatLE(bo+v.byteOffset+(n+q)*12+k*4)*1000);for(let k=0;k<3;k++){lo[k]=Math.min(lo[k],xyz[k]);hi[k]=Math.max(hi[k],xyz[k]);}pts.push(xyz)}
  for(let q=0;q<3;q++){let s=[pts[q].join(','),pts[(q+1)%3].join(',')].sort().join('|');edges.set(s,(edges.get(s)||0)+1)}
  let [x,y,z]=pts;vol+=(x[0]*(y[1]*z[2]-y[2]*z[1])+x[1]*(y[2]*z[0]-y[0]*z[2])+x[2]*(y[0]*z[1]-y[1]*z[0]))/6;
 }
 const min=[-p.r,p.y0,-p.r],max=[p.r,p.y1,p.r];if(lo.some((x,k)=>Math.abs(x-min[k])>.001)||hi.some((x,k)=>Math.abs(x-max[k])>.001)||[...edges.values()].some(n=>n!==2)||!(vol>0))throw Error('Mesh check failed '+p.code);
 reports.push({part:p.code,triangles:a.count/3,min_mm:lo,max_mm:hi,closed_edge_manifold:true,positive_volume_mm3:vol});
}
const sha=crypto.createHash('sha256').update(model).digest('hex');
const source=`ARK MECH-001 / R1 — Original educational plain-bearing pivot / Учебный шарнир скольжения / Utbildningsmodell av glidlagerled.
Model GLB uses metres; dimensions are nominal millimetres. Axis Y is the pivot. Four independent solids: sleeve outer diameter 28, bore 16.5, length 20; pin diameter 16, length 32; two illustrative collars outer diameter 24, bore 16.5, length 4 each. Overall diameter 28, axial length 32. The depicted clearance and geometry are for visualization, not fabrication tolerances. SHA-256 GLB: ${sha}.
RU: Рассмотрите втулку, ось и два кольца. При разборке виртуальной модели выделяйте каждую деталь; сравните наружный диаметр и длину с приведёнными номиналами. Втулка демонстрирует принцип опоры скольжения; кольца только показывают положение отдельных компонентов. Это оригинальный неработающий учебный макет, не заменяемая деталь станка и не руководство по ремонту. Нагрузки, материалы, допуски и физическая сборка не проверены. Не используйте в реальном оборудовании.
EN: Inspect the separate sleeve, pin and two collars, then compare their nominal dimensions. The model illustrates a plain-bearing pivot, not a validated working mechanism, spare part or repair guide. No load, material, tolerance or physical assembly validation. Do not use in real machinery.
SV: Undersök bussningen, axeln och de två ringarna. Jämför nominella mått. Modellen demonstrerar en glidlagerled; den är inte en verifierad funktionsmodell, reservdel eller reparationsinstruktion. Last, material, toleranser och fysisk montering är inte validerade. Använd inte i verklig utrustning.
`;
fs.writeFileSync(path.join(out,'mech-001-reference.txt'),source);
fs.writeFileSync(path.join(out,'mech-001-geometry.json'),JSON.stringify({model:'MECH-001',revision:'R1',sha256:sha,units:'mm in receipt; GLB metres',parts:reports,physical_validation:'NOT_ESTABLISHED',manufacturing_approval:false},null,2)+'\n');
console.log('MECH-001',model.length,sha,'four exact nominal bounds; closed meshes, positive volume PASS');
