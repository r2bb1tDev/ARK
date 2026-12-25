import {Decompress as ArkZstdDecompress} from '../vendor/fzstd-0.1.1/index.mjs';
// Restricted single-frame Zstd profile per RFC 8878; independent SHA-256 of
// the exact original model is always checked by the capsule reader.
const ZMAX=8*1024*1024;
function zfail(t){throw Error('Zstd profile: '+t)}
export function inspectZstdFrame(b,expected){
 if(!(b instanceof Uint8Array)||!Number.isSafeInteger(expected)||expected<20||expected>ZMAX||b.length<9||b.length>ZMAX)zfail('invalid sizes');
 const v=new DataView(b.buffer,b.byteOffset,b.byteLength);if(v.getUint32(0,true)!==0xfd2fb528)zfail('not a regular frame');
 const d=b[4],single=Boolean(d&32),flag=d>>6;let i=5,window=0;
 // fzstd does not independently verify optional XXH64 checksum: do not accept it silently.
 if(d&31)zfail('dictionary, checksum or reserved bits not supported; use raw export');
 if(!single){if(i>=b.length)zfail('missing window');const w=b[i++],base=2**(10+(w>>3));window=base+base/8*(w&7)}
 const len=flag===0?(single?1:0):flag===1?2:flag===2?4:8;
 if(i+len>b.length)zfail('truncated content size');
 let size=null;if(len){let n=0n;for(let j=0;j<len;j++)n|=BigInt(b[i+j])<<BigInt(8*j);if(len===2)n+=256n;if(n!==BigInt(expected))zfail('content size mismatch');size=Number(n);i+=len}
 if(single)window=size;
 if(!Number.isSafeInteger(window)||window<=0||window>ZMAX)zfail('window exceeds 8 MiB');
 const maxBlock=Math.min(window,128*1024);let blocks=0,known=0,last=false;
 while(!last){
  if(i+3>b.length||++blocks>1024)zfail('truncated or excessive blocks');
  const h=b[i]|(b[i+1]<<8)|(b[i+2]<<16);i+=3;last=Boolean(h&1);const type=(h>>1)&3,n=h>>>3;
  if(type===3||n>maxBlock)zfail('invalid block type or block size');const stored=type===1?1:n;
  if(i+stored>b.length)zfail('truncated block');i+=stored;
  if(type===0||type===1){known+=n;if(known>expected)zfail('raw/RLE output exceeds declared size')}
 }
 if(i!==b.length)zfail('trailing or concatenated frames refused');
 return {window,blocks,contentSize:size};
}
export function decodeZstdBounded(b,expected){
 inspectZstdFrame(b,expected);
 const out=new Uint8Array(expected);let n=0,done=false;
 const stream=new ArkZstdDecompress((chunk,last)=>{
  if(chunk.length>128*1024||n+chunk.length>expected)zfail('decoded size exceeds declared size');
  out.set(chunk,n);n+=chunk.length;if(last)done=true;
 });
 stream.push(b,true);
 if(!done||n!==expected)zfail('decoded size mismatch');
 return out;
}
