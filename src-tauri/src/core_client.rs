//! Strict read-only local Core transport. No DNS, proxies, redirects, listeners or archive writes.
use serde_json::Value;
use sha2::{Digest,Sha256};
use std::io::{BufReader,Read,Write};
use std::net::{Ipv4Addr,SocketAddrV4,TcpStream};
use std::time::{Duration,Instant};
use zeroize::Zeroizing;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const MAX_HEADER:usize=8192;
const MAX_PACKAGE:usize=9*1024*1024;
const MAX_SIG:usize=8192;
fn sha(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
fn hex(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
struct Timed{stream:TcpStream,deadline:Instant}
impl Read for Timed{
 fn read(&mut self,buf:&mut[u8])->std::io::Result<usize>{
  let remain=self.deadline.saturating_duration_since(Instant::now());
  if remain.is_zero(){return Err(std::io::Error::new(std::io::ErrorKind::TimedOut,"Core response deadline"))}
  self.stream.set_read_timeout(Some(remain.min(Duration::from_secs(2))))?;
  self.stream.read(buf)
 }
}
fn read_body<R:Read>(mut input:R,max:usize)->Result<Vec<u8>>{
 let mut header=Vec::new();let mut b=[0u8;1];
 while !header.ends_with(b"\r\n\r\n"){
  if header.len()>=MAX_HEADER{return Err("Core response header exceeds limit".into())}
  input.read_exact(&mut b)?;header.push(b[0]);
 }
 let text=std::str::from_utf8(&header)?;if !text.is_ascii(){return Err("Non-ASCII Core response header".into())}
 let mut lines=text[..text.len()-4].split("\r\n");
 let status=lines.next().ok_or("Missing Core HTTP status")?;
 if status!="HTTP/1.1 200 OK"{return Err("Core request did not return HTTP 200".into())}
 let mut length=None;let mut ty=None;
 for line in lines{
  let(k,v)=line.split_once(':').ok_or("Malformed Core response header")?;
  if k.is_empty()||!k.bytes().all(|x|x.is_ascii_alphanumeric()||x==b'-')||v.bytes().any(|x|x<32&&x!=9||x==127){return Err("Invalid Core response header".into())}
  let v=v.trim();match k.to_ascii_lowercase().as_str(){
   "content-length"=>{if length.is_some()||v.is_empty()||!v.bytes().all(|x|x.is_ascii_digit()){return Err("Invalid/duplicate Core body length".into())}length=Some(v.parse::<usize>()?)},
   "content-type"=>{if ty.replace(v).is_some(){return Err("Duplicate Core content type".into())}},
   "transfer-encoding"|"content-encoding"|"location"=>return Err("Unsupported Core response framing or redirect".into()),
   _=>{}
  }
 }
 if ty!=Some("application/octet-stream"){return Err("Unexpected Core response content type".into())}
 let n=length.ok_or("Missing Core body length")?;
 if n==0||n>max{return Err("Core response body exceeds limit".into())}
 let mut result=vec![0u8;n];input.read_exact(&mut result)?;
 if input.read(&mut b)?!=0{return Err("Unexpected trailing Core response data".into())}
 Ok(result)
}
fn get(port:u16,token:&str,path:&str,max:usize)->Result<Vec<u8>>{
 if port==0||!hex(token){return Err("A local Core port and valid reader token are required".into())}
 if path!="/index"{
  let tail=path.strip_prefix("/capsules/").ok_or("Unsupported Core path")?;
  let(id,kind)=tail.split_once('/').ok_or("Invalid Core entry path")?;
  if !hex(id)||!matches!(kind,"package"|"signature"){return Err("Invalid Core entry path".into())}
 }
 let addr=SocketAddrV4::new(Ipv4Addr::LOCALHOST,port);
 let mut s=TcpStream::connect_timeout(&addr.into(),Duration::from_secs(2))?;
 s.set_write_timeout(Some(Duration::from_secs(2)))?;
 let request=Zeroizing::new(format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {token}\r\nConnection: close\r\nAccept: application/octet-stream\r\n\r\n"));
 s.write_all(request.as_bytes())?;s.flush()?;
 read_body(BufReader::new(Timed{stream:s,deadline:Instant::now()+Duration::from_secs(10)}),max)
}
pub fn index(port:u16,token:&str)->Result<Value>{
 let bytes=get(port,token,"/index",crate::core_index::MAX_INDEX)?;
 let mut v=crate::core_index::parse(&bytes)?;
 v["transport"]="LOCALHOST_HTTP_ONLY".into();Ok(v)
}
pub struct Download{pub directory:tempfile::TempDir,pub receipt:Value}
pub fn download(port:u16,token:&str,expected:&str,id:&str)->Result<Download>{
 if !hex(expected)||!hex(id){return Err("Exact catalogue snapshot and entry ID required".into())}
 let i=get(port,token,"/index",crate::core_index::MAX_INDEX)?;
 if sha(&i)!=expected{return Err("Core catalogue changed; preview again".into())}
 let parsed=crate::core_index::parse(&i)?;
 let entry=parsed["entries"].as_array().ok_or("Missing catalogue entries")?.iter().find(|r|r["id"]==id).ok_or("Entry not in exact catalogue")?;
 let pack=get(port,token,&format!("/capsules/{id}/package"),MAX_PACKAGE)?;
 let sig=get(port,token,&format!("/capsules/{id}/signature"),MAX_SIG)?;
 let after=get(port,token,"/index",crate::core_index::MAX_INDEX)?;
 if after!=i||sha(&pack)!=id||entry["bytes"]!=pack.len() as u64||entry["signature_sha256"]!=sha(&sig){return Err("Core snapshot or exact package bytes changed".into())}
 let dir=tempfile::tempdir()?;
 let p=dir.path().join("package.arkcapsule");let s=dir.path().join("package.arksig");
 std::fs::write(&p,&pack)?;std::fs::write(&s,&sig)?;
 let verified=crate::identity::verify(&p,&s)?;
 if verified["fingerprint"]!=entry["signer"]{return Err("Core capsule signer mismatch".into())}
 let r:Value=serde_json::from_slice(&crate::vault::Vault::capsule_recovery_receipt(&p)?)?;
 if r["capsule_manifest_sha256"]!=entry["manifest_sha256"]||r["object_sha256"]!=entry["object_sha256"]||r["model_sha256"]!=entry["model_sha256"]{return Err("Core capsule manifest/object/model mismatch".into())}
 Ok(Download{directory:dir,receipt:serde_json::json!({"schema":"ARK-CORE-LOCAL-DOWNLOAD-1","transport":"LOCALHOST_HTTP_ONLY","catalogue_authentication":"NOT_ESTABLISHED","index_file_sha256":expected,"package_sha256":id,"signature_sha256":sha(&sig),"signer_fingerprint":verified["fingerprint"],"signature_valid":true,"capsule_integrity":"VERIFIED_BYTES_ONLY","content_trust":"UNVERIFIED_CONTENT","sender_identity":"NOT_ESTABLISHED_BY_SIGNATURE_ALONE","archive_imported":false,"physical_validation":"NOT_ESTABLISHED"})})
}
#[cfg(test)]
mod tests{
 use super::*;
 fn response(bytes:&[u8])->Vec<u8>{let mut r=format!("HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\n\r\n",bytes.len()).into_bytes();r.extend_from_slice(bytes);r}
 #[test]fn core_reader_strict_response_bounds(){
  assert_eq!(read_body(response(b"abc").as_slice(),3).unwrap(),b"abc");
  assert!(read_body(response(b"abc").as_slice(),2).is_err());
  for raw in [b"HTTP/1.1 302 Found\r\nLocation: https://example.invalid\r\n\r\n".as_slice(),b"HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: 1\r\nContent-Length: 1\r\n\r\na",b"HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nTransfer-Encoding: chunked\r\nContent-Length: 1\r\n\r\na",b"HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: 1\r\n\r\naX",b"HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: 2\r\n\r\na"]{assert!(read_body(raw,10).is_err())}
 }
 #[test] fn core_reader_download_exact_fixture(){
  let idx=include_bytes!("../../ARK-Core-P0/fixtures/ARK-Core-Civil-Demo.arkcoreindex");
  let cap=include_bytes!("../../ARK-Pocket-P1/reference/ARK-Civil-Demo.arkcapsule");
  let sig=include_bytes!("../../ARK-Pocket-P1/reference/ARK-Civil-Demo-test.arksig");
  let socket=std::net::TcpListener::bind((Ipv4Addr::LOCALHOST,0)).unwrap();
  let port=socket.local_addr().unwrap().port();
  let thread=std::thread::spawn(move||{
   for bytes in [idx.as_slice(),cap.as_slice(),sig.as_slice(),idx.as_slice()]{
    let(mut stream,_)=socket.accept().unwrap();stream.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    let mut r=BufReader::new(&mut stream);let mut h=Vec::new();let mut b=[0u8;1];while !h.ends_with(b"\r\n\r\n"){r.read_exact(&mut b).unwrap();h.push(b[0]);assert!(h.len()<8192)}
    assert!(std::str::from_utf8(&h).unwrap().contains(&format!("Authorization: Bearer {}","a".repeat(64))));
    stream.write_all(&response(bytes)).unwrap();
   }
  });
  let d=download(port,&"a".repeat(64),&sha(idx),&sha(cap)).unwrap();
  thread.join().unwrap();
  assert_eq!(std::fs::read(d.directory.path().join("package.arkcapsule")).unwrap(),cap);
  assert_eq!(d.receipt["signature_valid"],true);assert_eq!(d.receipt["archive_imported"],false);
 }
}

// Receipt must have been produced by verify_signed in trusted native memory. This
// checks that the current localhost index is the exact previously authenticated bytes.
pub fn bind_verified_catalogue(preview:&mut Value,receipt:&Value)->Result<()>{
 if receipt["schema"]!="ARK-CORE-INDEX-RECEIPT-1"||receipt["signature_valid"]!=true||receipt["content_trust"]!="UNVERIFIED_CONTENT"||!receipt["signer_fingerprint"].as_str().is_some_and(hex)||receipt["index_sha256"]!=preview["index_file_sha256"]||receipt["revision"]!=preview["revision"]||receipt["catalog_sha256"]!=preview["catalog_sha256"]{return Err("Live Core catalogue does not match the verified signed snapshot".into())}
 preview["catalog_authentication"]="SIGNATURE_MATCHES_EXPECTED_FINGERPRINT".into();
 preview["signature_receipt"]=receipt.clone();
 preview["rollback_check"]="EXACT_PREVIOUSLY_VERIFIED_CATALOGUE".into();
 Ok(())
}
#[cfg(test)]
#[test] fn core_authentication_requires_exact_verified_index(){
 let idx=include_bytes!("../../ARK-Core-P0/fixtures/ARK-Core-Civil-Demo.arkcoreindex");
 let sig=include_bytes!("../../ARK-Core-P0/fixtures/ARK-Core-Civil-Demo-test.arkcoreindexsig");
 let fp=include_str!("../../ARK-Core-P0/fixtures/TEST-CORE-FINGERPRINT.txt").trim();
 let signed=crate::core_index::verify_signed(idx,sig,fp,None).unwrap();
 let mut live=crate::core_index::parse(idx).unwrap();let receipt=signed["signature_receipt"].clone();
 bind_verified_catalogue(&mut live,&receipt).unwrap();assert_eq!(live["catalog_authentication"],"SIGNATURE_MATCHES_EXPECTED_FINGERPRINT");assert_eq!(live["content_trust"],"UNVERIFIED_CONTENT");
 let mut wrong=live.clone();wrong["index_file_sha256"]="0".repeat(64).into();assert!(bind_verified_catalogue(&mut wrong,&receipt).is_err());let mut bad=receipt.clone();bad["signature_valid"]=false.into();assert!(bind_verified_catalogue(&mut live,&bad).is_err());
}
