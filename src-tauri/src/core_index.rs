use serde::{Deserialize,Serialize};
use serde_json::Value;
use sha2::{Digest,Sha256};
use std::io::Read;
pub const MAX_INDEX:usize=1024*1024;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
fn sha(bytes:&[u8])->String{format!("{:x}",Sha256::digest(bytes))}
fn hex(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
fn text(s:&str,max:usize)->bool{!s.trim().is_empty()&&s.len()<=max&&!s.chars().any(|c|c.is_control()&&!matches!(c,'\n'|'\r'|'\t'))}
#[derive(Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry{
 id:String,manifest_sha256:String,object_sha256:String,model_sha256:String,signer:String,signature_sha256:String,title:String,model:String,revision:String,bytes:u64,
 status:String,distribution_authorized:bool,content_trust:String,sender_identity:String,physical_validation:String
}
#[derive(Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Payload{revision:u64,catalog_sha256:String,entries:Vec<Entry>}
#[derive(Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope{schema:String,payload:Payload,sha256:String}
pub fn parse(input:&[u8])->Result<Value>{
 if input.is_empty()||input.len()>MAX_INDEX{return Err("Core index size out of bounds".into())}
 let e:Envelope=serde_json::from_slice(input)?;
 let canonical=serde_json::to_vec(&serde_json::to_value(&e)?)?;
 if canonical!=input||e.schema!="ARK-CORE-INDEX-1"||!hex(&e.sha256)||sha(&serde_json::to_vec(&serde_json::to_value(&e.payload)?)?)!=e.sha256||!hex(&e.payload.catalog_sha256)||e.payload.revision>9_007_199_254_740_991||e.payload.entries.len()>256{return Err("Core index integrity or limits invalid".into())}
 let mut seen=std::collections::HashSet::new();
 for r in &e.payload.entries{
  if ![&r.id,&r.manifest_sha256,&r.object_sha256,&r.model_sha256,&r.signer,&r.signature_sha256].into_iter().all(|h|hex(h))||!seen.insert(r.id.clone())||!text(&r.title,640)||!text(&r.model,320)||!text(&r.revision,160)||r.bytes<12||r.bytes>9*1024*1024||r.status!="published"||!r.distribution_authorized||r.content_trust!="UNVERIFIED_CONTENT"||r.sender_identity!="NOT_ESTABLISHED_BY_SIGNATURE_ALONE"||r.physical_validation!="NOT_ESTABLISHED"{return Err("Unsupported, duplicate or promoted Core index entry".into())}
 }
 Ok(serde_json::json!({"schema":"ARK-CORE-INDEX-PREVIEW-1","revision":e.payload.revision,"catalog_sha256":e.payload.catalog_sha256,"index_sha256":e.sha256,"index_file_sha256":sha(input),"entries":e.payload.entries,"integrity":"INDEX_BYTES_ONLY","catalog_authentication":"NOT_ESTABLISHED","content_trust":"UNVERIFIED_CONTENT","archive_imported":false}))
}
pub fn read(path:&std::path::Path)->Result<Value>{let mut b=Vec::new();std::fs::File::open(path)?.take((MAX_INDEX+1) as u64).read_to_end(&mut b)?;parse(&b)}
#[derive(Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct IndexSignature{schema:String,index_sha256:String,index_bytes:u64,revision:u64,catalog_sha256:String,public_key:String,signature:String}
fn decode_hex(s:&str,n:usize)->Result<Vec<u8>>{if s.len()!=n*2||!s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')){return Err("Invalid signature hex".into())}Ok((0..s.len()).step_by(2).map(|i|u8::from_str_radix(&s[i..i+2],16)).collect::<std::result::Result<Vec<_>,_>>()?)}
pub fn verify_signed(index:&[u8],signature:&[u8],expected:&str,previous:Option<&Value>)->Result<Value>{
 let p=parse(index)?;if !hex(expected)||signature.is_empty()||signature.len()>8192{return Err("Expected fingerprint and bounded Core signature required".into())}
 let v:IndexSignature=serde_json::from_slice(signature)?;if serde_json::to_vec(&serde_json::to_value(&v)?)?!=signature||v.schema!="ARK-CORE-INDEX-SIG-1"||v.index_sha256!=sha(index)||v.index_bytes!=index.len() as u64||p["revision"]!=v.revision||p["catalog_sha256"]!=v.catalog_sha256{return Err("Index signature metadata mismatch".into())}
 let key=decode_hex(&v.public_key,32)?;let sig=decode_hex(&v.signature,64)?;let fp=sha(&key);if fp!=expected{return Err("Unexpected Core catalogue signer".into())}
 let statement=format!("ARK-CORE-INDEX-SIG-1\n{}\n{}\n{}\n{}\n{}\n",v.index_sha256,v.index_bytes,v.revision,v.catalog_sha256,v.public_key);
 ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519,&key).verify(statement.as_bytes(),&sig).map_err(|_|"Invalid Core Ed25519 signature")?;
 if let Some(old)=previous{if old.as_object().map(|o|o.len())!=Some(7)||old["schema"]!="ARK-CORE-INDEX-RECEIPT-1"||old["signer_fingerprint"]!=fp||old["signature_valid"]!=true||old["content_trust"]!="UNVERIFIED_CONTENT"||!old["catalog_sha256"].as_str().is_some_and(hex)||!old["index_sha256"].as_str().is_some_and(hex){return Err("Invalid prior Core receipt".into())}
  let rev=old["revision"].as_u64().ok_or("Invalid prior revision")?;if rev>9_007_199_254_740_991||v.revision<rev||(v.revision==rev&&(old["catalog_sha256"]!=v.catalog_sha256||old["index_sha256"]!=v.index_sha256)){return Err("Core catalogue rollback or conflicting revision".into())}}
 let receipt=serde_json::json!({"schema":"ARK-CORE-INDEX-RECEIPT-1","signer_fingerprint":fp,"revision":v.revision,"catalog_sha256":v.catalog_sha256,"index_sha256":v.index_sha256,"signature_valid":true,"content_trust":"UNVERIFIED_CONTENT"});
 let mut out=p;out["catalog_authentication"]="SIGNATURE_MATCHES_EXPECTED_FINGERPRINT".into();out["signature_receipt"]=receipt;out["rollback_check"]=if previous.is_some(){"PRIOR_RECEIPT_COMPARED"}else{"NO_PRIOR_RECEIPT_SUPPLIED"}.into();Ok(out)
}
pub fn verify_paths(index:&std::path::Path,sig:&std::path::Path,expected:&str,previous:Option<&std::path::Path>)->Result<Value>{
 fn bounded(p:&std::path::Path,max:usize)->Result<Vec<u8>>{let mut b=Vec::new();std::fs::File::open(p)?.take((max+1) as u64).read_to_end(&mut b)?;if b.is_empty()||b.len()>max{return Err("File size out of bounds".into())}Ok(b)}
 let i=bounded(index,MAX_INDEX)?;let s=bounded(sig,8192)?;let prior=match previous{Some(p)=>Some(serde_json::from_slice::<Value>(&bounded(p,8192)?)?),None=>None};verify_signed(&i,&s,expected,prior.as_ref())
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn core_signed_index_cross_runtime_and_rollback(){
  let b=include_bytes!("../../ARK-Core-P0/fixtures/ARK-Core-Civil-Demo.arkcoreindex");
  let s=include_bytes!("../../ARK-Core-P0/fixtures/ARK-Core-Civil-Demo-test.arkcoreindexsig");
  let fp=include_str!("../../ARK-Core-P0/fixtures/TEST-CORE-FINGERPRINT.txt").trim();
  let v=verify_signed(b,s,fp,None).unwrap();assert_eq!(v["catalog_authentication"],"SIGNATURE_MATCHES_EXPECTED_FINGERPRINT");assert_eq!(v["archive_imported"],false);assert_eq!(v["content_trust"],"UNVERIFIED_CONTENT");
  let r=v["signature_receipt"].clone();assert!(verify_signed(b,s,fp,Some(&r)).is_ok());let mut newer=r.clone();newer["revision"]=(r["revision"].as_u64().unwrap()+1).into();assert!(verify_signed(b,s,fp,Some(&newer)).is_err());
  let mut conflict=r.clone();conflict["index_sha256"]="0".repeat(64).into();assert!(verify_signed(b,s,fp,Some(&conflict)).is_err());assert!(verify_signed(b,s,&"0".repeat(64),None).is_err());
  let mut altered=serde_json::from_slice::<Value>(s).unwrap();let sig=altered["signature"].as_str().unwrap();altered["signature"]=format!("{}{}",if sig.starts_with('0'){'1'}else{'0'},&sig[1..]).into();assert!(verify_signed(b,&serde_json::to_vec(&altered).unwrap(),fp,None).is_err());
 }
 #[test]fn core_index_fixture_and_invalid_claims(){
  let b=include_bytes!("../../ARK-Core-P0/fixtures/ARK-Core-Civil-Demo.arkcoreindex");
  let p=parse(b).unwrap();assert_eq!(p["entries"].as_array().unwrap().len(),1);assert_eq!(p["archive_imported"],false);assert_eq!(p["content_trust"],"UNVERIFIED_CONTENT");
  let mut changed=serde_json::from_slice::<Value>(b).unwrap();changed["payload"]["entries"][0]["content_trust"]="VERIFIED_CONTENT".into();changed["sha256"]=sha(&serde_json::to_vec(&changed["payload"]).unwrap()).into();assert!(parse(&serde_json::to_vec(&changed).unwrap()).is_err());
  let mut tampered=b.to_vec();tampered[7]^=1;assert!(parse(&tampered).is_err());assert!(parse(&vec![0;MAX_INDEX+1]).is_err());
 }
}