/* CAL-001 / R1, own educational sample; nominal dimensions, not a certified gauge. */
export const CAL_MODEL_SHA='81f80034502fde0efaebe53f1f6d3b8c7096f10cac65551090ef48bbd64e30a5';
export const CAL_SOURCE_SHA='afcf8e1ac119ecf8dee0fe2def4f7a14b5d056358270231a65422268140946c7';
export const CAL_PARTS=Object.freeze({'BASE':Object.freeze([60,40,5]),'STEP-A':Object.freeze([20,20,10]),'STEP-B':Object.freeze([20,20,20])});
const calHex=x=>typeof x==='string'&&/^[a-f0-9]{64}$/.test(x);
export function calEligible(c){const r=c?.receipt;return c?.passport?.model==='CAL-001'&&c.passport.revision==='R1'&&r?.integrity==='VERIFIED_BYTES_ONLY'&&r.model_sha256===CAL_MODEL_SHA&&r.embedded_source_text_sha256===CAL_SOURCE_SHA&&calHex(r.capsule_manifest_sha256)&&calHex(r.object_sha256)}
export function calParseMm(text){const s=String(text).trim();if(!/^\d{1,4}(?:[.,]\d{1,3})?$/.test(s))throw Error('Use 0.001–2000 mm, up to three decimals');const n=Number(s.replace(',','.'));if(!Number.isFinite(n)||n<.001||n>2000)throw Error('Measurement outside 0.001–2000 mm');return Math.round(n*1000)}
export function calCompare(part,inputs){if(!Object.hasOwn(CAL_PARTS,part)||!Array.isArray(inputs)||inputs.length!==3)throw Error('Select one known part and three measured dimensions');const actual=inputs.map(calParseMm),nominal=CAL_PARTS[part].map(v=>v*1000);return {part,nominal:nominal.map(v=>v/1000),actual:actual.map(v=>v/1000),deviation:actual.map((v,i)=>(v-nominal[i])/1000)}}
export function calBuildObservation(c,part,inputs,instrument,now=new Date()){
 if(!calEligible(c))throw Error('Exact CAL-001 R1 model and source required');if(!['ruler','caliper','other'].includes(instrument))throw Error('Select a measurement instrument');
 const a=calCompare(part,inputs);const fmt=x=>Number(x).toFixed(3);
 const note='CAL-001 R1 / '+a.part+' / '+instrument+'\nNominal W × D × H (mm): '+a.nominal.map(fmt).join(' × ')+'\nMeasured W × D × H (mm): '+a.actual.map(fmt).join(' × ')+'\nDeviation measured minus nominal (mm): '+a.deviation.map(x=>(x>0?'+':'')+fmt(x)).join(' / ')+'\nUser-reported unverified observation. No tolerance, accuracy, conformity, certified calibration or manufacturing approval.';
 return {schema:'ARK-POCKET-NOTE-1',capsule_manifest_sha256:c.receipt.capsule_manifest_sha256,object_sha256:c.receipt.object_sha256,created_at:now.toISOString(),note,trust:'UNVERIFIED_OBSERVATION',archive_imported:false};
}