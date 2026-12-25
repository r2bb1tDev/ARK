// Offline, public-key-only staging of a version-bound Tauri update feed.
// Never invokes a signer, installs software, accesses the network or publishes files.
import { createHash, createPublicKey, verify } from 'node:crypto';
import { lstatSync, readFileSync, mkdirSync, writeFileSync, realpathSync } from 'node:fs';
import { resolve, basename, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const sha = bytes => createHash('sha256').update(bytes).digest('hex');
const invariant = (ok, message) => { if (!ok) throw new Error(message); };
const versionOK = value => typeof value === 'string' && value.length < 64 &&
  /^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$/.test(value);
const hex64 = value => typeof value === 'string' && /^[a-fA-F0-9]{64}$/.test(value);
function b64(text, size) {
  invariant(typeof text === 'string' && text.length <= 8192 &&
    /^[A-Za-z0-9+/]+={0,2}$/.test(text), 'Invalid base64');
  const bytes = Buffer.from(text, 'base64');
  invariant(bytes.toString('base64') === text && (!size || bytes.length === size), 'Invalid base64 length or encoding');
  return bytes;
}
function lines(encoded, count) {
  const arr = b64(encoded.trim()).toString('utf8').trimEnd().split(/\r?\n/);
  invariant(arr.length === count && arr[0].startsWith('untrusted comment: '), 'Invalid minisign envelope');
  return arr;
}
export function publisherFingerprint(publicKey) {
  const p = lines(publicKey, 2), bytes = b64(p[1], 42);
  invariant(bytes.subarray(0, 2).toString() === 'Ed', 'Unsupported publisher key');
  return sha(bytes.subarray(10));
}
export function verifyPackage({version, filename, bytes, key, signature, expectedSha, expectedFingerprint}) {
  invariant(versionOK(version), 'Expected stable numeric version');
  invariant(filename === `ARK-${version}-windows-x64-compact-setup.exe`, 'Unexpected asset name');
  invariant(Buffer.isBuffer(bytes) && bytes.length > 0 && bytes.length <= 64 * 1024 * 1024, 'Invalid compact package size');
  invariant(hex64(expectedSha) && sha(bytes) === expectedSha.toLowerCase(), 'Installer SHA-256 mismatch');
  invariant(hex64(expectedFingerprint) && publisherFingerprint(key) === expectedFingerprint.toLowerCase(), 'Publisher fingerprint mismatch');
  const p=lines(key, 2), s=lines(signature, 4), pk=b64(p[1], 42), sig=b64(s[1], 74), global=b64(s[3], 64);
  const algo = sig.subarray(0, 2).toString();
  invariant(algo === 'ED' || algo === 'Ed', 'Unsupported signature algorithm');
  invariant(pk.subarray(2, 10).equals(sig.subarray(2, 10)), 'Signature key ID mismatch');
  invariant(s[2].startsWith('trusted comment: '), 'Missing trusted comment');
  const keyObject = createPublicKey({key:Buffer.concat([Buffer.from('302a300506032b6570032100','hex'),pk.subarray(10)]),format:'der',type:'spki'});
  const data = algo === 'ED' ? createHash('blake2b512').update(bytes).digest() : bytes;
  const raw = sig.subarray(10), comment = s[2].slice(17);
  invariant(verify(null, data, keyObject, raw), 'Invalid installer signature');
  invariant(verify(null, Buffer.concat([raw,Buffer.from(comment)]), keyObject, global), 'Invalid trusted comment signature');
  const versions = comment.split('\t').filter(x=>x.startsWith('version:')).map(x=>x.slice(8));
  invariant(versions.length === 1 && versions[0] === version, 'Missing or mismatched signed version');
  return {version, platforms:{'windows-x86_64':{
    signature:signature.trim(),
    url:`https://github.com/r2bb1tDev/ARK/releases/download/v${version}/${filename}`
  }}};
}
function regular(path, max) {
  const p = resolve(path), stat = lstatSync(p);
  invariant(stat.isFile() && !stat.isSymbolicLink() && stat.size > 0 && stat.size <= max, 'Invalid input file');
  return readFileSync(p);
}
export function stage(args) {
  const [version,installer,publicKey,expectedSha,expectedFingerprint,output] = args;
  invariant(args.length === 6 && versionOK(version), 'Usage: node tools/prepare-release-feed.mjs VERSION INSTALLER PUBLIC_KEY.pub SHA256 PUBLISHER_FINGERPRINT NEW_OUTPUT_DIR');
  invariant(publicKey.toLowerCase().endsWith('.pub'), 'Only a public-key file is accepted');
  const filename=basename(installer), bytes=regular(installer,64*1024*1024);
  invariant(bytes.length > 512 && bytes.subarray(0,2).toString() === 'MZ', 'Expected Windows installer, not a synthetic fixture');
  const key=regular(publicKey,8192).toString('utf8'), signature=regular(installer+'.sig',8192).toString('utf8');
  const manifest=verifyPackage({version,filename,bytes,key,signature,expectedSha,expectedFingerprint});
  const dir=resolve(output);
  mkdirSync(dir); // fails closed if output already exists; no recursive overwrite
  invariant(realpathSync(dir) === dir || process.platform === 'win32' && realpathSync(dir).toLowerCase() === dir.toLowerCase(), 'Unexpected output path');
  const feed=Buffer.from(JSON.stringify(manifest,null,2)+'\n'), sig=Buffer.from(signature.trim()+'\n');
  for(const [name,data] of [[filename,bytes],[filename+'.sig',sig],['latest.json',feed]]) writeFileSync(join(dir,name),data,{flag:'wx'});
  const receipt=[filename,filename+'.sig','latest.json'].map(name=>sha(readFileSync(join(dir,name)))+'  '+name).join('\n')+'\n';
  writeFileSync(join(dir,'SHA256.txt'),receipt,{flag:'wx'});
  invariant(sha(readFileSync(join(dir,filename))) === expectedSha.toLowerCase(), 'Staged copy mismatch');
  return {version,sha256:expectedSha.toLowerCase(),publisherFingerprint:expectedFingerprint.toLowerCase(),status:'LOCAL_STAGE_ONLY'};
}
if(process.argv[1] && resolve(process.argv[1])===fileURLToPath(import.meta.url)) {
  try { console.log(JSON.stringify(stage(process.argv.slice(2)))); }
  catch(e) { console.error('ARK RELEASE STAGING REFUSED: '+e.message); process.exitCode=1; }
}
