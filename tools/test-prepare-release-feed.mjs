import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync} from 'node:fs';
import {verifyPackage,publisherFingerprint,stage} from './prepare-release-feed.mjs';
const f=JSON.parse(readFileSync(new URL('./release-signature-test.json', import.meta.url),'utf8'));
const bytes=Buffer.from(f.data,'base64');
const sha=createHash('sha256').update(bytes).digest('hex');
const expectedFingerprint=publisherFingerprint(f.pubkey);
const base={version:'0.5.2',filename:'ARK-0.5.2-windows-x64-compact-setup.exe',bytes,key:f.pubkey,signature:f.signature,expectedSha:sha,expectedFingerprint};
const feed=verifyPackage(base);
assert.equal(feed.version,'0.5.2');
assert.equal(feed.platforms['windows-x86_64'].url,'https://github.com/r2bb1tDev/ARK/releases/download/v0.5.2/ARK-0.5.2-windows-x64-compact-setup.exe');
assert.equal(feed.platforms['windows-x86_64'].signature,f.signature.trim());
for(const override of [
  {expectedFingerprint:'0'.repeat(64)}, {expectedSha:'0'.repeat(64)},
  {bytes:Buffer.from('changed')}, {signature:f.wrong_signature},
  {signature:f.legacy_signature}, {signature:f.forged_signature},
  {version:'0.5.3', filename:'ARK-0.5.3-windows-x64-compact-setup.exe'},
  {filename:'malicious.exe'}, {version:'../0.5.2'}, {signature:'!!!'}
]) assert.throws(()=>verifyPackage({...base,...override}));
assert.throws(()=>stage([]));
assert.throws(()=>stage(['0.5.2','not-an-installer','private.key',sha,expectedFingerprint,'unused']));
console.log('RELEASE FEED PASS: exact signature, publisher and package SHA-256, canonical URL, replay/tampering/invalid inputs refused; synthetic fixture, no real publication.');

// Exercise CI configuration in a disposable local environment using the synthetic public fixture.
import {spawnSync} from 'node:child_process';
import {mkdtempSync,writeFileSync,unlinkSync,rmdirSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join,resolve} from 'node:path';
const d=mkdtempSync(join(tmpdir(),'ark-test-public-key-'));
const target=join(d,'github-env.txt');
try {
  writeFileSync(target,'',{flag:'wx'});
  const run=(expected,actions='true',key=f.pubkey)=>spawnSync(process.execPath,[resolve('tools/configure-release-public-key.mjs')],{
    env:{...process.env,GITHUB_ACTIONS:actions,GITHUB_ENV:target,ARK_PUBLISHER_PUBLIC_KEY_INPUT:key,ARK_EXPECTED_PUBLISHER_FINGERPRINT:expected},
    encoding:'utf8',windowsHide:true
  });
  assert.equal(run(expectedFingerprint).status,0);
  const exact=readFileSync(target,'utf8');
  assert.equal(exact,'ARK_ENABLE_PUBLIC_UPDATES=yes\nARK_RELEASE_PUBLIC_KEY='+f.pubkey.trim()+'\nARK_EXPECTED_PUBLISHER_FINGERPRINT='+expectedFingerprint+'\n');
  assert.notEqual(run('0'.repeat(64)).status,0);
  assert.notEqual(run(expectedFingerprint,'false').status,0);
  assert.notEqual(run(expectedFingerprint,'true',f.pubkey+'\nINJECTED=yes').status,0);
  assert.equal(readFileSync(target,'utf8'),exact);
  console.log('PUBLIC KEY CONFIG PASS: verified public fixture only, invalid fingerprint/environment/injected lines refused.');
} finally { unlinkSync(target);rmdirSync(d); }
