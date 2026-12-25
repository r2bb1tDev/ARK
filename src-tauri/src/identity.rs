
use ring::{rand::SystemRandom,signature::{self,Ed25519KeyPair,KeyPair}};
use serde_json::{Value,json};
use sha2::{Digest,Sha256};
use std::{fs::File,io::{Read,Write},path::Path};
use tempfile::NamedTempFile;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const LIMIT:u64=128*1024*1024;
fn hex(b:&[u8])->String{b.iter().map(|x|format!("{x:02x}")).collect()}
fn decode(s:&str,n:usize)->Result<Vec<u8>>{if s.len()!=n*2||!s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')){return Err("Invalid hex encoding".into());}let mut out=Vec::with_capacity(n);for i in(0..s.len()).step_by(2){out.push(u8::from_str_radix(&s[i..i+2],16)?);}Ok(out)}
pub fn fingerprint(public:&[u8])->String{hex(&Sha256::digest(public))} pub fn fingerprint_hex(public:&str)->Result<String>{Ok(fingerprint(&decode(public,32)?))}
fn load_with_protection(key_path:&Path)->Result<(Ed25519KeyPair,&'static str)>{
 let mut stored=zeroize::Zeroizing::new(Vec::new());File::open(key_path)?.take((crate::key_storage::MAX_STORED+1) as u64).read_to_end(&mut stored)?;
 let(raw,protection)=crate::key_storage::unseal(&stored)?;let key=Ed25519KeyPair::from_pkcs8(&raw).map_err(|_|"Invalid local identity key")?;Ok((key,protection))
}
fn load_key(key_path:&Path)->Result<Ed25519KeyPair>{Ok(load_with_protection(key_path)?.0)}
pub fn status(key_path:&Path)->Result<Value>{if !key_path.exists(){return Ok(json!({"exists":false}));}let (key,protection)=load_with_protection(key_path)?;Ok(json!({"exists":true,"fingerprint":fingerprint(key.public_key().as_ref()),"public_key":hex(key.public_key().as_ref()),"protection":protection}))}
pub fn create(key_path:&Path)->Result<Value>{
 if key_path.exists(){return Err("Local identity already exists".into());}
 let parent=key_path.parent().ok_or("Invalid identity location")?;std::fs::create_dir_all(parent)?;
 let bytes=Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).map_err(|_|"Operating system random generator unavailable")?;
 let sealed=crate::key_storage::seal(bytes.as_ref())?;let mut tmp=NamedTempFile::new_in(parent)?;tmp.write_all(&sealed)?;tmp.as_file().sync_all()?;tmp.persist_noclobber(key_path)?;status(key_path)
}
fn package_digest(path:&Path)->Result<(String,u64)>{
 let f=File::open(path)?;if f.metadata()?.len()>LIMIT{return Err("Package exceeds signing pilot limit".into());}
 let mut reader=f.take(LIMIT+1);let mut sha=Sha256::new();let mut buf=[0u8;65536];let mut bytes=0u64;loop{let n=reader.read(&mut buf)?;if n==0{break}bytes+=n as u64;if bytes>LIMIT{return Err("Package exceeds signing pilot limit".into());}sha.update(&buf[..n]);}
 Ok((hex(&sha.finalize()),bytes))
}
fn package_kind(path:&Path)->Result<String>{let k=path.extension().and_then(|x|x.to_str()).unwrap_or_default().to_ascii_lowercase();if !matches!(k.as_str(),"arkdelta"|"arkbits"|"arkindex"|"arkchunks"|"arkobject"|"arkpack"|"arkcapsule"){return Err("Select an ARK exchange package, not a private backup".into());}Ok(k)}
fn statement(kind:&str,digest:&str,bytes:u64,public:&str)->Vec<u8>{format!("ARK-SIG-1\n{kind}\n{digest}\n{bytes}\n{public}\n").into_bytes()}
pub fn sign(key_path:&Path,package:&Path,target:&Path)->Result<Value>{
 if target.exists(){return Err("Signature file already exists".into());}
 let kind=package_kind(package)?;let(digest,bytes)=package_digest(package)?;let key=load_key(key_path)?;let public=hex(key.public_key().as_ref());
 let sig=hex(key.sign(&statement(&kind,&digest,bytes,&public)).as_ref());
 let result=json!({"schema":"ARK-SIG-1","kind":kind,"sha256":digest,"bytes":bytes,"public_key":public,"signature":sig});
 let mut tmp=NamedTempFile::new_in(target.parent().ok_or("Invalid signature destination")?)?;tmp.write_all(&serde_json::to_vec_pretty(&result)?)?;tmp.as_file().sync_all()?;tmp.persist_noclobber(target)?;
 Ok(json!({"fingerprint":fingerprint(key.public_key().as_ref()),"sha256":digest,"bytes":bytes,"kind":kind}))
}
pub fn verify(package:&Path,sig_path:&Path)->Result<Value>{
 let mut raw=Vec::new();File::open(sig_path)?.take(8193).read_to_end(&mut raw)?;if raw.len()>8192{return Err("Invalid signature file size".into());}
 #[derive(serde::Deserialize)] #[serde(deny_unknown_fields)]
 struct SignatureEnvelope{schema:String,kind:String,sha256:String,bytes:u64,public_key:String,signature:String}
 let v:SignatureEnvelope=serde_json::from_slice(&raw)?;if v.schema!="ARK-SIG-1"{return Err("Unsupported signature format".into());}
 let kind=package_kind(package)?;let(digest,bytes)=package_digest(package)?;
 if v.kind!=kind||v.sha256!=digest||v.bytes!=bytes{return Err("Signature does not match these exact package bytes".into());}
 let public=v.public_key.as_str();let key=decode(public,32)?;
 let sig=decode(&v.signature,64)?;
 signature::UnparsedPublicKey::new(&signature::ED25519,&key).verify(&statement(&kind,&digest,bytes,public),&sig).map_err(|_|"Invalid Ed25519 signature")?;
 Ok(json!({"verified":true,"fingerprint":fingerprint(&key),"public_key":public,"sha256":digest,"bytes":bytes,"kind":kind}))
}
/// Static proof of possession; the card proves neither a person's identity nor liveness.
fn contact_statement(public:&str)->Vec<u8>{format!("ARK-CONTACT-1\n{public}\n").into_bytes()}
pub fn contact_create(key_path:&Path)->Result<String>{
 let key=load_key(key_path)?;let public=hex(key.public_key().as_ref());
 Ok(serde_json::to_string(&json!({"schema":"ARK-CONTACT-1","public_key":public,"signature":hex(key.sign(&contact_statement(&public)).as_ref())}))?)
}
pub fn contact_verify(text:&str)->Result<Value>{
 if text.len()>1024{return Err("Contact card exceeds size limit".into())}
 #[derive(serde::Deserialize)] #[serde(deny_unknown_fields)]
 struct Contact{schema:String,public_key:String,signature:String}
 let card:Contact=serde_json::from_str(text)?;
 if card.schema!="ARK-CONTACT-1"{return Err("Unsupported contact card".into())}
 let key=decode(&card.public_key,32)?;let sig=decode(&card.signature,64)?;
 signature::UnparsedPublicKey::new(&signature::ED25519,&key).verify(&contact_statement(&card.public_key),&sig).map_err(|_|"Invalid contact signature")?;
 Ok(json!({"verified":true,"fingerprint":fingerprint(&key),"public_key":card.public_key,"card_sha256":hex(&Sha256::digest(text.as_bytes())),"network_used":false,"trust_established":false}))
}
#[cfg(test)]mod tests{
 #[test]fn contact_card_strict_and_separate_from_package_signatures(){
  let d=tempfile::tempdir().unwrap();let key=d.path().join("a.pk8");let b=d.path().join("b.pk8");
  let a_status=super::create(&key).unwrap();let b_status=super::create(&b).unwrap();
  assert!(super::contact_verify(include_str!("../../tools/contact-card-test.json")).unwrap()["verified"]==true);let text=super::contact_create(&key).unwrap();let verified=super::contact_verify(&text).unwrap();
  assert_eq!(verified["fingerprint"],a_status["fingerprint"]);assert_eq!(verified["network_used"],false);assert_eq!(verified["trust_established"],false);
  let mut v:serde_json::Value=serde_json::from_str(&text).unwrap();assert_eq!(v.as_object().unwrap().len(),3);
  v["public_key"]=b_status["public_key"].clone();assert!(super::contact_verify(&v.to_string()).is_err());
  let mut v:serde_json::Value=serde_json::from_str(&text).unwrap();v["extra"]=true.into();assert!(super::contact_verify(&v.to_string()).is_err());
  assert!(super::contact_verify(&"x".repeat(1025)).is_err());
  let data=d.path().join("demo.arkdelta");std::fs::write(&data,b"educational").unwrap();let sig=d.path().join("demo.arksig");super::sign(&key,&data,&sig).unwrap();let s:serde_json::Value=serde_json::from_slice(&std::fs::read(sig).unwrap()).unwrap();let wrong=serde_json::json!({"schema":"ARK-CONTACT-1","public_key":s["public_key"],"signature":s["signature"]});assert!(super::contact_verify(&wrong.to_string()).is_err());
  let mut receiver=crate::vault::Vault::open(&d.path().join("receiver.db")).unwrap();let fp=verified["fingerprint"].as_str().unwrap();
  assert_eq!(receiver.peer_key_status(fp).unwrap(),"unknown");assert!(receiver.pin_peer(&verified,"wrong","lab").is_err());
  receiver.pin_peer(&verified,fp,"Civil lab").unwrap();assert_eq!(receiver.peer_key_status(fp).unwrap(),"pinned");
  receiver.revoke_peer(fp).unwrap();assert!(receiver.pin_peer(&verified,fp,"lab").is_err());
 }
 use super::*;

 #[cfg(windows)] #[test] fn new_identity_protected_legacy_not_rewritten(){
  let d=tempfile::tempdir().unwrap();let key=d.path().join("new.pk8");
  let status=create(&key).unwrap();assert_eq!(status["protection"],"windows-dpapi-user");let stored=std::fs::read(&key).unwrap();assert!(stored.starts_with(b"ARK-DPAPI-1\0"));assert_eq!(super::status(&key).unwrap()["fingerprint"],status["fingerprint"]);
  let legacy=d.path().join("legacy.pk8");let old=Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();std::fs::write(&legacy,old.as_ref()).unwrap();
  let before=std::fs::read(&legacy).unwrap();let s=super::status(&legacy).unwrap();assert_eq!(s["protection"],"legacy-plaintext");
  assert_eq!(std::fs::read(&legacy).unwrap(),before);
  let data=d.path().join("data.arkdelta");std::fs::write(&data,b"educational test").unwrap();let sig=d.path().join("data.arksig");sign(&legacy,&data,&sig).unwrap();assert_eq!(verify(&data,&sig).unwrap()["fingerprint"],s["fingerprint"]);
 }

 #[test]fn identity_signature_tamper_and_unknown_key(){
  let d=tempfile::tempdir().unwrap();let p=d.path();let k=p.join("node-a.pk8");let other=p.join("node-b.pk8");
  assert_eq!(status(&k).unwrap()["exists"],false);let a=create(&k).unwrap();let b=create(&other).unwrap();assert_ne!(a["fingerprint"],b["fingerprint"]);assert!(create(&k).is_err());
  let data=p.join("update.arkdelta");std::fs::write(&data,b"educational archive fixture").unwrap();let sg=p.join("update.arksig");let signed=sign(&k,&data,&sg).unwrap();
  let v=verify(&data,&sg).unwrap();assert_eq!(v["fingerprint"],a["fingerprint"]);assert_eq!(v["sha256"],signed["sha256"]);assert!(sign(&k,&data,&sg).is_err());
  let mut fake:Value=serde_json::from_slice(&std::fs::read(&sg).unwrap()).unwrap();fake["public_key"]=b["public_key"].clone();let bad=p.join("forged.arksig");std::fs::write(&bad,serde_json::to_vec(&fake).unwrap()).unwrap();assert!(verify(&data,&bad).is_err());
  std::fs::write(&data,b"changed archive fixture").unwrap();assert!(verify(&data,&sg).is_err());
  let backup=p.join("private.arkbackup");std::fs::write(&backup,b"private").unwrap();assert!(sign(&k,&backup,&p.join("private.arksig")).is_err());
 }
}
