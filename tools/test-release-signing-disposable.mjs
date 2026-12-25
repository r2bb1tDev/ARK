import { strict as assert } from 'node:assert';
import { spawnSync } from 'node:child_process';
import { createHash, createPublicKey, verify } from 'node:crypto';
import { mkdtempSync, writeFileSync, readFileSync, unlinkSync, rmdirSync, existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve, dirname } from 'node:path';

const base = resolve(tmpdir());
const dir = mkdtempSync(join(base, 'ark-test-signing-'));
assert.equal(dirname(dir), base);
const key = join(dir, 'test-only.key'), other = join(dir, 'other-test-only.key');
const fixture = join(dir, 'synthetic-not-an-installer.bin');
const legacy = join(dir, 'synthetic-legacy.bin');
const wrong = join(dir, 'synthetic-wrong-key.bin');
const pw = 'ARK-disposable-test-only-not-a-production-credential';
const bytes = Buffer.from('ARK synthetic update verification fixture. It is not an executable.\n');
function signer(args) {
  const result = spawnSync('cargo', ['tauri','signer', ...args], {encoding:'utf8', windowsHide:true, cwd:dir, timeout:60000});
  if (result.status !== 0) throw new Error('Tauri signer failed: '+ (result.error?.code || result.status));
}
const read = f => readFileSync(f,'utf8').trim();
const decode = s => Buffer.from(s,'base64');
const unpack = s => decode(s).toString('utf8').trim().split(/\r?\n/);
function check(pub, sig, content, version) {
  const p = unpack(pub), s = unpack(sig);
  assert.equal(p.length,2); assert.equal(s.length,4);
  assert.ok(p[0].startsWith('untrusted comment: '));
  assert.ok(s[0].startsWith('untrusted comment: '));
  assert.ok(s[2].startsWith('trusted comment: '));
  const pk = decode(p[1]), signature = decode(s[1]), global = decode(s[3]);
  assert.equal(pk.length,42); assert.equal(signature.length,74); assert.equal(global.length,64);
  assert.equal(pk.subarray(0,2).toString(),'Ed');
  const algo = signature.subarray(0,2).toString();
  assert.ok(algo==='ED'||algo==='Ed');
  assert.deepEqual(pk.subarray(2,10),signature.subarray(2,10));
  const publicKey = createPublicKey({key:Buffer.concat([Buffer.from('302a300506032b6570032100','hex'),pk.subarray(10)]),format:'der',type:'spki'});
  const data = algo==='ED'?createHash('blake2b512').update(content).digest():content;
  const raw = signature.subarray(10);
  const comment = s[2].slice(17);
  assert.ok(verify(null,data,publicKey,raw),'package signature invalid');
  assert.ok(verify(null,Buffer.concat([raw,Buffer.from(comment)]),publicKey,global),'trusted comment signature invalid');
  const versions=comment.split('\t').filter(x=>x.startsWith('version:')).map(x=>x.slice(8));
  assert.deepEqual(versions,[version],' signed version missing or mismatched');
}
try {
  signer(['generate','--ci','-p',pw,'-w',key]);
  signer(['generate','--ci','-p',pw,'-w',other]);
  writeFileSync(fixture,bytes,{flag:'wx'});
  writeFileSync(legacy,bytes,{flag:'wx'});
  writeFileSync(wrong,bytes,{flag:'wx'});
  signer(['sign','-f',key,'-p',pw,'--app-version','0.5.2',fixture]);
  signer(['sign','-f',key,'-p',pw,legacy]);
  signer(['sign','-f',other,'-p',pw,'--app-version','0.5.2',wrong]);
  const pub=read(key+'.pub'), sig=read(fixture+'.sig');
  check(pub,sig,bytes,'0.5.2');
  assert.throws(()=>check(pub,sig,Buffer.from('tampered'),'0.5.2'));
  assert.throws(()=>check(read(other+'.pub'),sig,bytes,'0.5.2'));
  assert.throws(()=>check(pub,sig,bytes,'0.5.3'));
  assert.throws(()=>check(pub,read(legacy+'.sig'),bytes,'0.5.2'));
  const forged=unpack(sig); forged[2]=forged[2].replace('version:0.5.2','version:0.5.3');
  assert.notEqual(forged[2],unpack(sig)[2]);
  assert.throws(()=>check(pub,Buffer.from(forged.join('\n')+'\n').toString('base64'),bytes,'0.5.3'));
  assert.throws(()=>check(pub,read(wrong+'.sig'),bytes,'0.5.2'));
  if(process.argv[2]) writeFileSync(process.argv[2], JSON.stringify({purpose:'synthetic test only, never production', data:bytes.toString('base64'), pubkey:pub, signature:sig, legacy_signature:read(legacy+'.sig'), wrong_signature:read(wrong+'.sig'), forged_signature:Buffer.from(forged.join('\n')+'\n').toString('base64')},null,2)+'\n',{flag:'wx'});
  console.log('ARK SIGNING TEST PASS: genuine Tauri CLI signature, wrong key, modified bytes, replay, absent signed version, forged signed comment. Independent verification only; no application installation or production key.');
} finally {
  for (const f of [key,key+'.pub',other,other+'.pub',fixture,fixture+'.sig',legacy,legacy+'.sig',wrong,wrong+'.sig']) if(existsSync(f)) unlinkSync(f);
  rmdirSync(dir);
}
