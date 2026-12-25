import fs from 'node:fs';import os from 'node:os';import path from 'node:path';import assert from 'node:assert/strict';import {spawnSync} from 'node:child_process';import {decodeRawCapsule,sha} from '../ARK-Pocket-P1/src/pocket-core.mjs';
const [capsule,raw,exe,actualNote]=process.argv.slice(2);if(!capsule||!raw||!exe)throw Error('Usage: CAPSULE RAW EXE [ACTUAL_BROWSER_NOTE]');
const c=await decodeRawCapsule(fs.readFileSync(capsule)),r=await decodeRawCapsule(fs.readFileSync(raw)),dir=fs.mkdtempSync(path.join(os.tmpdir(),'ark-note-native-')),checks=[];
const note={schema:'ARK-POCKET-NOTE-1',capsule_manifest_sha256:c.receipt.capsule_manifest_sha256,object_sha256:c.receipt.object_sha256,created_at:'2026-12-25T06:00:00.001Z',note:'Civil observation from Pocket test',trust:'UNVERIFIED_OBSERVATION',archive_imported:false};
const run=(file,cap,manifest)=>spawnSync(exe,['--inspect-pocket-note',file,cap,manifest],{encoding:'utf8',timeout:30000,windowsHide:true});
function pass(p){assert.equal(p.status,0,p.stderr);return JSON.parse(p.stdout.trim().replace(/^ARK_POCKET_NOTE_INSPECT /,''))}
try{
 const original=Buffer.from(JSON.stringify(note,null,2)),file=path.join(dir,'note.json');fs.writeFileSync(file,original);
 const a=pass(run(file,capsule,c.receipt.capsule_manifest_sha256));assert.equal(a.id,await sha(original));assert.equal(a.trust,'UNVERIFIED_OBSERVATION');assert.equal(a.archive_imported,false);assert.equal(a.already_present,false);checks.push('Pocket JSON native exact digest and unverified status');
 assert.notEqual(run(file,capsule,'0'.repeat(64)).status,0);checks.push('Wrong expected manifest refused');
 assert.notEqual(run(file,raw,r.receipt.capsule_manifest_sha256).status,0);checks.push('Raw repack with same model but different manifest refused');
 for(const [name,data]of [['changed-object',JSON.stringify({...note,object_sha256:'0'.repeat(64)})],['promoted',JSON.stringify({...note,trust:'VERIFIED'})],['duplicate',JSON.stringify(note).replace('{','{"schema":"ARK-POCKET-NOTE-1",')],['oversize','x'.repeat(16385)]]){const bad=path.join(dir,name+'.json');fs.writeFileSync(bad,data);assert.notEqual(run(bad,capsule,c.receipt.capsule_manifest_sha256).status,0,name);checks.push(name+' refused')}
 if(actualNote){const b=fs.readFileSync(actualNote),p=pass(run(actualNote,capsule,c.receipt.capsule_manifest_sha256));assert.equal(p.id,await sha(b));assert.equal(p.trust,'UNVERIFIED_OBSERVATION');checks.push('Actual Edge-generated Pocket observation verified by native CLI')}
 console.log(JSON.stringify({status:'PASS',checks,scope:'Exact native CLI validation, no archive opened or amended'}))
}finally{fs.rmSync(dir,{recursive:true,force:true})}