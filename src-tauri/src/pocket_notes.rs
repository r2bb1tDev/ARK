use serde::{Deserialize,Serialize};
use serde_json::Value;
use sha2::{Sha256,Digest};
use base64::Engine;
pub const MAX_INPUT:usize=16*1024;
pub const MAX_RECORDS:usize=64;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
pub fn digest(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
pub fn valid_digest(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
fn valid_time(s:&str)->bool{
 let b=s.as_bytes();if b.len()!=24||b[4]!=b'-'||b[7]!=b'-'||b[10]!=b'T'||b[13]!=b':'||b[16]!=b':'||b[19]!=b'.'||b[23]!=b'Z'{return false}
 if b.iter().enumerate().any(|(i,c)|!matches!(i,4|7|10|13|16|19|23)&&!c.is_ascii_digit()){return false}
 let num=|a:usize,z:usize|s[a..z].parse::<u32>().unwrap_or(u32::MAX);
 let y=num(0,4);let m=num(5,7);let d=num(8,10);let h=num(11,13);let min=num(14,16);let sec=num(17,19);
 let leap=y%4==0&&(y%100!=0||y%400==0);let max=match m{1|3|5|7|8|10|12=>31,4|6|9|11=>30,2=>if leap{29}else{28},_=>0};
 y>=1&&d>=1&&d<=max&&h<=23&&min<=59&&sec<=59
}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct PocketNote{
 pub schema:String,pub capsule_manifest_sha256:String,pub object_sha256:String,
 pub created_at:String,pub note:String,pub trust:String,pub archive_imported:bool
}
impl PocketNote{
 pub fn parse(b:&[u8])->Result<Self>{
  if b.is_empty()||b.len()>MAX_INPUT{return Err("Pocket observation size out of bounds".into())}
  let n:Self=serde_json::from_slice(b)?;
  if n.schema!="ARK-POCKET-NOTE-1"||n.trust!="UNVERIFIED_OBSERVATION"||n.archive_imported||!valid_digest(&n.capsule_manifest_sha256)||!valid_digest(&n.object_sha256)||!valid_time(&n.created_at)||n.note.trim().is_empty()||n.note.len()>4096||n.note.chars().any(|c|c.is_control()&&!matches!(c,'\n'|'\r'|'\t')){return Err("Invalid or promoted Pocket observation".into())}
  Ok(n)
 }
 pub fn preview(&self,b:&[u8],capsule_file:&str,model:&str,duplicate:bool)->Value{
  serde_json::json!({"id":digest(b),"capsule_manifest_sha256":self.capsule_manifest_sha256,"object_sha256":self.object_sha256,"capsule_file_sha256":capsule_file,"model_sha256":model,"created_at":self.created_at,"note":self.note,"bytes":b.len(),"trust":"UNVERIFIED_OBSERVATION","status":"pending_review","already_present":duplicate,"author_time_verified":false,"archive_imported":false})
 }
}
pub const MAX_REVIEWS:usize=16;
fn review_status(decision:&str)->Result<&'static str>{match decision{"keep"=>Ok("retained_for_study"),"decline"=>Ok("declined"),_=>Err("Unsupported observation decision".into())}}
fn valid_reason(reason:&str)->bool{!reason.trim().is_empty()&&reason==reason.trim()&&reason.len()<=1024&&!reason.chars().any(|c|c.is_control()&&!matches!(c,'\n'|'\r'|'\t'))}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewEvent{
 pub note_sha256:String,pub decision:String,pub previous_status:String,pub new_status:String,pub reason:String,pub at:String,pub previous_event_sha256:Option<String>,pub sha256:String
}
impl ReviewEvent{
 fn payload(&self)->Value{serde_json::json!({"schema":"ARK-POCKET-REVIEW-EVENT-1","note_sha256":self.note_sha256,"decision":self.decision,"previous_status":self.previous_status,"new_status":self.new_status,"reason":self.reason,"at":self.at,"previous_event_sha256":self.previous_event_sha256})}
 fn computed(&self)->Result<String>{Ok(digest(&serde_json::to_vec(&self.payload())?))}
}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct PocketRecord{
 pub id:String,pub raw_base64:String,pub received_at:String,pub capsule_file_sha256:String,pub model_sha256:String,pub status:String,
 #[serde(default,skip_serializing_if="Vec::is_empty")]pub review_history:Vec<ReviewEvent>
}
impl PocketRecord{
 pub fn new(b:&[u8],received:String,file_sha:String,model_sha:String)->Result<Self>{
  PocketNote::parse(b)?;
  let record=Self{id:digest(b),raw_base64:base64::engine::general_purpose::STANDARD.encode(b),received_at:received,capsule_file_sha256:file_sha,model_sha256:model_sha,status:"pending_review".into(),review_history:vec![]};
  record.original()?;Ok(record)
 }
 fn history_head(&self)->Result<Option<String>>{
  if self.review_history.len()>MAX_REVIEWS{return Err("Observation history too long".into())}
  let mut previous:Option<String>=None;let mut status="pending_review";
  for e in &self.review_history{
   let next=review_status(&e.decision)?;
   if e.note_sha256!=self.id||e.previous_status!=status||e.new_status!=next||next==status||!valid_reason(&e.reason)||!valid_time(&e.at)||e.previous_event_sha256!=previous||!valid_digest(&e.sha256)||e.sha256!=e.computed()?{return Err("Invalid observation history or altered event".into())}
   status=next;previous=Some(e.sha256.clone());
  }
  if self.status!=status{return Err("Observation status does not match history".into())}
  Ok(previous)
 }
 pub fn original(&self)->Result<Vec<u8>>{
  if !valid_digest(&self.id)||!valid_digest(&self.capsule_file_sha256)||!valid_digest(&self.model_sha256)||!valid_time(&self.received_at)||self.raw_base64.len()>MAX_INPUT.div_ceil(3)*4{return Err("Invalid stored observation metadata".into())}
  self.history_head()?;
  let bytes=base64::engine::general_purpose::STANDARD.decode(&self.raw_base64)?;
  if digest(&bytes)!=self.id||base64::engine::general_purpose::STANDARD.encode(&bytes)!=self.raw_base64{return Err("Stored observation bytes changed".into())}
  PocketNote::parse(&bytes)?;Ok(bytes)
 }
 pub fn summary(&self)->Result<Value>{let b=self.original()?;let n=PocketNote::parse(&b)?;let mut v=n.preview(&b,&self.capsule_file_sha256,&self.model_sha256,true);v["received_at"]=serde_json::json!(self.received_at);v["queue_saved"]=true.into();v["status"]=serde_json::json!(self.status);v["review_history"]=serde_json::to_value(&self.review_history)?;v["history_head"]=serde_json::json!(self.history_head()?);Ok(v)}
 pub fn draft_preview(&self,source_sha:&str,text:&str)->Result<Value>{
  let bytes=self.original()?;let note=PocketNote::parse(&bytes)?;let text=text.trim();
  if self.status!="retained_for_study"||!valid_digest(source_sha)||text.is_empty()||text.len()>8192||text.chars().any(|c|c.is_control()&&!matches!(c,'\n'|'\r'|'\t')){return Err("Draft requires a retained observation, exact source and authored text".into())}
  let head=self.history_head()?.ok_or("Missing review event")?;
  let payload=serde_json::json!({"schema":"ARK-PRIVATE-KNOWLEDGE-DRAFT-1","observation_sha256":self.id,"review_head_sha256":head,"capsule_manifest_sha256":note.capsule_manifest_sha256,"capsule_file_sha256":self.capsule_file_sha256,"object_sha256":note.object_sha256,"model_sha256":self.model_sha256,"embedded_source_text_sha256":source_sha,"source_integrity":"VERIFIED_BYTES_ONLY","draft":text,"trust":"PRIVATE_UNVERIFIED_DRAFT","knowledge_approved":false,"archive_imported":false,"signed":false});
  Ok(serde_json::json!({"payload":payload,"sha256":digest(&serde_json::to_vec(&payload)?)}))
 }
 pub fn review_preview(&self,decision:&str,reason:&str)->Result<Value>{
  self.original()?;let next=review_status(decision)?;let reason=reason.trim();
  if !valid_reason(reason)||self.status==next||self.review_history.len()>=MAX_REVIEWS{return Err("Observation decision requires a reason, changed status and available history".into())}
  let snapshot=digest(&serde_json::to_vec(&serde_json::to_value(self)?)?);
  let mut p=serde_json::json!({"schema":"ARK-POCKET-REVIEW-PREVIEW-1","id":self.id,"decision":decision,"reason":reason,"previous_status":self.status,"new_status":next,"previous_event_sha256":self.history_head()?,"record_snapshot_sha256":snapshot,"trust":"UNVERIFIED_OBSERVATION","knowledge_approved":false});
  p["preview_sha256"]=serde_json::json!(digest(&serde_json::to_vec(&p)?));Ok(p)
 }
 pub fn apply_review(&mut self,expected:&Value,at:&str)->Result<Value>{
  let decision=expected["decision"].as_str().ok_or("Missing decision")?;let reason=expected["reason"].as_str().ok_or("Missing reason")?;
  let current=self.review_preview(decision,reason)?;if &current!=expected||!valid_time(at){return Err("Observation review preview changed or invalid time".into())}
  let next=review_status(decision)?;let mut e=ReviewEvent{note_sha256:self.id.clone(),decision:decision.to_owned(),previous_status:self.status.clone(),new_status:next.to_owned(),reason:reason.to_owned(),at:at.to_owned(),previous_event_sha256:self.history_head()?,sha256:String::new()};
  e.sha256=e.computed()?;self.status=next.to_owned();self.review_history.push(e);self.summary()
 }
}
pub fn validate_records(value:&Value)->Result<()>{
 let rows=value.as_array().ok_or("Expected observation queue")?;
 if rows.len()>MAX_RECORDS{return Err("Observation queue capacity exceeded".into())}
 let mut seen=std::collections::HashSet::new();
 for row in rows{let r:PocketRecord=serde_json::from_value(row.clone())?;r.original()?;if !seen.insert(r.id){return Err("Duplicate observation".into())}}
 Ok(())
}
#[cfg(test)]
mod tests{
 use super::*;
 fn sample()->Value{serde_json::json!({"schema":"ARK-POCKET-NOTE-1","capsule_manifest_sha256":"a".repeat(64),"object_sha256":"b".repeat(64),"created_at":"2026-12-25T06:00:00.001Z","note":"Civil sample","trust":"UNVERIFIED_OBSERVATION","archive_imported":false})}
 #[test]fn exact_bounded_untrusted_note_schema(){
  let b=serde_json::to_vec_pretty(&sample()).unwrap();assert!(PocketNote::parse(&b).is_ok());
  let duplicate=String::from_utf8(b.clone()).unwrap().replacen('{',"{\"schema\":\"ARK-POCKET-NOTE-1\",",1);assert!(PocketNote::parse(duplicate.as_bytes()).is_err());
  for(k,v)in [("trust",serde_json::json!("VERIFIED")),("archive_imported",true.into()),("created_at","2026-02-29T06:00:00.001Z".into()),("object_sha256","x".repeat(64).into()),("note","a".repeat(4097).into()),("extra",1.into())]{let mut n=sample();n[k]=v;assert!(PocketNote::parse(&serde_json::to_vec(&n).unwrap()).is_err());}
  assert!(PocketNote::parse(&vec![0;MAX_INPUT+1]).is_err());let r=PocketRecord::new(&b,"2026-12-25T06:00:00.002Z".into(),"c".repeat(64),"d".repeat(64)).unwrap();assert_eq!(r.original().unwrap(),b);assert_eq!(r.summary().unwrap()["trust"],"UNVERIFIED_OBSERVATION");let mut bad=r.clone();bad.id="0".repeat(64);assert!(bad.original().is_err());assert!(validate_records(&serde_json::json!([r,r])).is_err());
 }
}