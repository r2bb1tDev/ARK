import fs from 'node:fs/promises';import {PocketLibrary,LIB_LIMITS} from './src/pocket-library.mjs';
async function main(){
 const [cmd,input,expected,id,output,...extra]=process.argv.slice(2);
 if(extra.length||!['inspect','extract'].includes(cmd)||!input||(cmd==='inspect'&&(expected||id||output))||(cmd==='extract'&&(!expected||!id||!output)))throw Error('Usage: inspect INPUT.arkpocket | extract INPUT.arkpocket EXPECTED_MANIFEST_SHA256 MEMBER_SHA256 OUTPUT.arkcapsule');
 const stat=await fs.stat(input);if(!stat.isFile()||stat.size>12+LIB_LIMITS.header+LIB_LIMITS.bytes)throw Error('Invalid collection size');
 const fd=await fs.open(input,'r');let data;try{data=Buffer.alloc(stat.size);const {bytesRead}=await fd.read(data,0,data.length,0);if(bytesRead!==data.length||(await fd.stat()).size!==stat.size)throw Error('Collection changed during read')}finally{await fd.close()}
 const r=await PocketLibrary.read(data,cmd==='extract'?expected:null);
 if(cmd==='inspect'){console.log(JSON.stringify({schema:'ARK-POCKET-LIBRARY-RECEIPT-1',manifest_sha256:r.manifest,file_sha256:r.fileSha256,entries:r.library.summaries(),integrity:'VERIFIED_BYTES_ONLY',content_trust:'UNVERIFIED_CONTENT'},null,2));return}
 const bytes=await r.library.exactBytes(id);await fs.writeFile(output,bytes,{flag:'wx'});
 console.log(JSON.stringify({manifest_sha256:r.manifest,member_sha256:id,bytes:bytes.length,content_trust:'UNVERIFIED_CONTENT'}))
}
main().catch(e=>{console.error(e.message);process.exitCode=1})
