
use zeroize::{Zeroize,Zeroizing};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const MAGIC:&[u8]=b"ARK-DPAPI-1\0";
pub const MAX_STORED:usize=16*1024;
#[cfg(windows)]
fn dpapi(input:&[u8],encrypt:bool)->Result<Vec<u8>>{
 use windows_sys::Win32::{Foundation::LocalFree,Security::Cryptography::{CryptProtectData,CryptUnprotectData,CRYPT_INTEGER_BLOB,CRYPTPROTECT_UI_FORBIDDEN}};
 use std::ptr::{null,null_mut};
 if input.is_empty()||input.len()>MAX_STORED{return Err("Invalid local key storage payload".into());}
 let source=CRYPT_INTEGER_BLOB{cbData:input.len() as u32,pbData:input.as_ptr() as *mut u8};
 let mut result=CRYPT_INTEGER_BLOB{cbData:0,pbData:null_mut()};
 // DPAPI allocates output with LocalAlloc; the caller owns it until LocalFree.
 let ok=unsafe{if encrypt{CryptProtectData(&source,null(),null(),null(),null(),CRYPTPROTECT_UI_FORBIDDEN,&mut result)}else{CryptUnprotectData(&source,null_mut(),null(),null(),null(),CRYPTPROTECT_UI_FORBIDDEN,&mut result)}};
 if ok==0{return Err("Windows user-profile key protection failed".into());}
 if result.pbData.is_null(){return Err("Windows returned an empty key payload".into());}
 // The output pointer is valid for cbData bytes after a successful Windows API return.
 let value=unsafe{
  let data=std::slice::from_raw_parts_mut(result.pbData,result.cbData as usize);
  let value=if data.is_empty()||data.len()>MAX_STORED{Err("Windows returned an invalid key payload".into())}else{Ok(data.to_vec())};
  if !encrypt{data.zeroize();}
  LocalFree(result.pbData.cast());
  value
 };
 value
}
#[cfg(not(windows))]
fn dpapi(_input:&[u8],_encrypt:bool)->Result<Vec<u8>>{Err("Protected key creation is not supported on this platform yet".into())}
pub fn seal(raw:&[u8])->Result<Vec<u8>>{
 let protected=dpapi(raw,true)?;if protected.len()+MAGIC.len()>MAX_STORED{return Err("Protected identity exceeds file limit".into());}
 let mut stored=MAGIC.to_vec();stored.extend_from_slice(&protected);Ok(stored)
}
pub fn unseal(stored:&[u8])->Result<(Zeroizing<Vec<u8>>,&'static str)>{
 if stored.len()>MAX_STORED||stored.is_empty(){return Err("Invalid stored identity".into());}
 if let Some(protected)=stored.strip_prefix(MAGIC){let raw=Zeroizing::new(dpapi(protected,false)?);if raw.len()>4096{return Err("Invalid protected identity length".into());}Ok((raw,"windows-dpapi-user"))}
 else{if stored.len()>4096||stored[0]!=0x30{return Err("Unsupported key storage format".into());}Ok((Zeroizing::new(stored.to_vec()),"legacy-plaintext"))}
}
#[cfg(all(test,windows))]
mod tests{
 use super::*;
 #[test]fn dpapi_encrypted_at_rest_and_tamper_rejected(){
  let data=b"isolated synthetic secret bytes";let enc=seal(data).unwrap();assert!(enc.starts_with(MAGIC));assert!(!enc.windows(data.len()).any(|x|x==data));
  let(decoded,kind)=unseal(&enc).unwrap();assert_eq!(decoded.as_slice(),data);assert_eq!(kind,"windows-dpapi-user");
  let mut corrupt=enc.clone();let last=corrupt.len()-1;corrupt[last]^=1;assert!(unseal(&corrupt).is_err());
  let legacy=b"\x30test synthetic legacy";let(raw,status)=unseal(legacy).unwrap();assert_eq!(raw.as_slice(),legacy);assert_eq!(status,"legacy-plaintext");
 }
}
