//! Explicit, one-use peer transport. No background discovery, trust promotion, or archive writes.
use crate::{identity,vault::Vault};
use base64::{Engine as _,engine::general_purpose::STANDARD};
use ring::rand::{SecureRandom,SystemRandom};
use rustls::{ClientConfig,ClientConnection,ServerConfig,ServerConnection,StreamOwned,RootCertStore,ProtocolVersion};
use rustls::pki_types::{CertificateDer,PrivateKeyDer,PrivatePkcs8KeyDer,ServerName};
use serde::{Deserialize,Serialize};
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::{fs,io::{Read,Write},net::{IpAddr,Ipv4Addr,SocketAddr,SocketAddrV4,TcpListener,TcpStream},path::Path,sync::{Arc,atomic::{AtomicBool,Ordering}},time::{Duration,Instant,SystemTime,UNIX_EPOCH}};
use subtle::ConstantTimeEq;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const NAME:&str="ark-peer.local";
const ALPN:&[u8]=b"ark-peer/2";
const CAP_LIMIT:usize=9*1024*1024;
const DELTA_LIMIT:usize=32*1024*1024;
const SIG_LIMIT:usize=8192;
const INV_LIMIT:usize=8192;
const RECEIPT_LIMIT:usize=16384;
const TTL:u64=120;
fn sha(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
fn hex(b:&[u8])->String{b.iter().map(|x|format!("{x:02x}")).collect()}
fn digest_hex(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
fn decode_token(s:&str)->Result<[u8;32]>{if !digest_hex(s){return Err("Invalid invitation token".into())}let mut b=[0;32];for i in 0..32{b[i]=u8::from_str_radix(&s[i*2..i*2+2],16)?}Ok(b)}
fn random_token()->Result<String>{let mut b=zeroize::Zeroizing::new([0u8;32]);SystemRandom::new().fill(b.as_mut()).map_err(|_|"Random generation failed")?;Ok(hex(b.as_ref()))}
fn now()->Result<u64>{Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())}
fn private_ip(ip:Ipv4Addr)->bool{ip.is_loopback()||ip.is_private()}
fn valid_addr(s:&str)->Result<SocketAddrV4>{
 let a=s.parse::<SocketAddrV4>()?;if a.port()==0||!private_ip(*a.ip()){return Err("Invitation address must be loopback or a private IPv4 address".into())}Ok(a)
}
#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Invitation{schema:String,address:String,certificate_b64:String,certificate_sha256:String,token:String,expected_sender_fingerprint:String,expires_unix:u64}
impl Drop for Invitation{fn drop(&mut self){use zeroize::Zeroize;self.token.zeroize();}}
impl Invitation{
 pub fn parse(text:&str)->Result<Self>{if text.len()>INV_LIMIT{return Err("Invitation too large".into())}let v:Self=serde_json::from_str(text)?;v.validate()?;Ok(v)}
 fn validate(&self)->Result<()>{
  if self.schema!="ARK-PEER-TLS-2"||!digest_hex(&self.expected_sender_fingerprint)||!digest_hex(&self.certificate_sha256)||!digest_hex(&self.token){return Err("Invalid invitation".into())}
  valid_addr(&self.address)?;let n=now()?;if self.expires_unix<=n||self.expires_unix>n.saturating_add(TTL+10){return Err("Invitation expired or clock differs".into())}
  let cert=self.cert()?;if sha(cert.as_ref())!=self.certificate_sha256{return Err("Invitation certificate digest mismatch".into())}Ok(())
 }
 fn cert(&self)->Result<CertificateDer<'static>>{
  if self.certificate_b64.len()>6000{return Err("Certificate too large".into())}
  let raw=STANDARD.decode(&self.certificate_b64)?;if raw.is_empty()||raw.len()>4096{return Err("Invalid certificate size".into())}Ok(CertificateDer::from(raw))
 }
 pub fn text(&self)->Result<String>{Ok(serde_json::to_string(self)?)}
 pub fn public_address(&self)->&str{&self.address}
 pub fn sender_fingerprint(&self)->&str{&self.expected_sender_fingerprint}
 pub fn certificate_fingerprint(&self)->&str{&self.certificate_sha256}
}
fn read_bounded(p:&Path,limit:usize)->Result<Vec<u8>>{let f=fs::File::open(p)?;if !f.metadata()?.is_file()||f.metadata()?.len()>limit as u64{return Err("Invalid selected file size".into())}let mut b=Vec::new();f.take(limit as u64+1).read_to_end(&mut b)?;if b.is_empty()||b.len()>limit{return Err("Invalid selected file length".into())}Ok(b)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Kind{Capsule,Delta}
impl Kind{
 fn parse(s:&str)->Result<Self>{match s{"arkcapsule"=>Ok(Self::Capsule),"arkbits"=>Ok(Self::Delta),_=>Err("Unsupported peer package kind".into())}}
 fn name(self)->&'static str{match self{Self::Capsule=>"arkcapsule",Self::Delta=>"arkbits"}}
 fn limit(self)->usize{match self{Self::Capsule=>CAP_LIMIT,Self::Delta=>DELTA_LIMIT}}
}
#[derive(Clone)] pub struct Pair{kind:Kind,pub capsule:Vec<u8>,pub signature:Vec<u8>,pub summary:Value}
impl Pair{
 pub fn from_paths(p:&Path,s:&Path)->Result<Self>{
  let kind=Kind::parse(&p.extension().and_then(|v|v.to_str()).unwrap_or_default().to_ascii_lowercase())?;
  if !s.extension().and_then(|v|v.to_str()).is_some_and(|x|x.eq_ignore_ascii_case("arksig")){return Err("Select a detached ARK signature".into())}
  Self::from_kind(kind,read_bounded(p,kind.limit())?,read_bounded(s,SIG_LIMIT)?,None)
 }
 #[cfg(test)]fn from_bytes(capsule:Vec<u8>,signature:Vec<u8>)->Result<Self>{Self::from_kind(Kind::Capsule,capsule,signature,None)}
 fn from_kind(kind:Kind,capsule:Vec<u8>,signature:Vec<u8>,expected:Option<&str>)->Result<Self>{
  if capsule.is_empty()||capsule.len()>kind.limit()||signature.is_empty()||signature.len()>SIG_LIMIT{return Err("Pair exceeds size limit".into())}
  let dir=tempfile::tempdir()?;let p=dir.path().join(format!("exchange.{}",kind.name()));let s=dir.path().join("exchange.arksig");fs::write(&p,&capsule)?;fs::write(&s,&signature)?;
  let signer=identity::verify(&p,&s)?;let fingerprint=signer["fingerprint"].as_str().ok_or("Missing fingerprint")?;
  if expected.is_some_and(|fp|fp!=fingerprint){return Err("Unexpected sender fingerprint".into())}
  if signer["bytes"]!=capsule.len()||signer["sha256"]!=sha(&capsule){return Err("Pair digest mismatch".into())}
  let mut summary=json!({"kind":kind.name(),"package":{"file_sha256":signer["sha256"],"package_bytes":capsule.len()},"signer_fingerprint":fingerprint,"signed_exact_bytes":true,"content_trust":"UNVERIFIED_CONTENT","author_identity":"NOT_ESTABLISHED_BY_SIGNATURE_ALONE","archive_imported":false,"reconstruction":"NOT_PERFORMED"});
  match kind{
   Kind::Capsule=>{let checked=Vault::capsule_shelf_summary(&p)?;if checked["file_sha256"]!=signer["sha256"]{return Err("Capsule digest mismatch".into())}if checked["passport"]["private_included"]!=false{return Err("Private-enabled capsules are not accepted by this pilot".into())}summary["capsule"]=checked;summary["reconstruction"]=json!("CAPSULE_INTERNAL_BYTES_CHECKED");},
   Kind::Delta=>{if !capsule.starts_with(b"SQLite format 3\0"){return Err("Invalid binary delta container header".into())} // Transport verifies signature, not untrusted SQLite or reconstructed files.
    summary["reconstruction"]=json!("RECEIVER_CACHE_REQUIRED");}
  }
  Ok(Self{kind,capsule,signature,summary})
 }
 fn fingerprint(&self)->Result<&str>{self.summary["signer_fingerprint"].as_str().ok_or("Missing fingerprint".into())}
 fn receipt(&self)->Value{json!({"schema":"ARK-PEER-RECEIPT-2","kind":self.kind.name(),"status":"RECEIVED_VERIFIED_BYTES","file_sha256":sha(&self.capsule),"signature_sha256":sha(&self.signature),"bytes":self.capsule.len(),"signer_fingerprint":self.summary["signer_fingerprint"],"transport":"TLS1.3","archive_imported":false,"content_trust":"UNVERIFIED_CONTENT","reconstruction":self.summary["reconstruction"]})}
}
struct DeadlineStream{socket:TcpStream,deadline:Instant,cancel:Arc<AtomicBool>}
impl DeadlineStream{
 fn new(socket:TcpStream,deadline:Instant,cancel:Arc<AtomicBool>)->Self{Self{socket,deadline,cancel}}
 fn timeout(&self)->std::io::Result<Duration>{
  if self.cancel.load(Ordering::Acquire){return Err(std::io::Error::new(std::io::ErrorKind::ConnectionAborted,"Exchange cancelled"))}
  let left=self.deadline.checked_duration_since(Instant::now()).ok_or(std::io::Error::new(std::io::ErrorKind::TimedOut,"Exchange deadline exceeded"))?;
  if left.is_zero(){return Err(std::io::Error::new(std::io::ErrorKind::TimedOut,"Exchange deadline exceeded"))}Ok(left.min(Duration::from_secs(2)).max(Duration::from_millis(20)))
 }
}
impl Read for DeadlineStream{fn read(&mut self,b:&mut[u8])->std::io::Result<usize>{loop{self.socket.set_read_timeout(Some(self.timeout()?))?;match self.socket.read(b){Err(e) if matches!(e.kind(),std::io::ErrorKind::WouldBlock|std::io::ErrorKind::TimedOut)=>continue,x=>return x}}}}
impl Write for DeadlineStream{fn write(&mut self,b:&[u8])->std::io::Result<usize>{loop{self.socket.set_write_timeout(Some(self.timeout()?))?;match self.socket.write(b){Err(e) if matches!(e.kind(),std::io::ErrorKind::WouldBlock|std::io::ErrorKind::TimedOut)=>continue,x=>return x}}}fn flush(&mut self)->std::io::Result<()>{self.socket.flush()}}
fn frame(w:&mut impl Write,b:&[u8],limit:usize)->Result<()>{
 if b.is_empty()||b.len()>limit{return Err("Invalid frame length".into())}w.write_all(&(b.len() as u32).to_be_bytes())?;w.write_all(b)?;w.flush()?;Ok(())
}
fn receive(r:&mut impl Read,limit:usize)->Result<Vec<u8>>{
 let mut h=[0;4];r.read_exact(&mut h)?;let n=u32::from_be_bytes(h) as usize;if n==0||n>limit{return Err("Frame exceeds negotiated limit".into())}let mut b=vec![0;n];r.read_exact(&mut b)?;Ok(b)
}
fn config_provider()->Arc<rustls::crypto::CryptoProvider>{Arc::new(rustls::crypto::ring::default_provider())}
pub struct Receiver{listener:TcpListener,config:Arc<ServerConfig>,invite:Invitation,deadline:Instant}
impl Receiver{
 pub fn bind(ip:Ipv4Addr,expected_fp:&str)->Result<Self>{
  if !private_ip(ip)||!digest_hex(expected_fp){return Err("Private IPv4 and independently checked sender fingerprint required".into())}
  let key=rcgen::generate_simple_self_signed(vec![NAME.to_string()])?;
  let cert=key.cert.der().clone();let pk=PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.signing_key.serialize_der()));
  let mut config=ServerConfig::builder_with_provider(config_provider()).with_protocol_versions(&[&rustls::version::TLS13])?.with_no_client_auth().with_single_cert(vec![cert.clone()],pk)?;
  config.alpn_protocols=vec![ALPN.to_vec()];config.send_tls13_tickets=0;config.max_early_data_size=0;
  let listener=TcpListener::bind(SocketAddrV4::new(ip,0))?;listener.set_nonblocking(true)?;
  let invite=Invitation{schema:"ARK-PEER-TLS-2".into(),address:listener.local_addr()?.to_string(),certificate_b64:STANDARD.encode(cert.as_ref()),certificate_sha256:sha(cert.as_ref()),token:random_token()?,expected_sender_fingerprint:expected_fp.to_string(),expires_unix:now()?+TTL};
  Ok(Self{listener,config:Arc::new(config),invite,deadline:Instant::now()+Duration::from_secs(TTL)})
 }
 pub fn invitation(&self)->&Invitation{&self.invite}
 pub fn receive(self,cancel:Arc<AtomicBool>)->Result<Pair>{
  // One connection consumes this invitation even when rejected. No listener after this call.
  let socket=loop{
   if cancel.load(Ordering::Acquire){return Err("Exchange cancelled".into())}if Instant::now()>=self.deadline{return Err("Invitation expired".into())}
   match self.listener.accept(){Ok((s,a))=>{match a.ip(){IpAddr::V4(ip) if private_ip(ip)=>break s,_=>return Err("Non-private peer refused".into())}},Err(e) if e.kind()==std::io::ErrorKind::WouldBlock=>std::thread::sleep(Duration::from_millis(25)),Err(e)=>return Err(e.into())}
  };
  drop(self.listener);socket.set_nonblocking(false)?;
  let mut io=DeadlineStream::new(socket,self.deadline.min(Instant::now()+Duration::from_secs(35)),cancel);
  let mut c=ServerConnection::new(self.config)?;while c.is_handshaking(){c.complete_io(&mut io)?;}
  if c.protocol_version()!=Some(ProtocolVersion::TLSv1_3)||c.alpn_protocol()!=Some(ALPN){return Err("Incorrect TLS protocol".into())}
  let mut stream=StreamOwned::new(c,io);let token=zeroize::Zeroizing::new(receive(&mut stream,32)?);let expected=zeroize::Zeroizing::new(decode_token(&self.invite.token)?);
  if token.len()!=32||!bool::from(token.as_slice().ct_eq(expected.as_slice())){return Err("Invitation authentication failed".into())}
  frame(&mut stream,b"ARK-PEER-ACCEPT-2",64)?;
  let kind=Kind::parse(std::str::from_utf8(&receive(&mut stream,16)?)?)?;let pair=Pair::from_kind(kind,receive(&mut stream,kind.limit())?,receive(&mut stream,SIG_LIMIT)?,Some(&self.invite.expected_sender_fingerprint))?;
  if pair.fingerprint()?!=self.invite.expected_sender_fingerprint.as_str(){return Err("Unexpected sender fingerprint".into())}
  let r=serde_json::to_vec(&pair.receipt())?;frame(&mut stream,&r,RECEIPT_LIMIT)?;
  stream.conn.send_close_notify();let _=stream.flush();Ok(pair)
 }
}
fn connect(inv:&Invitation,cancel:Arc<AtomicBool>)->Result<StreamOwned<ClientConnection,DeadlineStream>>{
 inv.validate()?;let addr=valid_addr(&inv.address)?;let mut roots=RootCertStore::empty();roots.add(inv.cert()?)?;
 let mut cfg=ClientConfig::builder_with_provider(config_provider()).with_protocol_versions(&[&rustls::version::TLS13])?.with_root_certificates(roots).with_no_client_auth();cfg.alpn_protocols=vec![ALPN.to_vec()];cfg.resumption=rustls::client::Resumption::disabled();cfg.enable_early_data=false;
 let conn=TcpStream::connect_timeout(&SocketAddr::V4(addr),Duration::from_secs(8))?;
 let mut io=DeadlineStream::new(conn,Instant::now()+Duration::from_secs(35),cancel);let mut c=ClientConnection::new(Arc::new(cfg),ServerName::try_from(NAME.to_string())?)?;while c.is_handshaking(){c.complete_io(&mut io)?;}
 if c.protocol_version()!=Some(ProtocolVersion::TLSv1_3)||c.alpn_protocol()!=Some(ALPN){return Err("Incorrect TLS protocol".into())}
 let peer=c.peer_certificates().and_then(|v|v.first()).ok_or("Missing peer certificate")?;if sha(peer.as_ref())!=inv.certificate_sha256{return Err("Peer certificate pin mismatch".into())}
 Ok(StreamOwned::new(c,io))
}
fn authenticate(s:&mut StreamOwned<ClientConnection,DeadlineStream>,inv:&Invitation)->Result<()>{
 let token=zeroize::Zeroizing::new(decode_token(&inv.token)?);frame(s,token.as_slice(),32)?;if receive(s,64)?!=b"ARK-PEER-ACCEPT-2"{return Err("Peer did not authenticate invitation".into())}Ok(())
}
pub fn send(inv:&Invitation,pair:&Pair,cancel:Arc<AtomicBool>)->Result<Value>{
 if pair.fingerprint()?!=inv.expected_sender_fingerprint{return Err("Selected signature does not match invitation sender fingerprint".into())}
 let mut s=connect(inv,cancel)?;authenticate(&mut s,inv)?;frame(&mut s,pair.kind.name().as_bytes(),16)?;frame(&mut s,&pair.capsule,pair.kind.limit())?;frame(&mut s,&pair.signature,SIG_LIMIT)?;
 let r:Value=serde_json::from_slice(&receive(&mut s,RECEIPT_LIMIT)?)?;if r!=pair.receipt(){return Err("Peer receipt mismatch".into())}s.conn.send_close_notify();let _=s.flush();Ok(r)
}

fn validate_lab(root:&Path)->Result<()>{
 let root=root.canonicalize()?;let temp=std::env::temp_dir().canonicalize()?;
 if !root.starts_with(&temp)||!root.file_name().and_then(|n|n.to_str()).is_some_and(|s|s.starts_with("ark-peer-tls-")){return Err("Only isolated TLS lab directory allowed".into())}Ok(())
}
struct ChildGuard(std::process::Child);
impl Drop for ChildGuard{fn drop(&mut self){if self.0.try_wait().ok().flatten().is_none(){let _=self.0.kill();}let _=self.0.wait();}}
fn fixture(root:&Path,stem:&str)->Result<(Pair,String)>{
 let p=root.join(format!("{stem}.arkcapsule"));let s=root.join(format!("{stem}.arksig"));let k=root.join(format!("{stem}.pk8"));
 Vault::demo_capsule(&p)?;let id=identity::create(&k)?;identity::sign(&k,&p,&s)?;let fp=id["fingerprint"].as_str().ok_or("Missing fixture fingerprint")?.to_string();Ok((Pair::from_paths(&p,&s)?,fp))
}
fn delta_fixture(root:&Path)->Result<(Pair,String,Vault,Value)>{
 let mut receiver=Vault::open(&root.join("receiver.sqlite"))?;
 let old=root.join("revision-old.bin");fs::write(&old,crate::node_lab::base_fixture())?;receiver.import(&old)?;
 let index=root.join("receiver.arkchunks");receiver.chunk_export_index(&index)?;let index=Vault::sync_read(&index,"ARK-CHUNKS-1")?;
 let mut sender=Vault::open(&root.join("sender.sqlite"))?;let new=root.join("revision-new.bin");fs::write(&new,crate::node_lab::revision_fixture())?;let entry=sender.import(&new)?;
 let p=root.join("educational.arkbits");let s=root.join("educational.arksig");let k=root.join("educational.pk8");let stats=sender.chunk_export_delta(&index,&[entry.id],&p)?;
 let id=identity::create(&k)?;identity::sign(&k,&p,&s)?;let fp=id["fingerprint"].as_str().ok_or("Missing fixture fingerprint")?.to_owned();
 Ok((Pair::from_paths(&p,&s)?,fp,receiver,json!({"logical_bytes":entry.size,"sha256":entry.hash,"stats":stats})))
}
fn exercise_process(root:&Path,fixture:&Pair,fp:&str)->Result<(Pair,u32)>{
 use std::process::{Command,Stdio};
 validate_lab(root)?;let receiver=Receiver::bind(Ipv4Addr::LOCALHOST,fp)?;
 fs::write(root.join("invite.json"),receiver.invitation().text()?)?;
 let mut cmd=Command::new(std::env::current_exe()?);cmd.arg("--peer-tls-child").arg(root).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::from(fs::File::create(root.join("child.log"))?));
 #[cfg(windows)] {use std::os::windows::process::CommandExt;cmd.creation_flags(0x08000000);}
 let mut child=ChildGuard(cmd.spawn()?);let child_pid=child.0.id();
 let received=receiver.receive(Arc::new(AtomicBool::new(false)))?;
 if received.kind!=fixture.kind||received.capsule!=fixture.capsule||received.signature!=fixture.signature{return Err("Receiver did not recover exact fixture bytes".into())}
 let until=Instant::now()+Duration::from_secs(10);loop{if let Some(s)=child.0.try_wait()?{if !s.success(){return Err("TLS child failed".into())}break}if Instant::now()>until{return Err("TLS child exit timeout".into())}std::thread::sleep(Duration::from_millis(25))}
 let proof:Value=serde_json::from_slice(&read_bounded(&root.join("sender-receipt.json"),RECEIPT_LIMIT)?)?;if proof["pid"]!=child_pid||proof["receipt"]!=received.receipt(){return Err("Independent sender receipt differs".into())}
 Ok((received,child_pid))
}
pub fn self_check()->Result<Value>{
 let root=tempfile::Builder::new().prefix("ark-peer-tls-").tempdir()?;validate_lab(root.path())?;let (fixture,fp)=fixture(root.path(),"educational")?;
 let (received,child_pid)=exercise_process(root.path(),&fixture,&fp)?;
 let delta_root=tempfile::Builder::new().prefix("ark-peer-tls-").tempdir()?;let (delta,delta_fp,mut vault,stats)=delta_fixture(delta_root.path())?;
 let baseline=vault.list()?.len();let (incoming,delta_pid)=exercise_process(delta_root.path(),&delta,&delta_fp)?;
 if incoming.receipt()["reconstruction"]!="RECEIVER_CACHE_REQUIRED"||incoming.receipt()["archive_imported"]!=false||vault.list()?.len()!=baseline{return Err("Delta transport unexpectedly imported data".into())}
 let saved=std::path::PathBuf::from(save_received(&incoming,delta_root.path())?);let binary=saved.join("received.arkbits");let sig=saved.join("received.arksig");
 let verified=identity::verify(&binary,&sig)?;vault.pin_peer(&verified,&delta_fp,"Isolated TLS demo sender")?;
 let preview=vault.signed_preview(&binary,&sig)?;if vault.list()?.len()!=baseline{return Err("Preview changed receiver archive".into())}vault.signed_confirm(&binary,&sig,&preview)?;
 let entries=vault.list()?;let e=entries.iter().find(|f|f.name=="revision-new.bin").ok_or("Receiver missing revision")?;
 let out=delta_root.path().join("restored.bin");vault.restore(e.id,&out)?;let restored=fs::read(&out)?;
 if restored!=crate::node_lab::revision_fixture()||sha(&restored)!=stats["sha256"]{return Err("Exact signed delta restoration failed".into())}
 Ok(json!({"status":"PASS","transport":"TLS1.3","network":"TCP loopback only","receiver_pid":std::process::id(),"sender_pid":child_pid,"exact_capsule_sha256":sha(&received.capsule),"exact_signature_sha256":sha(&received.signature),"bytes":received.capsule.len(),"verified_sender_fingerprint":fp,"archive_imported":false,"synthetic":true,"external_network":false,"delta":{"sender_pid":delta_pid,"package_bytes":incoming.capsule.len(),"signature_bytes":incoming.signature.len(),"logical_bytes":restored.len(),"restored_sha256":sha(&restored),"reused_raw_bytes":stats["stats"]["reused_raw_bytes"],"transport_auto_import":false,"explicit_signed_import":true,"receiver_audit_count":vault.journal_list()?.len()}}))
}
pub fn child(root:&Path)->Result<()>{
 validate_lab(root)?;let text=String::from_utf8(read_bounded(&root.join("invite.json"),INV_LIMIT)?)?;let inv=Invitation::parse(&text)?;
 if !valid_addr(inv.public_address())?.ip().is_loopback(){return Err("Lab only accepts loopback".into())}
 let capsule=root.join("educational.arkcapsule");let delta=root.join("educational.arkbits");let selected=match (capsule.is_file(),delta.is_file()){(true,false)=>capsule,(false,true)=>delta,_=>return Err("Exactly one fixture is required".into())};let pair=Pair::from_paths(&selected,&root.join("educational.arksig"))?;
 let receipt=send(&inv,&pair,Arc::new(AtomicBool::new(false)))?;
 let proof=json!({"pid":std::process::id(),"receipt":receipt});let mut out=fs::OpenOptions::new().write(true).create_new(true).open(root.join("sender-receipt.json"))?;out.write_all(&serde_json::to_vec(&proof)?)?;out.sync_all()?;Ok(())
}
#[cfg(test)]mod tests{
 use super::*;
 fn cancel()->Arc<AtomicBool>{Arc::new(AtomicBool::new(false))}
 #[test]fn wrong_kind_and_tampered_delta_refused(){let root=tempfile::tempdir().unwrap();let(p,fp,_,_)=delta_fixture(root.path()).unwrap();assert_eq!(p.kind,Kind::Delta);assert!(Pair::from_kind(Kind::Capsule,p.capsule.clone(),p.signature.clone(),None).is_err());assert!(Pair::from_kind(Kind::Delta,p.capsule.clone(),p.signature.clone(),Some(&"0".repeat(64))).is_err());let mut broken=p.capsule.clone();let i=broken.len()-1;broken[i]^=1;assert!(Pair::from_kind(Kind::Delta,broken,p.signature.clone(),Some(&fp)).is_err());} #[test]fn invitation_bounds_and_cancel(){let root=tempfile::tempdir().unwrap();let (_,fp)=fixture(root.path(),"one").unwrap();let r=Receiver::bind(Ipv4Addr::LOCALHOST,&fp).unwrap();let mut i=r.invitation().clone();
 assert!(Invitation::parse(&i.text().unwrap()).is_ok());i.address="8.8.8.8:3333".into();assert!(Invitation::parse(&i.text().unwrap()).is_err());i.address="0.0.0.0:3333".into();assert!(i.validate().is_err());i.address="127.0.0.1:3333".into();i.expires_unix=0;assert!(i.validate().is_err());
 assert!(Invitation::parse(&"x".repeat(INV_LIMIT+1)).is_err());assert!(r.receive(Arc::new(AtomicBool::new(true))).is_err());}
 #[test]fn tls_loopback_pair_and_no_reuse(){let root=tempfile::tempdir().unwrap();let(p,fp)=fixture(root.path(),"one").unwrap();let r=Receiver::bind(Ipv4Addr::LOCALHOST,&fp).unwrap();let inv=Invitation::parse(&r.invitation().text().unwrap()).unwrap();let addr=valid_addr(inv.public_address()).unwrap();let h=std::thread::spawn(move||r.receive(cancel()).unwrap());let proof=send(&inv,&p,cancel()).unwrap();let got=h.join().unwrap();assert_eq!(p.capsule,got.capsule);assert_eq!(p.signature,got.signature);assert_eq!(proof,got.receipt());assert_eq!(proof["archive_imported"],false);assert!(TcpStream::connect_timeout(&SocketAddr::V4(addr),Duration::from_millis(200)).is_err());}
 #[test]fn tls_wrong_token_rejected(){let root=tempfile::tempdir().unwrap();let(p,fp)=fixture(root.path(),"one").unwrap();let r=Receiver::bind(Ipv4Addr::LOCALHOST,&fp).unwrap();let mut inv=r.invitation().clone();inv.token=random_token().unwrap();let h=std::thread::spawn(move||r.receive(cancel()));assert!(send(&inv,&p,cancel()).is_err());assert!(h.join().unwrap().is_err());}
 #[test]fn tls_wrong_certificate_rejected(){let root=tempfile::tempdir().unwrap();let(p,fp)=fixture(root.path(),"one").unwrap();let r=Receiver::bind(Ipv4Addr::LOCALHOST,&fp).unwrap();let other=Receiver::bind(Ipv4Addr::LOCALHOST,&fp).unwrap();let mut inv=other.invitation().clone();inv.address=r.invitation().address.clone();let h=std::thread::spawn(move||r.receive(cancel()));assert!(send(&inv,&p,cancel()).is_err());assert!(h.join().unwrap().is_err());}
 #[test]fn receiver_checks_sender_and_exact_bytes(){let root=tempfile::tempdir().unwrap();let(p,fp)=fixture(root.path(),"one").unwrap();let(other,_)=fixture(root.path(),"two").unwrap();let r=Receiver::bind(Ipv4Addr::LOCALHOST,&fp).unwrap();let inv=r.invitation().clone();let h=std::thread::spawn(move||r.receive(cancel()));
 // Hostile synthetic peer bypasses sender-side validation; receiver must refuse its signature.
 let mut stream=connect(&inv,cancel()).unwrap();authenticate(&mut stream,&inv).unwrap();frame(&mut stream,b"arkcapsule",16).unwrap();frame(&mut stream,&other.capsule,CAP_LIMIT).unwrap();frame(&mut stream,&other.signature,SIG_LIMIT).unwrap();assert!(receive(&mut stream,RECEIPT_LIMIT).is_err());assert!(h.join().unwrap().is_err());
 let mut broken=p.capsule.clone();let i=broken.len()-1;broken[i]^=1;assert!(Pair::from_bytes(broken,p.signature.clone()).is_err());let mut sig=p.signature.clone();sig[0]^=1;assert!(Pair::from_bytes(p.capsule,sig).is_err());}
}

#[derive(Default)] pub struct PeerBook(Arc<std::sync::Mutex<PeerState>>);
#[derive(Default)] struct PeerState{next:u64,inbound:Option<Inbound>,outbound:Option<Outbound>}
struct Inbound{id:u64,status:String,error:String,invite:Option<String>,cancel:Arc<AtomicBool>,result:Option<Pair>}
struct Outbound{id:u64,pair:Pair,status:String,error:String,receipt:Option<Value>,cancel:Option<Arc<AtomicBool>>}
impl Drop for PeerBook{fn drop(&mut self){if let Ok(mut b)=self.0.lock(){if let Some(i)=b.inbound.as_ref(){i.cancel.store(true,Ordering::Release)}if let Some(c)=b.outbound.as_ref().and_then(|o|o.cancel.as_ref()){c.store(true,Ordering::Release)}b.inbound=None;b.outbound=None;}}}
fn state_json(b:&PeerState)->Value{
 let i=b.inbound.as_ref().map(|x|json!({"id":x.id,"status":x.status,"error":x.error,"invitation":x.invite,"received":x.result.as_ref().map(|p|&p.summary),"receipt":x.result.as_ref().map(Pair::receipt)}));
 let o=b.outbound.as_ref().map(|x|json!({"id":x.id,"status":x.status,"error":x.error,"selected":x.pair.summary,"receipt":x.receipt}));
 json!({"inbound":i,"outbound":o,"archive_imported":false})
}
fn start_receiver(book:&PeerBook,ip:Ipv4Addr,expected:&str)->Result<Value>{
 let mut b=book.0.lock().map_err(|_|"Peer state unavailable")?;
 if b.inbound.is_some(){return Err("Clear the previous receive session first".into())}
 let receiver=Receiver::bind(ip,expected)?;let invite=receiver.invitation().text()?;
 b.next=b.next.saturating_add(1);let id=b.next;let cancel=Arc::new(AtomicBool::new(false));
 b.inbound=Some(Inbound{id,status:"WAITING".into(),error:String::new(),invite:Some(invite),cancel:cancel.clone(),result:None});
 let data=book.0.clone();let result=state_json(&b);drop(b);
 std::thread::spawn(move||{
  let r=receiver.receive(cancel.clone());
  if let Ok(mut shared)=data.lock(){if let Some(i)=shared.inbound.as_mut().filter(|x|x.id==id){
   i.invite=None;
   if cancel.load(Ordering::Acquire){i.status="CANCELLED".into();i.result=None;}else{match r{Ok(pair)=>{i.status="RECEIVED".into();i.result=Some(pair)},Err(e)=>{i.status="FAILED".into();i.error=e.to_string();}}}
  }}
 });
 Ok(result)
}
fn stage_sender(book:&PeerBook,pair:Pair)->Result<Value>{
 let mut b=book.0.lock().map_err(|_|"Peer state unavailable")?;
 if b.outbound.as_ref().is_some_and(|o|o.status=="SENDING"||o.status=="CANCELLING"){return Err("Sender is busy".into())}
 b.next=b.next.saturating_add(1);let id=b.next;b.outbound=Some(Outbound{id,pair,status:"SELECTED".into(),error:String::new(),receipt:None,cancel:None});Ok(state_json(&b))
}
fn run_send(book:&PeerBook,text:&str,expected_id:u64,expected_sha:&str)->Result<Value>{
 let invite=Invitation::parse(text)?;let (pair,cancel,id)={
  let mut b=book.0.lock().map_err(|_|"Peer state unavailable")?;
  let o=b.outbound.as_mut().ok_or("Select a signed package first")?;
  if o.id!=expected_id||o.pair.summary["package"]["file_sha256"]!=expected_sha||o.status=="SENDING"||o.status=="CANCELLING"{return Err("Selected pair changed or sender busy".into())}
  if o.pair.fingerprint()?!=invite.sender_fingerprint(){return Err("Invitation requests a different sender key".into())}
  let c=Arc::new(AtomicBool::new(false));o.cancel=Some(c.clone());o.status="SENDING".into();o.error.clear();o.receipt=None;(o.pair.clone(),c,o.id)
 };
 let result=send(&invite,&pair,cancel.clone());
 let mut b=book.0.lock().map_err(|_|"Peer state unavailable")?;let o=b.outbound.as_mut().filter(|x|x.id==id).ok_or("Send session changed")?;o.cancel=None;
 match result{Ok(r)=>{o.status="SENT".into();o.receipt=Some(r)},Err(e)=>{o.status=if cancel.load(Ordering::Acquire){"CANCELLED".into()}else{"FAILED".into()};o.error=e.to_string();}}
 Ok(state_json(&b))
}
fn save_received(pair:&Pair,parent:&Path)->Result<String>{
 if !parent.metadata()?.is_dir(){return Err("Select an existing folder".into())}
 let dir=tempfile::Builder::new().prefix("ARK-Peer-Received-").tempdir_in(parent)?;
 let capsule=dir.path().join(format!("received.{}",pair.kind.name()));let signature=dir.path().join("received.arksig");let receipt=dir.path().join("receipt.json");
 crate::holostation::save_exact(&capsule,&pair.capsule).map_err(|e|e.to_string())?;
 crate::holostation::save_exact(&signature,&pair.signature).map_err(|e|e.to_string())?;
 crate::holostation::save_exact(&receipt,&serde_json::to_vec_pretty(&pair.receipt())?).map_err(|e|e.to_string())?;
 let verified=Pair::from_paths(&capsule,&signature)?;if verified.receipt()!=pair.receipt(){return Err("Saved pair failed exact verification".into())}
 Ok(dir.keep().display().to_string())
}
use tauri::{AppHandle,Manager,WebviewWindow};
use tauri_plugin_dialog::DialogExt;
fn main_control(w:&WebviewWindow)->std::result::Result<(),String>{if w.label()!="main"{return Err("Only the main control window may exchange packages".into())}Ok(())}
#[tauri::command]pub fn peer_exchange_status(app:AppHandle,window:WebviewWindow)->std::result::Result<Value,String>{main_control(&window)?;let s=app.state::<PeerBook>();let b=s.0.lock().map_err(|_|"Peer state unavailable")?;Ok(state_json(&b))}
#[tauri::command]pub async fn peer_exchange_receive(app:AppHandle,window:WebviewWindow,bind_ip:String,expected_fingerprint:String)->std::result::Result<Value,String>{
 main_control(&window)?;let ip=bind_ip.parse::<Ipv4Addr>().map_err(|_|"Enter exact private IPv4 address or 127.0.0.1")?;if app.try_state::<crate::SmokeState>().is_some()&&!ip.is_loopback(){return Err("Only loopback in isolated QA".into())}
 tauri::async_runtime::spawn_blocking(move||start_receiver(&app.state::<PeerBook>(),ip,&expected_fingerprint).map_err(|e|e.to_string())).await.map_err(|e|e.to_string())?
}
#[tauri::command]pub async fn peer_exchange_select(app:AppHandle,window:WebviewWindow)->std::result::Result<Option<Value>,String>{
 main_control(&window)?;
 tauri::async_runtime::spawn_blocking(move||{let Some(p)=app.dialog().file().add_filter("ARK capsule or binary delta",&["arkcapsule","arkbits"]).blocking_pick_file() else{return Ok(None)};let Some(s)=app.dialog().file().add_filter("ARK signature",&["arksig"]).blocking_pick_file() else{return Ok(None)};
 let pair=Pair::from_paths(&p.into_path().map_err(|e|e.to_string())?,&s.into_path().map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;stage_sender(&app.state::<PeerBook>(),pair).map(Some).map_err(|e|e.to_string())}).await.map_err(|e|e.to_string())?
}
#[tauri::command]pub fn peer_exchange_invite_preview(app:AppHandle,window:WebviewWindow,invitation:String)->std::result::Result<Value,String>{
 main_control(&window)?;let parsed=Invitation::parse(&invitation).map_err(|e|e.to_string())?;
 let state=app.state::<PeerBook>();let b=state.0.lock().map_err(|_|"Peer state unavailable")?;let o=b.outbound.as_ref().ok_or("Select a signed package first")?;
 let matches=o.pair.fingerprint().map_err(|e|e.to_string())?==parsed.sender_fingerprint();
 Ok(json!({"address":parsed.public_address(),"certificate_sha256":parsed.certificate_fingerprint(),"expected_sender_fingerprint":parsed.sender_fingerprint(),"matches_selected_sender":matches,"selected_id":o.id,"selected_sha256":o.pair.summary["package"]["file_sha256"],"invitation_sha256":sha(invitation.as_bytes()),"expires_unix":parsed.expires_unix,"network_used":false}))
}
#[tauri::command]pub async fn peer_exchange_send(app:AppHandle,window:WebviewWindow,invitation:String,expected_invitation_sha:String,expected_id:u64,expected_sha:String)->std::result::Result<Value,String>{
 main_control(&window)?;if !digest_hex(&expected_invitation_sha)||sha(invitation.as_bytes())!=expected_invitation_sha{return Err("Invitation changed; preview again".into())}if app.try_state::<crate::SmokeState>().is_some(){let inv=Invitation::parse(&invitation).map_err(|e|e.to_string())?;if !valid_addr(inv.public_address()).map_err(|e|e.to_string())?.ip().is_loopback(){return Err("Only loopback in isolated QA".into())}}
 tauri::async_runtime::spawn_blocking(move||run_send(&app.state::<PeerBook>(),&invitation,expected_id,&expected_sha).map_err(|e|e.to_string())).await.map_err(|e|e.to_string())?
}
#[tauri::command]pub fn peer_exchange_clear(app:AppHandle,window:WebviewWindow,side:String)->std::result::Result<Value,String>{
 main_control(&window)?;let s=app.state::<PeerBook>();let mut b=s.0.lock().map_err(|_|"Peer state unavailable")?;
 match side.as_str(){
  "receive"=>{if let Some(i)=b.inbound.as_mut().filter(|i|i.status=="WAITING"||i.status=="CANCELLING"){i.cancel.store(true,Ordering::Release);i.invite=None;i.status="CANCELLING".into();}else{b.inbound=None;}},
  "send"=>{if let Some(o)=b.outbound.as_mut().filter(|o|o.status=="SENDING"||o.status=="CANCELLING"){if let Some(c)=o.cancel.as_ref(){c.store(true,Ordering::Release)}o.status="CANCELLING".into();}else{b.outbound=None;}},
  _=>return Err("Invalid side".into())
 }Ok(state_json(&b))
}
#[tauri::command]pub async fn peer_exchange_save(app:AppHandle,window:WebviewWindow,expected_id:u64,expected_sha:String)->std::result::Result<Option<String>,String>{
 main_control(&window)?;
 tauri::async_runtime::spawn_blocking(move||{let Some(folder)=app.dialog().file().blocking_pick_folder() else{return Ok(None)};
 let state=app.state::<PeerBook>();let guard=state.0.lock().map_err(|_|"Peer state unavailable")?;
 let i=guard.inbound.as_ref().filter(|i|i.id==expected_id&&i.status=="RECEIVED").ok_or("Receive session changed")?;
 let pair=i.result.as_ref().filter(|p|p.summary["package"]["file_sha256"]==expected_sha).ok_or("Received pair changed")?;
 save_received(pair,&folder.into_path().map_err(|e|e.to_string())?).map(Some).map_err(|e|e.to_string())
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command]pub fn peer_exchange_qa_prepare(app:AppHandle,window:WebviewWindow)->std::result::Result<Value,String>{
 main_control(&window)?;let temp=app.try_state::<crate::SmokeState>().ok_or("Only available in isolated QA")?;
 let root=temp.temp.path();let (pair,fp)=fixture(root,"peer-exchange-qa").map_err(|e|e.to_string())?;
 let book=app.state::<PeerBook>();stage_sender(&book,pair).map_err(|e|e.to_string())?;start_receiver(&book,Ipv4Addr::LOCALHOST,&fp).map_err(|e|e.to_string())
}
#[tauri::command]pub async fn peer_exchange_qa_delta(app:AppHandle,window:WebviewWindow)->std::result::Result<Value,String>{
 main_control(&window)?;tauri::async_runtime::spawn_blocking(move||{let temp=app.try_state::<crate::SmokeState>().ok_or("Only available in isolated QA")?;
 let root=tempfile::Builder::new().prefix("peer-delta-").tempdir_in(temp.temp.path()).map_err(|e|e.to_string())?;
 let(pair,fp,_,_)=delta_fixture(root.path()).map_err(|e|e.to_string())?;let book=app.state::<PeerBook>();stage_sender(&book,pair).map_err(|e|e.to_string())?;start_receiver(&book,Ipv4Addr::LOCALHOST,&fp).map_err(|e|e.to_string())}).await.map_err(|e|e.to_string())?
}
#[tauri::command]pub fn peer_exchange_qa_save(app:AppHandle,window:WebviewWindow)->std::result::Result<Value,String>{
 main_control(&window)?;let temp=app.try_state::<crate::SmokeState>().ok_or("Only available in isolated QA")?;let s=app.state::<PeerBook>();let b=s.0.lock().map_err(|_|"Peer state unavailable")?;
 let pair=b.inbound.as_ref().filter(|i|i.status=="RECEIVED").and_then(|i|i.result.as_ref()).ok_or("No received pair")?;
 let path=save_received(pair,temp.temp.path()).map_err(|e|e.to_string())?;let root=std::path::PathBuf::from(path);let p=Pair::from_paths(&root.join(format!("received.{}",pair.kind.name())),&root.join("received.arksig")).map_err(|e|e.to_string())?;
 Ok(json!({"exact":p.capsule==pair.capsule&&p.signature==pair.signature,"archive_imported":false,"receipt":p.receipt()}))
}
