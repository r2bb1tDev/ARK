import assert from 'node:assert/strict';import fs from 'node:fs';import crypto from 'node:crypto';import {CAL_MODEL_SHA,CAL_SOURCE_SHA,calEligible,calCompare,calBuildObservation,calParseMm} from './src/calibration.mjs';
const hash=f=>crypto.createHash('sha256').update(fs.readFileSync(new URL(f,import.meta.url))).digest('hex');
assert.equal(hash('../frontend/assets/cal-001.glb'),CAL_MODEL_SHA);assert.equal(hash('../frontend/assets/cal-001-reference.txt'),CAL_SOURCE_SHA);
const c={passport:{model:'CAL-001',revision:'R1'},receipt:{integrity:'VERIFIED_BYTES_ONLY',model_sha256:CAL_MODEL_SHA,embedded_source_text_sha256:CAL_SOURCE_SHA,capsule_manifest_sha256:'a'.repeat(64),object_sha256:'b'.repeat(64)}};
assert.ok(calEligible(c));assert.ok(!calEligible({...c,passport:{...c.passport,revision:'R2'}}));assert.ok(!calEligible({...c,receipt:{...c.receipt,embedded_source_text_sha256:'c'.repeat(64)}}));assert.ok(!calEligible({...c,receipt:{...c.receipt,model_sha256:'d'.repeat(64)}}));assert.ok(!calEligible({...c,receipt:{...c.receipt,capsule_manifest_sha256:'bad'}}));
assert.equal(calParseMm('20,125'),20125);assert.equal(calParseMm('0.001'),1);for(const n of ['',0,'-1','1e3','1.0001','2000.001','Infinity','20 mm'])assert.throws(()=>calParseMm(n));
assert.deepEqual(calCompare('STEP-A',['20.10','19,90','10.005']),{part:'STEP-A',nominal:[20,20,10],actual:[20.1,19.9,10.005],deviation:[.1,-.1,.005]});
assert.throws(()=>calCompare('bad',['20','20','10']));assert.throws(()=>calCompare('BASE',['60','40']));
const note=calBuildObservation(c,'STEP-A',['20.10','19,90','10.005'],'caliper',new Date('2026-12-25T12:00:00.000Z'));
assert.deepEqual(Object.keys(note).sort(),['archive_imported','capsule_manifest_sha256','created_at','note','object_sha256','schema','trust'].sort());assert.equal(note.schema,'ARK-POCKET-NOTE-1');assert.equal(note.trust,'UNVERIFIED_OBSERVATION');assert.equal(note.archive_imported,false);assert.equal(note.capsule_manifest_sha256,c.receipt.capsule_manifest_sha256);assert.equal(note.object_sha256,c.receipt.object_sha256);assert.match(note.note,/\+0\.100 \/ -0\.100 \/ \+0\.005/);assert.match(note.note,/No tolerance/);assert.throws(()=>calBuildObservation(c,'STEP-A',['20','20','10'],'unknown'));
console.log(JSON.stringify({status:'PASS',scope:'Synthetic actual-dimension input only; verified exact original source/model hashes; no physical validation',checks:23}));
import {canonical,sha,decodeRawCapsule,parseStaticMesh} from './src/pocket-core.mjs';
const sourceText=fs.readFileSync(new URL('../frontend/assets/cal-001-reference.txt',import.meta.url),'utf8'),glb=fs.readFileSync(new URL('../frontend/assets/cal-001.glb',import.meta.url));
const src={id:'ARK-CAL-001-SOURCE',title:'CAL-001 — dimensional training reference / Учебный размерный образец',source:'Original ARK authored geometry / R1; nominal, unvalidated',version:'R1',text:sourceText,type:'Учебный'};
async function fixture(source){
 const record={id:'ARK-CAL-001-PASSPORT',title:'CAL-001 — dimensional training model / Учебный размерный образец',model:'CAL-001',revision:'R1',serial:'unknown',location:'unknown',notes:'',source_id:source.id,source_version:source.version,source_hash:await sha(canonical([source.title,source.source,source.version,source.text])),type:'Не подтверждён',components:[{code:'BASE',name:'Base 60×40×5 mm',revision:'R1'},{code:'STEP-A',name:'Step A 20×20×10 mm',revision:'R1'},{code:'STEP-B',name:'Step B 20×20×20 mm',revision:'R1'}]};
 const obj={private_included:false,record,source,source_status_at_export:'Учебный'};
 const object={schema:'ARK-OBJECT-1',payload:obj,sha256:await sha(canonical(obj))};
 const payload={object,model:{codec:'raw',name:'civil-model-'+CAL_MODEL_SHA.slice(0,12)+'.glb',payload_bytes:glb.length,raw_bytes:glb.length,sha256:CAL_MODEL_SHA}};
 const h={schema:'ARK-CAPSULE-1',payload,sha256:await sha(canonical(payload))};const manifest=Buffer.from(canonical(h));const hdr=Buffer.alloc(12);hdr.write('ARKCAPS1');hdr.writeUInt32LE(manifest.length,8);return Buffer.concat([hdr,manifest,glb]);
}
const decoded=await decodeRawCapsule(await fixture(src));assert.ok(calEligible(decoded));const mesh=parseStaticMesh(decoded.raw);assert.equal(mesh.groups.length,3);assert.equal(mesh.faces.length,36);const typed=calBuildObservation(decoded,'BASE',['60,10','40','5.02'],'ruler');assert.equal(typed.capsule_manifest_sha256,decoded.receipt.capsule_manifest_sha256);assert.equal(typed.object_sha256,decoded.receipt.object_sha256);assert.match(typed.note,/\+0\.100 \/ 0\.000 \/ \+0\.020/);const different=await decodeRawCapsule(await fixture({...src,text:sourceText+' changed source'}));assert.ok(!calEligible(different));console.log(JSON.stringify({status:'PASS',checks:6,scope:'In-memory raw ARK capsule created from exact CAL-001 GLB/source, decoded by existing Pocket core; 3 groups and 36 triangles; modified source refuses dimensional form; no physical evidence'}));

if(process.argv[2]){
 const {spawnSync}=await import('node:child_process'),os=await import('node:os'),path=await import('node:path');
 const dir=fs.mkdtempSync(path.join(os.tmpdir(),'ark-cal-roundtrip-'));
 try{
 const cap=path.join(dir,'CAL.arkcapsule'),obs=path.join(dir,'CAL-observation.json'),wrong=path.join(dir,'wrong.arkcapsule');
 const raw=await fixture(src);fs.writeFileSync(cap,raw);fs.writeFileSync(obs,JSON.stringify(typed,null,2));fs.writeFileSync(wrong,await fixture({...src,text:sourceText+' changed source'}));
 const inspect=(p,m)=>spawnSync(process.argv[2],['--inspect-pocket-note',obs,p,m],{encoding:'utf8',timeout:30000,windowsHide:true});
 const ok=inspect(cap,typed.capsule_manifest_sha256);assert.equal(ok.status,0,ok.stderr);const receipt=JSON.parse(ok.stdout.trim().replace(/^ARK_POCKET_NOTE_INSPECT /,''));assert.equal(receipt.id,await sha(fs.readFileSync(obs)));assert.equal(receipt.trust,'UNVERIFIED_OBSERVATION');assert.equal(receipt.archive_imported,false);assert.equal(receipt.model_sha256,CAL_MODEL_SHA);assert.notEqual(inspect(wrong,typed.capsule_manifest_sha256).status,0);assert.notEqual(inspect(cap,'0'.repeat(64)).status,0);
 console.log(JSON.stringify({status:'PASS',checks:6,scope:'Pocket CAL-001 measured-note exact native CLI compatibility; changed capsule and wrong digest refused; synthetic, no physical evidence'}))
 }finally{fs.rmSync(dir,{recursive:true,force:true})}
}
