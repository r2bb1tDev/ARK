#!/usr/bin/env node
// Independent ARK-CAPSULE-1 recovery reference. No ARK, SQLite, network or npm packages.
// Strict canonical subset, Node.js built-in zstd/crypto/fs only. Integrity is not authenticity.
import fs from 'node:fs';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import {createHash,randomBytes,createPublicKey,verify as verifyEd25519} from 'node:crypto';
import {zstdDecompressSync,zstdCompressSync,constants} from 'node:zlib';
const MAX=9*1024*1024,MAX_MODEL=8*1024*1024,MAX_HEADER=512*1024;
const sha=b=>createHash('sha256').update(b).digest('hex');
const fail=m=>{throw new Error(m)};
const object=(o,n)=>{if(!o||typeof o!=='object'||Array.isArray(o))fail('Invalid '+n);return o};
const integer=(n,min,max,label)=>{if(!Number.isSafeInteger(n)||n<min||n>max)fail('Invalid '+label);return n};
const text=(s,max,label,min=1)=>{if(typeof s!=='string'||Buffer.byteLength(s,'utf8')>max||s.trim().length<min)fail('Invalid '+label);return s};
const digest=(s,label)=>{if(typeof s!=='string'||!(/^[a-f0-9]{64}$/).test(s))fail('Invalid '+label+' digest');return s};
export function canonical(v,depth=0){
 if(depth>64)fail('Manifest hierarchy exceeds limit');
 if(v===null||typeof v==='boolean'||typeof v==='string')return JSON.stringify(v);
 if(typeof v==='number'){if(!Number.isSafeInteger(v))fail('Reference decoder accepts only safe integer metadata');return JSON.stringify(v)}
 if(Array.isArray(v))return '['+v.map(x=>canonical(x,depth+1)).join(',')+']';
 object(v,'JSON object');const keys=Object.keys(v).sort((a,b)=>Buffer.compare(Buffer.from(a),Buffer.from(b)));
 return '{'+keys.map(k=>JSON.stringify(k)+':'+canonical(v[k],depth+1)).join(',')+'}';
}
function exactKeys(v,keys,label){object(v,label);if(Object.keys(v).length!==keys.length||keys.some(k=>!Object.hasOwn(v,k)))fail('Unsupported '+label+' schema');return v}
function readBounded(input,min=12,max=MAX){
 const fd=fs.openSync(input,'r');try{const st=fs.fstatSync(fd);if(!st.isFile())fail('Input is not a regular file');integer(st.size,min,max,'input size');const buf=Buffer.alloc(st.size);let n=0;while(n<buf.length){const got=fs.readSync(fd,buf,n,buf.length-n,null);if(!got)fail('Truncated file');n+=got}if(fs.readSync(fd,Buffer.alloc(1),0,1,null)!==0)fail('File grew during read');return buf}finally{fs.closeSync(fd)}
}
function validateObject(envelope){
 const e=exactKeys(envelope,['schema','payload','sha256'],'object envelope');
 if(e.schema!=='ARK-OBJECT-1'||digest(e.sha256,'object')!==sha(canonical(e.payload)))fail('Object digest mismatch');
 const p=exactKeys(e.payload,['record','source','private_included','source_status_at_export'],'object payload');
 if(typeof p.private_included!=='boolean')fail('Invalid private flag');text(p.source_status_at_export,128,'source status at export');
 const r=object(p.record,'passport');for(const [k,max] of Object.entries({id:128,title:640,model:320,revision:160,serial:320,location:640,source_id:128,source_hash:128,source_version:160,type:128}))text(r[k],max,k);
 if(r.type!=='Не подтверждён')fail('Unsupported passport trust state');text(r.notes,80000,'notes',0);
 if(!p.private_included&&(r.serial!=='unknown'||r.location!=='unknown'||r.notes!==''))fail('Private flag mismatch');
 if(!Array.isArray(r.components)||r.components.length>250)fail('Invalid component list');const seen=new Set();
 for(const part of r.components){object(part,'component');const code=text(part.code,160,'code');if(seen.has(code))fail('Duplicate component');seen.add(code);text(part.name,640,'component name');text(part.revision,160,'component revision')}
 if(p.source!==null){const d=object(p.source,'source');for(const [k,max] of Object.entries({id:128,title:640,source:1200,version:160,text:80000,type:128}))text(d[k],max,k);if(!['Учебный','Не подтверждён','Не подтверждён (пакет)','Отозван'].includes(d.type))fail('Unsupported source status');
 const key=sha(canonical([d.title,d.source,d.version,d.text]));if(r.source_hash!==key)fail('Source fingerprint mismatch');
 }
 return p;
}
export function decodeCapsule(input){
 const bytes=readBounded(input);if(bytes.subarray(0,8).toString('ascii')!=='ARKCAPS1')fail('Invalid magic');
 const n=integer(bytes.readUInt32LE(8),1,MAX_HEADER,'manifest length');if(12+n>bytes.length)fail('Truncated manifest');
 const json=new TextDecoder('utf-8',{fatal:true}).decode(bytes.subarray(12,12+n));const h=exactKeys(JSON.parse(json),['schema','payload','sha256'],'manifest');
 if(canonical(h)!==json)fail('Non-canonical manifest; reference decoder refuses ambiguous encodings');
 if(h.schema!=='ARK-CAPSULE-1'||digest(h.sha256,'manifest')!==sha(canonical(h.payload)))fail('Manifest digest mismatch');
 const p=exactKeys(h.payload,['object','model'],'capsule payload'),obj=validateObject(p.object);
 const m=exactKeys(p.model,['name','sha256','raw_bytes','codec','payload_bytes'],'model');const name=text(m.name,1024,'model name');
 if(!name.toLowerCase().endsWith('.glb')||/[\\/\p{Cc}]/u.test(name))fail('Invalid model filename');
 const rawLen=integer(m.raw_bytes,20,MAX_MODEL,'original size'),packed=bytes.subarray(12+n);if(integer(m.payload_bytes,1,MAX_MODEL,'payload size')!==packed.length)fail('Payload size mismatch');
 let raw;if(m.codec==='raw'){raw=Buffer.from(packed)}else if(m.codec==='zstd'){if(typeof zstdDecompressSync!=='function'||!Number.isInteger(constants.ZSTD_d_windowLogMax))fail('Node runtime must support bounded Zstd');raw=zstdDecompressSync(packed,{maxOutputLength:rawLen,params:{[constants.ZSTD_d_windowLogMax]:23}})}else fail('Unsupported codec');
 if(raw.length!==rawLen||digest(m.sha256,'model')!==sha(raw))fail('Original model digest mismatch');
 if(raw.subarray(0,4).toString('ascii')!=='glTF'||raw.readUInt32LE(4)!==2||raw.readUInt32LE(8)!==raw.length)fail('Invalid GLB header');
 const j=raw.readUInt32LE(12);if(!j||j>raw.length-20||raw.subarray(16,20).toString('ascii')!=='JSON')fail('Invalid GLB chunk');
 const source=obj.source===null?null:Buffer.from(obj.source.text,'utf8');
 const receipt={schema:'ARK-CAPSULE-RECEIPT-1',capsule_manifest_sha256:h.sha256,object_sha256:p.object.sha256,model_sha256:m.sha256,model_bytes:raw.length,source_fingerprint:source===null?null:obj.record.source_hash,embedded_source_text_sha256:source===null?null:sha(source),integrity:'VERIFIED_BYTES_ONLY',content_trust:'UNVERIFIED_CONTENT',author_authentication:'NOT_ESTABLISHED_BY_HASH',physical_validation:'NOT_ESTABLISHED'};
 return {receipt,raw,source,header:h,fileSha256:sha(bytes),fileBytes:bytes.length};
}
export function saveNew(output,data){
 const parent=path.dirname(path.resolve(output));const temporary=path.join(parent,'.ark-recover-'+randomBytes(12).toString('hex')+'.tmp');
 let fd,created=false;try{fd=fs.openSync(temporary,'wx',0o600);created=true;fs.writeFileSync(fd,data);fs.fsyncSync(fd);fs.closeSync(fd);fd=undefined;fs.linkSync(temporary,path.resolve(output))}finally{if(fd!==undefined)fs.closeSync(fd);if(created)try{fs.unlinkSync(temporary)}catch(e){if(e.code!=='ENOENT')throw e}}
}

export function repackCapsule(input,expected,codec,output){
 const c=decodeCapsule(input);if(digest(expected,'expected manifest')!==c.receipt.capsule_manifest_sha256)fail('Expected manifest digest mismatch');
 let data;if(codec==='raw'){data=Buffer.from(c.raw)}else if(codec==='zstd'){data=zstdCompressSync(c.raw,{params:{[constants.ZSTD_c_compressionLevel]:5}})}else fail('Unsupported repack codec');
 integer(data.length,1,MAX_MODEL,'repacked payload size');const h=structuredClone(c.header);h.payload.model.codec=codec;h.payload.model.payload_bytes=data.length;h.sha256=sha(canonical(h.payload));
 const header=Buffer.from(canonical(h),'utf8');integer(header.length,1,MAX_HEADER,'repacked manifest');const prefix=Buffer.alloc(12);prefix.write('ARKCAPS1');prefix.writeUInt32LE(header.length,8);const bytes=Buffer.concat([prefix,header,data]);integer(bytes.length,12,MAX,'repacked capsule');
 saveNew(output,bytes);return {status:'PASS',encoding:codec,bytes:bytes.length,capsule_file_sha256:sha(bytes),capsule_manifest_sha256:h.sha256,object_sha256:c.receipt.object_sha256,model_sha256:c.receipt.model_sha256,source_fingerprint:c.receipt.source_fingerprint,content_trust:'UNVERIFIED_CONTENT'};
}

export function verifyCapsuleSignature(input,sigPath,expectedFingerprint=null){
 if(path.extname(input).toLowerCase()!=='.arkcapsule'||path.extname(sigPath).toLowerCase()!=='.arksig')fail('Expected capsule and detached signature');
 const c=decodeCapsule(input);
 const encoded=new TextDecoder('utf-8',{fatal:true}).decode(readBounded(sigPath,1,8192));
 const v=exactKeys(JSON.parse(encoded),['schema','kind','sha256','bytes','public_key','signature'],'signature');
 const compact=canonical(v);
 if(encoded!==compact&&encoded!==JSON.stringify(JSON.parse(compact),null,2))fail('Ambiguous or unsupported signature JSON encoding');
 if(v.schema!=='ARK-SIG-1'||v.kind!=='arkcapsule'||digest(v.sha256,'signed package')!==c.fileSha256||v.bytes!==c.fileBytes)fail('Signature does not match these exact package bytes');
 const pk=Buffer.from(digest(v.public_key,'public key'),'hex');
 if(typeof v.signature!=='string'||!(/^[a-f0-9]{128}$/).test(v.signature))fail('Invalid signature encoding');
 const publicKey=createPublicKey({key:Buffer.concat([Buffer.from('302a300506032b6570032100','hex'),pk]),format:'der',type:'spki'});
 const statement=Buffer.from(['ARK-SIG-1',v.kind,v.sha256,String(v.bytes),v.public_key,''].join('\n'),'utf8');
 if(!verifyEd25519(null,statement,publicKey,Buffer.from(v.signature,'hex')))fail('Invalid Ed25519 signature');
 const fingerprint=sha(pk);
 if(expectedFingerprint!==null&&digest(expectedFingerprint,'expected fingerprint')!==fingerprint)fail('Expected fingerprint mismatch');
 return {schema:'ARK-CAPSULE-SIGNATURE-RECEIPT-1',signature_valid:true,fingerprint,full_package_sha256:c.fileSha256,package_bytes:c.fileBytes,expected_fingerprint_match:expectedFingerprint===null?null:true,capsule_integrity:'VERIFIED_BYTES_ONLY',content_trust:'UNVERIFIED_CONTENT',sender_identity:'NOT_ESTABLISHED_BY_SIGNATURE_ALONE',physical_validation:'NOT_ESTABLISHED'};
}

function main(args){
 if((args.length===3||args.length===4)&&args[0]==='verify-signature'){console.log(JSON.stringify(verifyCapsuleSignature(args[1],args[2],args[3]??null)));return}
 if(args.length===5&&args[0]==="repack"){console.log(JSON.stringify(repackCapsule(args[1],args[2],args[3],args[4])));return}
 if(args.length===2&&args[0]==='inspect'){console.log(JSON.stringify(decodeCapsule(args[1]).receipt));return}
 if(args.length===5&&args[0]==='extract'){
  const c=decodeCapsule(args[1]);if(digest(args[2],'expected manifest')!==c.receipt.capsule_manifest_sha256)fail('Expected manifest digest mismatch');
  const data=args[3]==='model'?c.raw:args[3]==='source'?c.source:args[3]==='receipt'?Buffer.from(JSON.stringify(c.receipt,null,2),'utf8'):null;
  if(data===null)fail('Unsupported extraction kind or missing embedded source');saveNew(args[4],data);console.log(JSON.stringify({status:'PASS',kind:args[3],bytes:data.length,sha256:sha(data)}));return
 }
 fail('Usage: node arkcapsule-independent.mjs inspect INPUT | extract INPUT EXPECTED_MANIFEST_SHA256 model|source|receipt OUTPUT | repack INPUT EXPECTED_MANIFEST_SHA256 raw|zstd OUTPUT | verify-signature INPUT SIGNATURE [EXPECTED_FINGERPRINT]');
}
if(process.argv[1]&&path.resolve(process.argv[1])===path.resolve(fileURLToPath(import.meta.url))){try{main(process.argv.slice(2))}catch(e){console.error('ARK independent recovery: '+e.message);process.exitCode=1}}
