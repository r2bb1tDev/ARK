import {decodeRawCapsule,canonical,sha,LIMITS} from "./pocket-core.mjs";
// ARK Pocket P1: portable bounded, exact-byte collection. No automatic trust.
export const LIB_LIMITS=Object.freeze({entries:24,bytes:32*1024*1024,header:64*1024});
const libEnc=new TextEncoder(),libDec=new TextDecoder('utf-8',{fatal:true,ignoreBOM:true});
const LIB_MAGIC='ARKPOCK1';
function libFail(m){throw Error(m)}
function libKeys(o,k){if(!o||typeof o!=='object'||Array.isArray(o)||Object.keys(o).length!==k.length||k.some(x=>!Object.hasOwn(o,x)))libFail('Unsupported library schema')}
const libInt=(n,min,max)=>Number.isSafeInteger(n)&&n>=min&&n<=max;
const libDigest=x=>typeof x==='string'&&/^[a-f0-9]{64}$/.test(x);
export class PocketLibrary {
 #entries=new Map();#total=0;
 get count(){return this.#entries.size} get bytes(){return this.#total}
 summaries(query=''){
  const q=String(query).trim().toLowerCase().slice(0,160);
  const a=[...this.#entries.values()];
  return a.filter(e=>!q||[e.c.passport.title,e.c.passport.model,e.c.passport.revision,e.c.sourceDocument?.title,e.c.sourceDocument?.text,...e.c.passport.components.flatMap(p=>[p.code,p.name])].some(v=>typeof v==='string'&&v.toLowerCase().includes(q))).map(e=>{
   const conflicting=a.some(other=>other!==e&&other.c.passport.id===e.c.passport.id&&other.c.passport.revision===e.c.passport.revision&&(other.c.receipt.object_sha256!==e.c.receipt.object_sha256||other.c.receipt.model_sha256!==e.c.receipt.model_sha256));
   const alternate=a.some(other=>other!==e&&other.c.passport.id===e.c.passport.id&&other.c.passport.revision!==e.c.passport.revision);
   return {id:e.c.fileSha256,title:e.c.passport.title,model:e.c.passport.model,revision:e.c.passport.revision,bytes:e.bytes.length,conflict:conflicting,otherRevision:alternate,trust:'UNVERIFIED_CONTENT'};
  });
 }
 has(id){return this.#entries.has(id)}
 remove(id){const e=this.#entries.get(id);if(!e)return false;this.#total-=e.bytes.length;return this.#entries.delete(id)}
 clear(){this.#entries.clear();this.#total=0}
 // Revalidate complete copy each time a selected record is opened.
 async open(id){const e=this.#entries.get(id);if(!e)libFail('Missing local capsule');return decodeRawCapsule(e.bytes,e.c.receipt.capsule_manifest_sha256)}
 async exactBytes(id){const e=this.#entries.get(id);if(!e)libFail('Missing local capsule');const bytes=new Uint8Array(e.bytes),c=await decodeRawCapsule(bytes,e.c.receipt.capsule_manifest_sha256);if(c.fileSha256!==id)libFail('Member digest mismatch');return bytes}
 async add(input,expected=null){
  const b=input instanceof Uint8Array?input:new Uint8Array(input);
  if(!libInt(b.length,12,LIMITS.capsule))libFail('Invalid capsule size');
  const bytes=new Uint8Array(b),c=await decodeRawCapsule(bytes,expected);
  if(this.has(c.fileSha256))return {id:c.fileSha256,duplicate:true};
  if(this.count>=LIB_LIMITS.entries||this.bytes+bytes.length>LIB_LIMITS.bytes)libFail('Pocket library capacity exceeded');
  this.#entries.set(c.fileSha256,{bytes,c});this.#total+=bytes.length;return {id:c.fileSha256,duplicate:false};
 }
 async export(){
  if(!this.count)libFail('Empty library');
  const entries=[...this.#entries.values()].sort((a,b)=>a.c.fileSha256<b.c.fileSha256?-1:1);
  const total=entries.reduce((n,e)=>n+e.bytes.length,0);const payload={entries:entries.map(e=>({sha256:e.c.fileSha256,manifest_sha256:e.c.receipt.capsule_manifest_sha256,bytes:e.bytes.length})),total_bytes:total};
  const h={schema:'ARK-POCKET-LIBRARY-1',payload,sha256:await sha(canonical(payload))},header=libEnc.encode(canonical(h));
  if(header.length>LIB_LIMITS.header)libFail('Library header exceeds limit');
  const out=new Uint8Array(12+header.length+total);out.set(libEnc.encode(LIB_MAGIC));new DataView(out.buffer).setUint32(8,header.length,true);out.set(header,12);let o=12+header.length;for(const e of entries){out.set(e.bytes,o);o+=e.bytes.length}return out;
 }
 // Import into temporary instance; caller may explicitly replace only after full validation.
 static async read(input,expected=null){
  const incoming=input instanceof Uint8Array?input:new Uint8Array(input);
  if(!libInt(incoming.length,13,12+LIB_LIMITS.header+LIB_LIMITS.bytes)||libDec.decode(incoming.subarray(0,8))!==LIB_MAGIC)libFail('Invalid library size or magic');
  const b=new Uint8Array(incoming);
  const n=new DataView(b.buffer,b.byteOffset,b.byteLength).getUint32(8,true);if(!libInt(n,1,LIB_LIMITS.header)||12+n>b.length)libFail('Invalid library header');
  const string=libDec.decode(b.subarray(12,12+n)),h=JSON.parse(string);libKeys(h,['schema','payload','sha256']);libKeys(h.payload,['entries','total_bytes']);
  if(canonical(h)!==string||h.schema!=='ARK-POCKET-LIBRARY-1'||!libDigest(h.sha256)||h.sha256!==await sha(canonical(h.payload)))libFail('Library manifest integrity mismatch');
  if(expected!==null&&(!libDigest(expected)||expected!==h.sha256))libFail('Expected library manifest mismatch');
  const p=h.payload;if(!Array.isArray(p.entries)||!libInt(p.entries.length,1,LIB_LIMITS.entries)||!libInt(p.total_bytes,12,LIB_LIMITS.bytes)||12+n+p.total_bytes!==b.length)libFail('Library size mismatch');
  const lib=new PocketLibrary();let offset=12+n,last='';
  for(const entry of p.entries){libKeys(entry,['sha256','manifest_sha256','bytes']);if(!libDigest(entry.sha256)||!libDigest(entry.manifest_sha256)||entry.sha256<=last||!libInt(entry.bytes,12,LIMITS.capsule)||offset+entry.bytes>b.length)libFail('Invalid or duplicate library entry');last=entry.sha256;
   const bytes=b.subarray(offset,offset+entry.bytes);if(await sha(bytes)!==entry.sha256)libFail('Library member digest mismatch');
   const result=await lib.add(bytes,entry.manifest_sha256);if(result.duplicate||result.id!==entry.sha256)libFail('Unexpected library entry');offset+=entry.bytes;
  }
  if(offset!==b.length||lib.bytes!==p.total_bytes)libFail('Trailing or missing bytes');
  return {library:lib,manifest:h.sha256,fileSha256:await sha(b)};
 }
}
