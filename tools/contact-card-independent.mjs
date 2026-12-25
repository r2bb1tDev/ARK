import {readFileSync} from "node:fs";
import {createPublicKey,verify,createHash} from "node:crypto";
import {pathToFileURL} from "node:url";
export function verifyContact(text){
 if(typeof text!=="string"||Buffer.byteLength(text)>1024)throw Error("Contact card exceeds size limit");
 // Native ARK emits a three-key canonical compact JSON object; independently reject duplicate/extra fields.
 const pattern=/^\s*\{\s*"public_key"\s*:\s*"([0-9a-f]{64})"\s*,\s*"schema"\s*:\s*"ARK-CONTACT-1"\s*,\s*"signature"\s*:\s*"([0-9a-f]{128})"\s*\}\s*$/;
 const match=pattern.exec(text);if(!match)throw Error("Invalid canonical contact card");
 const [,publicHex,sig]=match;const raw=Buffer.from(publicHex,"hex");
 const key=createPublicKey({key:Buffer.concat([Buffer.from("302a300506032b6570032100","hex"),raw]),format:"der",type:"spki"});
 if(!verify(null,Buffer.from("ARK-CONTACT-1\n"+publicHex+"\n"),key,Buffer.from(sig,"hex")))throw Error("Invalid contact signature");
 return {verified:true,fingerprint:createHash("sha256").update(raw).digest("hex"),card_sha256:createHash("sha256").update(text).digest("hex"),trust_established:false,network_used:false};
}
if(process.argv[1]&&pathToFileURL(process.argv[1]).href===import.meta.url){
 try{const p=process.argv[2];if(!p)throw Error("Usage: node tools/contact-card-independent.mjs CARD.json");const f=readFileSync(p);if(f.length>1024)throw Error("Contact too large");console.log(JSON.stringify(verifyContact(f.toString("utf8"))));}catch(e){console.error(String(e));process.exitCode=1}
}