import fs from 'node:fs';import assert from 'node:assert/strict';import {zstdCompressSync,zstdDecompressSync,constants} from 'node:zlib';
import {inspectZstdFrame,decodeZstdBounded} from './src/zstd-profile.mjs';
import {decodeRawCapsule,sha,canonical} from './src/pocket-core.mjs';
const root=new URL('./',import.meta.url),file=fs.readFileSync(new URL('reference/ARK-Civil-Demo.arkcapsule',root)),n=file.readUInt32LE(8),packed=file.subarray(12+n),cap=await decodeRawCapsule(file),checks=[];
const ok=s=>checks.push(s),fail=(s,fn,re)=>{assert.throws(fn,re);ok(s)};
const meta=inspectZstdFrame(packed,cap.raw.length);assert.equal(meta.contentSize,cap.raw.length);assert.deepEqual(Buffer.from(decodeZstdBounded(packed,cap.raw.length)),zstdDecompressSync(packed));ok('Golden decompressed exactly like native zlib');
for(const size of [20,255,256,50000,131072,131073,1024*1024,8*1024*1024]){
 const b=Buffer.alloc(size);for(let i=0;i<size;i++)b[i]=(i*73+Math.floor(i/17))%251;const z=zstdCompressSync(b);
 assert.deepEqual(Buffer.from(decodeZstdBounded(z,size)),b)
}
ok('Eight native Zstd sizes, including multi-block and exact 8 MiB');
const streamInput=Buffer.from('ARK civil educational sample '.repeat(20000));
const noSize=zstdCompressSync(streamInput,{params:{[constants.ZSTD_c_contentSizeFlag]:0}});assert.equal(inspectZstdFrame(noSize,streamInput.length).contentSize,null);assert.deepEqual(Buffer.from(decodeZstdBounded(noSize,streamInput.length)),streamInput);ok('Unknown content size handled under explicit window and output bounds');
const crc=zstdCompressSync(streamInput,{params:{[constants.ZSTD_c_checksumFlag]:1}});fail('Checksum variant refused, never silently ignored',()=>decodeZstdBounded(crc,streamInput.length),/checksum/);
const dict=Buffer.from(packed);dict[4]|=1;fail('Dictionary format refused',()=>decodeZstdBounded(dict,cap.raw.length),/dictionary/);
const reserved=Buffer.from(packed);reserved[4]|=8;fail('Reserved bit refused',()=>decodeZstdBounded(reserved,cap.raw.length),/reserved/);
const large=Buffer.from(noSize);large[5]=0xff;fail('Oversized window refused before decompression',()=>decodeZstdBounded(large,streamInput.length),/window/);
fail('Incorrect declared size refused',()=>decodeZstdBounded(packed,cap.raw.length-1),/content size/);
fail('Concatenated frames refused',()=>decodeZstdBounded(Buffer.concat([packed,packed]),cap.raw.length),/trailing/);
fail('Trailing byte refused',()=>decodeZstdBounded(Buffer.concat([packed,Buffer.from([0])]),cap.raw.length),/trailing/);
fail('Truncation refused',()=>decodeZstdBounded(packed.subarray(0,packed.length-1),cap.raw.length),/truncated/);
const block=Buffer.from(packed);block[7]|=6;fail('Reserved block rejected',()=>decodeZstdBounded(block,cap.raw.length),/block/);
fail('Oversized declared output rejected',()=>decodeZstdBounded(packed,8*1024*1024+1),/sizes/);
// Content hash is authoritative; mutate a compressed payload byte to ensure corrupted outputs never admitted.
let attempts=0,rejected=0,unchanged=0;for(let i=0;i<64;i++){const bad=Buffer.from(file);const idx=12+n+10+((i*997)%(packed.length-10));bad[idx]^=1<<(i%8);attempts++;try{const result=await decodeRawCapsule(bad);assert.deepEqual(Buffer.from(result.raw),Buffer.from(cap.raw));unchanged++}catch(e){if(e instanceof assert.AssertionError)throw e;rejected++}}
assert.equal(attempts,rejected+unchanged);ok('64 changed compressed bytes: wrong restored model never admitted');
const report={status:'PASS',runtime:process.version,platform:process.platform,checks,mutations:{attempts,rejected,unchanged},scope:'bounded Zstd profile, synthetic native codec and golden capsule; not independent security audit'};console.log(JSON.stringify(report));fs.writeFileSync(new URL('reports/zstd-profile.json',root),JSON.stringify(report,null,2))
