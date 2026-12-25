import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import {spawnSync} from 'node:child_process';
import {createHash,generateKeyPairSync,sign} from 'node:crypto';
import {decodeCapsule,canonical,repackCapsule} from './arkcapsule-independent.mjs';
const [golden,native,base]=process.argv.slice(2);
if(!golden||!native||!base)throw Error('Usage: node test-capsule-signature.mjs GOLDEN RUST_EXE REPORT_PARENT');
const report=fs.mkdtempSync(path.join(path.resolve(base),'ark-signature-'));
const cli=fileURLToPath(new URL('./arkcapsule-independent.mjs',import.meta.url));
const c=decodeCapsule(golden),sha=b=>createHash('sha256').update(b).digest('hex'),checks=[];
const tempFile=(name,bytes)=>{const p=path.join(report,name);fs.writeFileSync(p,bytes,{flag:'wx'});return p};
function call(exe,args,prefix,ok,label){const r=spawnSync(exe,args,{encoding:'utf8',windowsHide:true,timeout:30000,maxBuffer:256*1024});assert.equal(r.error,undefined);assert.equal(r.status===0,ok,label+': '+r.stderr);checks.push(label);if(ok){const line=r.stdout.trim();assert(line.startsWith(prefix),label);return JSON.parse(line.slice(prefix.length))}}
const nodeVerify=(p,s,fp,ok,label)=>call(process.execPath,[cli,'verify-signature',p,s,...(fp?[fp]:[])],'',ok,label);
const rustVerify=(p,s,fp,ok,label)=>call(native,['--verify-capsule-signature',p,s,...(fp?[fp]:[])],'ARK_CAPSULE_SIGNATURE ',ok,label);
function verifyPair(p,s,fp,ok,label){const n=nodeVerify(p,s,fp,ok,'Node '+label),r=rustVerify(p,s,fp,ok,'Rust '+label);if(ok){assert.equal(canonical(n),canonical(r));assert.equal(n.signature_valid,true);assert.equal(n.content_trust,'UNVERIFIED_CONTENT');assert.equal(n.sender_identity,'NOT_ESTABLISHED_BY_SIGNATURE_ALONE');assert.equal(n.expected_fingerprint_match,fp?true:null);return n}}
const kp=generateKeyPairSync('ed25519'),pk=kp.publicKey.export({format:'der',type:'spki'}).subarray(-32),fp=sha(pk);
const v={schema:'ARK-SIG-1',kind:'arkcapsule',sha256:c.fileSha256,bytes:c.fileBytes,public_key:pk.toString('hex')};
const statement=Buffer.from(['ARK-SIG-1',v.kind,v.sha256,String(v.bytes),v.public_key,''].join('\n'));
v.signature=sign(null,statement,kp.privateKey).toString('hex');
const ns=tempFile('node.arksig',canonical(v));
verifyPair(golden,ns,null,true,'verify Node key without trust claim');
verifyPair(golden,ns,fp,true,'verify Node key with explicit fingerprint');
verifyPair(golden,ns,'0'.repeat(64),false,'reject mismatched fingerprint');
const rs=path.join(report,'rust.arksig'),generated=call(native,['--demo-signature',rs],'ARK_DEMO_SIGNATURE ',true,'Rust generated isolated educational signature');
assert.equal(generated.sha256,c.fileSha256);verifyPair(golden,rs,generated.fingerprint,true,'verify Rust key and fingerprint');
call(native,['--demo-signature',rs],'ARK_DEMO_SIGNATURE ',false,'Rust refuses signature overwrite');
const flip=s=>(s[0]==='0'?'1':'0')+s.slice(1);
for(const field of ['public_key','signature','sha256']){const bad=tempFile('bad-'+field+'.arksig',canonical({...v,[field]:flip(v[field])}));verifyPair(golden,bad,null,false,'reject altered '+field)}
const repacked=path.join(report,'raw.arkcapsule');repackCapsule(golden,c.receipt.capsule_manifest_sha256,'raw',repacked);
verifyPair(repacked,ns,null,false,'reject original signature after valid repack');
const b=Buffer.from(fs.readFileSync(golden));b[b.length-1]^=1;const changed=tempFile('changed.arkcapsule',b);verifyPair(changed,ns,null,false,'reject corrupted capsule');
const oversized=tempFile('oversized.arksig',Buffer.alloc(8193,32));verifyPair(golden,oversized,null,false,'reject oversized signature');
const wrongBytes=tempFile('wrong-bytes.arksig',canonical({...v,bytes:v.bytes+1}));verifyPair(golden,wrongBytes,null,false,'reject incorrect declared length');
const duplicate=tempFile('duplicate.arksig',canonical(v).replace('{','{"schema":"ARK-SIG-1",'));verifyPair(golden,duplicate,null,false,'reject duplicate field');
const result={status:'PASS',runtime:process.version,platform:process.platform,checks,fixture_sha256:c.fileSha256,report_dir:report,scope:'Two independent implementations, one Windows host; ephemeral educational keys only; no sender identity or physical validation'};
fs.writeFileSync(path.join(report,'report.json'),JSON.stringify(result,null,2),{flag:'wx'});console.log(JSON.stringify(result));
