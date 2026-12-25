
use crate::{identity,vault::Vault};
use ring::rand::{SecureRandom,SystemRandom};
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::{fs,io::{Read,Write},net::{TcpListener,TcpStream,SocketAddr},path::Path,process::{Child,Command,Stdio},time::{Duration,Instant}};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const MAX_PACKAGE:usize=128*1024*1024;
const MAX_INDEX:usize=4*1024*1024;
fn hex(b:&[u8])->String{b.iter().map(|x|format!("{x:02x}")).collect()}
fn frame<W:Write>(w:&mut W,b:&[u8],limit:usize)->Result<usize>{if b.len()>limit||b.len()>u32::MAX as usize{return Err("Frame exceeds limit".into());}w.write_all(&(b.len() as u32).to_be_bytes())?;w.write_all(b)?;w.flush()?;Ok(4+b.len())}
fn receive<R:Read>(r:&mut R,limit:usize)->Result<Vec<u8>>{let mut h=[0u8;4];r.read_exact(&mut h)?;let n=u32::from_be_bytes(h) as usize;if n>limit{return Err("Received frame exceeds limit".into());}let mut b=vec![0u8;n];r.read_exact(&mut b)?;Ok(b)}
fn configure(s:&TcpStream)->Result<()>{s.set_nonblocking(false)?;s.set_read_timeout(Some(Duration::from_secs(60)))?;s.set_write_timeout(Some(Duration::from_secs(60)))?;Ok(())}
pub(crate) fn base_fixture()->Vec<u8>{let mut x=0x70b33aa5u32;let mut data=vec![0u8;6*1024*1024];for b in &mut data{x^=x<<13;x^=x>>17;x^=x<<5;*b=x as u8;}data}
pub(crate) fn revision_fixture()->Vec<u8>{let mut b=base_fixture();b.extend_from_slice(b"new revision of educational archive");b}
fn sha(b:&[u8])->String{hex(&Sha256::digest(b))}
struct ChildGuard(Child);
impl Drop for ChildGuard{fn drop(&mut self){if self.0.try_wait().ok().flatten().is_none(){let _=self.0.kill();}let _=self.0.wait();}}
fn validate_root(root:&Path)->Result<()>{let root=root.canonicalize()?;let temp=std::env::temp_dir().canonicalize()?;if !root.starts_with(&temp)||!root.file_name().and_then(|n|n.to_str()).is_some_and(|s|s.starts_with("ark-node-lab-")){return Err("Only isolated node lab directory permitted".into());}Ok(())}
pub fn run()->Result<Value>{
 let start=Instant::now();let root=tempfile::Builder::new().prefix("ark-node-lab-").tempdir()?;validate_root(root.path())?;
 let local=root.path().join("sender");fs::create_dir(&local)?;
 let mut a=Vault::open(&local.join("sender.sqlite"))?;let file=local.join("revision-new.bin");let original=revision_fixture();fs::write(&file,&original)?;let entry=a.import(&file)?;
 let key=local.join("node.pk8");let id=identity::create(&key)?;let fp=id["fingerprint"].as_str().ok_or("Missing fingerprint")?;
 let mut secret=[0u8;32];SystemRandom::new().fill(&mut secret).map_err(|_|"Random generator unavailable")?;let token=hex(&secret);
 let listener=TcpListener::bind("127.0.0.1:0")?;let port=listener.local_addr()?.port();listener.set_nonblocking(true)?;
 let child_log=FileLog::open(root.path().join("child.log").as_path())?;
 let mut cmd=Command::new(std::env::current_exe()?);cmd.arg("--node-lab-child").arg(root.path()).arg(port.to_string()).arg(&token).arg(fp).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::from(child_log));
 #[cfg(windows)] {use std::os::windows::process::CommandExt;cmd.creation_flags(0x08000000);}
 let mut child=ChildGuard(cmd.spawn()?);let child_pid=child.0.id();let deadline=Instant::now()+Duration::from_secs(60);
 let mut stream=loop{match listener.accept(){Ok((s,addr))=>{if !addr.ip().is_loopback(){return Err("Non-loopback connection refused".into());}break s},Err(e) if e.kind()==std::io::ErrorKind::WouldBlock=>{if child.0.try_wait()?.is_some(){return Err("Receiver child exited before connecting".into());}if Instant::now()>deadline{return Err("Receiver connection timed out".into());}std::thread::sleep(Duration::from_millis(20));},Err(e)=>return Err(e.into())}};
 configure(&stream)?;let handshake=receive(&mut stream,64)?;if handshake!=token.as_bytes(){return Err("Invalid isolated lab token".into());}
 let inventory=receive(&mut stream,MAX_INDEX)?;let index=local.join("receiver.arkchunks");fs::write(&index,&inventory)?;let index=Vault::sync_read(&index,"ARK-CHUNKS-1")?;
 let package=local.join("update.arkbits");let sent=a.chunk_export_delta(&index,&[entry.id],&package)?;let sig=local.join("update.arksig");identity::sign(&key,&package,&sig)?;
 let pb=fs::read(&package)?;let sb=fs::read(&sig)?;let mut wire=4+handshake.len()+4+inventory.len();wire+=frame(&mut stream,&pb,MAX_PACKAGE)?;wire+=frame(&mut stream,&sb,8192)?;
 let proof=receive(&mut stream,16384)?;wire+=4+proof.len();let result:Value=serde_json::from_slice(&proof)?;
 if result["status"]!="PASS"||result["pid"]!=child_pid||result["restored_sha256"]!=entry.hash||result["bytes"]!=entry.size||result["audit_count"]!=1{return Err("Independent receiver did not verify expected result".into());}
 let stop=Instant::now()+Duration::from_secs(10);loop{if let Some(status)=child.0.try_wait()?{if !status.success(){return Err("Receiver exited with error".into());}break;}if Instant::now()>stop{return Err("Receiver exit timed out".into());}std::thread::sleep(Duration::from_millis(20));}
 Ok(json!({"status":"PASS","transport":"TCP loopback only","sender_pid":std::process::id(),"receiver_pid":child_pid,"logical_bytes":entry.size,"package_bytes":pb.len(),"inventory_bytes":inventory.len(),"signature_bytes":sb.len(),"wire_frame_bytes":wire,"reused_raw_bytes":sent["reused_raw_bytes"],"sent_chunks":sent["sent_chunks"],"restored_sha256":entry.hash,"sender_fingerprint":fp,"verified_signed_import":true,"receiver_audit_count":1,"elapsed_ms":start.elapsed().as_millis() as u64,"external_network":false,"synthetic":true}))
}
struct FileLog;
impl FileLog{fn open(p:&Path)->Result<fs::File>{Ok(fs::File::create(p)?)}}
pub fn child(root:&Path,port:u16,token:&str,expected_fp:&str)->Result<()>{
 validate_root(root)?;if token.len()!=64||expected_fp.len()!=64{return Err("Invalid lab identity parameters".into());}
 let local=root.join("receiver");fs::create_dir(&local)?;let mut b=Vault::open(&local.join("receiver.sqlite"))?;
 let old=local.join("revision-old.bin");fs::write(&old,base_fixture())?;b.import(&old)?;
 let index=local.join("receiver.arkchunks");b.chunk_export_index(&index)?;let inventory=fs::read(&index)?;
 let addr=SocketAddr::from(([127,0,0,1],port));let mut stream=TcpStream::connect_timeout(&addr,Duration::from_secs(30))?;configure(&stream)?;
 frame(&mut stream,token.as_bytes(),64)?;frame(&mut stream,&inventory,MAX_INDEX)?;
 let package=local.join("update.arkbits");fs::write(&package,receive(&mut stream,MAX_PACKAGE)?)?;
 let sig=local.join("update.arksig");fs::write(&sig,receive(&mut stream,8192)?)?;
 let verified=identity::verify(&package,&sig)?;if verified["fingerprint"]!=expected_fp{return Err("Lab sender key mismatch".into());}
 b.pin_peer(&verified,expected_fp,"Independent synthetic lab sender")?;
 let preview=b.signed_preview(&package,&sig)?;b.signed_confirm(&package,&sig,&preview)?;
 let entries=b.list()?;let file=entries.iter().find(|f|f.name=="revision-new.bin").ok_or("Receiver missing revision")?;
 let output=local.join("restored.bin");b.restore(file.id,&output)?;let restored=fs::read(&output)?;
 if restored!=revision_fixture(){return Err("Receiver bytes do not match fixture".into());}
 let proof=json!({"status":"PASS","pid":std::process::id(),"restored_sha256":sha(&restored),"bytes":restored.len(),"audit_count":b.journal_list()?.len()});
 frame(&mut stream,&serde_json::to_vec(&proof)?,16384)?;Ok(())
}
#[cfg(test)]mod tests{use super::*;#[test]fn framing_bounds_and_roundtrip(){let mut data=Vec::new();assert_eq!(frame(&mut data,b"fixture",7).unwrap(),11);assert_eq!(receive(&mut data.as_slice(),7).unwrap(),b"fixture");assert!(receive(&mut data.as_slice(),6).is_err());assert!(frame(&mut Vec::new(),b"fixture",6).is_err());}}
