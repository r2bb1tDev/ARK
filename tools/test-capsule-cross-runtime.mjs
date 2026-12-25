'use strict';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import {spawnSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {decodeCapsule,canonical} from './arkcapsule-independent.mjs';
const [golden,native,base]=process.argv.slice(2);if(!golden||!native||!base)throw Error('Usage: node test-capsule-cross-runtime.mjs GOLDEN RUST_EXE REPORT_PARENT');
const report=fs.mkdtempSync(path.join(path.resolve(base),'ark-cross-runtime-')),cli=fileURLToPath(new URL('./arkcapsule-independent.mjs',import.meta.url));
const sha=b=>createHash('sha256').update(b).digest('hex'),c=decodeCapsule(golden),checks=[];const exp=c.receipt;
function invoke(exe,args,prefix,success,name){const r=spawnSync(exe,args,{encoding:'utf8',windowsHide:true,timeout:30000,maxBuffer:256*1024});assert.equal(r.error,undefined);assert.equal(r.status===0,success,name);checks.push(name);if(!success)return r.stderr;const line=r.stdout.trim();assert(line.startsWith(prefix),name+' output');return JSON.parse(line.slice(prefix.length))}
const before=invoke(native,['--inspect-capsule',golden],'ARK_CAPSULE_INSPECT ',true,'Rust golden receipt verified');assert.equal(canonical(before),canonical(exp));
for(const codec of ['raw','zstd']){
 const out=path.join(report,codec+'.arkcapsule');const n=invoke(process.execPath,[cli,'repack',golden,exp.capsule_manifest_sha256,codec,out],'',true,'Node authored '+codec+' capsule');const r=invoke(native,['--inspect-capsule',out],'ARK_CAPSULE_INSPECT ',true,'Rust accepted Node '+codec+' capsule');
 assert.equal(r.capsule_manifest_sha256,n.capsule_manifest_sha256);assert.equal(r.model_sha256,exp.model_sha256);assert.equal(r.object_sha256,exp.object_sha256);assert.equal(r.source_fingerprint,exp.source_fingerprint);assert.equal(r.content_trust,'UNVERIFIED_CONTENT');assert.equal(r.embedded_source_text_sha256,exp.embedded_source_text_sha256);
 const model=path.join(report,codec+'.glb'),source=path.join(report,codec+'.txt');
 invoke(native,['--extract-capsule',out,r.capsule_manifest_sha256,'model',model],'ARK_CAPSULE_EXTRACT ',true,'Rust recovered exact model from Node '+codec);
 assert.equal(sha(fs.readFileSync(model)),exp.model_sha256);
 invoke(native,['--extract-capsule',out,r.capsule_manifest_sha256,'source',source],'ARK_CAPSULE_EXTRACT ',true,'Rust recovered exact embedded text from Node '+codec);
 assert.equal(sha(fs.readFileSync(source)),exp.embedded_source_text_sha256);
}
const refusal=path.join(report,'wrong.arkcapsule');invoke(process.execPath,[cli,'repack',golden,'0'.repeat(64),'raw',refusal],'',false,'Repack wrong expected digest refused');assert(!fs.existsSync(refusal));invoke(process.execPath,[cli,'repack',golden,exp.capsule_manifest_sha256,'bad',refusal],'',false,'Unsupported repack codec refused');
const existing=path.join(report,'raw.arkcapsule'),oldSha=sha(fs.readFileSync(existing));invoke(process.execPath,[cli,'repack',golden,exp.capsule_manifest_sha256,'raw',existing],'',false,'Repack existing target refused');assert.equal(sha(fs.readFileSync(existing)),oldSha);
const result={status:'PASS',runtime:process.version,platform:process.platform,checks,model_sha256:exp.model_sha256,source_sha256:exp.embedded_source_text_sha256,report_dir:report,scope:'Two independent implementations, same physical Windows host; not separate OS/device test'};
fs.writeFileSync(path.join(report,'report.json'),JSON.stringify(result,null,2),{flag:'wx'});console.log(JSON.stringify(result));
