use rusqlite::{params, Connection, OpenFlags};
use serde_json::Value;
use serde::Serialize;
use sha2::{Digest,Sha256};
use std::{fs::File, io::{BufRead,BufReader,Write}, path::Path};
use tempfile::NamedTempFile;

const CHUNK: usize=2*1024*1024;
const MIN_CHUNK:usize=256*1024;
const MASK:u64=(1<<20)-1;
const fn gear_table()->[u64;256] {let mut a=[0u64;256];let mut i=0;while i<256 {let mut z=(i as u64).wrapping_add(0x9e3779b97f4a7c15);z=(z^(z>>30)).wrapping_mul(0xbf58476d1ce4e5b9);z=(z^(z>>27)).wrapping_mul(0x94d049bb133111eb);a[i]=z^(z>>31);i+=1;}a}
const GEAR:[u64;256]=gear_table();
fn next_chunk<R:BufRead>(reader:&mut R,buf:&mut Vec<u8>)->std::io::Result<usize>{
 buf.clear();let mut h=0u64;
 loop{let available=reader.fill_buf()?;if available.is_empty(){break}let mut used=0;let mut boundary=false;
  for &b in available.iter().take(CHUNK-buf.len()) {h=h.wrapping_shl(1).wrapping_add(GEAR[b as usize]);used+=1;let size=buf.len()+used;if size>=MIN_CHUNK&&(h&MASK==0||size==CHUNK){boundary=true;break}}
  buf.extend_from_slice(&available[..used]);reader.consume(used);
  if boundary||buf.len()>=CHUNK{break}
 }
 Ok(buf.len())
}
type Result<T> = std::result::Result<T,Box<dyn std::error::Error + Send + Sync>>;
fn hash(input:&[u8])->String { format!("{:x}",Sha256::digest(input)) }

#[derive(Serialize, Debug)]
pub struct Entry { pub id:i64, pub name:String, pub hash:String, pub size:u64 }
#[derive(Serialize)]
pub struct JournalEntry { pub id:i64,pub date:String,pub message:String }
#[derive(Serialize)]
pub struct Stats { pub total:u64,pub unique:u64,pub stored:u64,pub database:u64 }
pub struct Vault { conn:Connection }
fn text_field<'a>(item:&'a Value,key:&str,max:usize)->Result<&'a str>{
 let v=item.get(key).and_then(Value::as_str).ok_or("Missing text field")?;
 if v.trim().is_empty()||v.len()>max{return Err("Invalid text field".into())}Ok(v)
}
fn history_digest(value:&Value)->Result<String>{Ok(hash(&serde_json::to_vec(value)?))}
fn history_hex(v:&Value)->bool{v.as_str().is_some_and(|s|s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')))}
fn validate_knowledge_history(value:&Value)->Result<()>{
 let rows=value.as_array().ok_or("Expected knowledge history list")?;if rows.len()>256{return Err("Knowledge history limit exceeded".into())}
 let mut previous:Option<String>=None;
 for row in rows{
  let map=row.as_object().ok_or("Invalid history record")?;
  if map.len()!=8||!["id","at","before","before_sha256","after_sha256","previous_event_sha256","source_at_edit","sha256"].iter().all(|k|map.contains_key(*k)){return Err("Invalid history fields".into())}
  let id=text_field(row,"id",128)?;let at=text_field(row,"at",24)?;if at.len()!=24||!at.ends_with('Z'){return Err("Invalid history timestamp".into())}
  let before=&row["before"];validate_setting("knowledge",&serde_json::json!([before]))?;
  if before["id"]!=id||!history_hex(&row["before_sha256"])||row["before_sha256"]!=history_digest(before)?||(!row["after_sha256"].is_null()&&!history_hex(&row["after_sha256"]))||row["after_sha256"]==row["before_sha256"]{return Err("Invalid history snapshot".into())}
  if row["previous_event_sha256"]!=serde_json::json!(previous)||!history_hex(&row["sha256"]){return Err("History chain mismatch".into())}
  if !row["source_at_edit"].is_null(){let l=&row["source_at_edit"];validate_setting("knowledge_sources",&serde_json::json!([l]))?;if l["id"]!=id||l["doc_hash"]!=doc_key(before){return Err("Historical source does not match version".into())}}
  let mut payload=row.clone();payload.as_object_mut().unwrap().remove("sha256");if row["sha256"]!=history_digest(&payload)?{return Err("History event changed".into())}
  previous=Some(row["sha256"].as_str().unwrap().to_owned());
 }
 Ok(())
}
fn validate_setting(id:&str,value:&Value)->Result<()> {if id=="knowledge_history"{return validate_knowledge_history(value)}
 if id=="pocket_observations"{return crate::pocket_notes::validate_records(value)}
 if id=="language"{if !matches!(value.as_str(),Some("ru")|Some("en")|Some("sv")){return Err("Unsupported language".into())}return Ok(())} if id=="migrated_ui_v1"{if !value.is_boolean(){return Err("Expected boolean".into())}return Ok(())}
 if !["stock","knowledge","registry","sync_notices","peer_keys","registry_models","knowledge_sources"].contains(&id){return Err("Unknown setting".into());} let items=value.as_array().ok_or("Expected list")?;if items.len()>10000{return Err("Too many records".into())}
 let mut ids=std::collections::HashSet::new();
 for item in items{
  let key=text_field(item,"id",128)?;if !ids.insert(key){return Err("Duplicate record ID".into())}
  match id {
   "stock"=>{text_field(item,"name",640)?;let n=item.get("count").and_then(Value::as_u64).ok_or("Invalid count")?;if n>999999{return Err("Count too large".into())}},
   "knowledge"=>{text_field(item,"title",640)?;text_field(item,"source",1200)?;text_field(item,"version",160)?;text_field(item,"text",80000)?;let status=text_field(item,"type",128)?;if !["Учебный","Не подтверждён","Не подтверждён (импорт)","Отозван"].contains(&status){return Err("Unsupported knowledge status".into());}},

   "registry"=>{
    for (field,max) in [("title",640),("model",320),("revision",160),("serial",320),("location",640),("source_id",128),("source_hash",128),("source_version",160)]{text_field(item,field,max)?;}
    if !matches!(item.get("type").and_then(Value::as_str),Some("Не подтверждён")){return Err("Registry entries cannot be automatically verified".into());}
    if item.get("notes").and_then(Value::as_str).map_or(true,|s|s.len()>80000){return Err("Invalid notes".into());}
    let parts=item.get("components").and_then(Value::as_array).ok_or("Expected components")?;if parts.len()>250{return Err("Too many components".into());}
    let mut codes=std::collections::HashSet::new();for part in parts{let code=text_field(part,"code",160)?;if !codes.insert(code){return Err("Duplicate component code".into());}text_field(part,"name",640)?;text_field(part,"revision",160)?;}
   },


   "sync_notices"=>{
    for (field,max) in [("title",640),("source",1200),("version",160),("fingerprint",64),("delta",64)]{text_field(item,field,max)?;}
    for field in ["conflict","revocation_advisory","already_present"]{if !item.get(field).is_some_and(Value::is_boolean){return Err("Invalid sync notice".into());}}

    if let Some(history)=item.get("reviews"){let rows=history.as_array().ok_or("Invalid review history")?;if rows.len()>32{return Err("Too many reviews".into());}
     for r in rows{
      let decision=text_field(r,"decision",16)?;if !matches!(decision,"keep"|"revoke"){return Err("Invalid review decision".into());}
      text_field(r,"reason",2000)?;text_field(r,"date",64)?;text_field(r,"snapshot",64)?;
      let evidence=r["evidence"].as_array().ok_or("Invalid review evidence")?;if evidence.len()>10000{return Err("Too much evidence".into());}
      for e in evidence{text_field(e,"id",128)?;text_field(e,"fingerprint",64)?;text_field(e,"type",128)?;}
      if decision=="keep"{if !r["target"].is_null(){return Err("Invalid keep target".into());}}
      else{for(f,max)in[("id",128),("fingerprint",64),("previous_type",128)]{text_field(&r["target"],f,max)?;}}
     }
    }

   },


   "peer_keys"=>{
    let fingerprint=text_field(item,"id",64)?;let public=text_field(item,"public_key",64)?;
    if fingerprint.len()!=64||public.len()!=64||!fingerprint.bytes().chain(public.bytes()).all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')){return Err("Invalid peer key fingerprint".into());}
    if crate::identity::fingerprint_hex(public)?!=fingerprint{return Err("Peer fingerprint mismatch".into());} text_field(item,"label",160)?;text_field(item,"date",64)?;
    if !matches!(item["status"].as_str(),Some("pinned")|Some("revoked")){return Err("Invalid peer status".into());}
   },


   "knowledge_sources"=>{
    if item["file_id"].as_i64().unwrap_or(0)<=0{return Err("Invalid linked file ID".into());}
    for key in ["sha256","doc_hash"]{let sha=text_field(item,key,64)?;if sha.len()!=64||!sha.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')){return Err("Invalid source fingerprint".into());}}
    text_field(item,"name",1024)?;
   },
   "registry_models"=>{
    let file_id=item["file_id"].as_i64().ok_or("Invalid linked file ID")?;if file_id<=0{return Err("Invalid linked file ID".into());}
    let sha=text_field(item,"sha256",64)?;if sha.len()!=64||!sha.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')){return Err("Invalid model fingerprint".into());}
    text_field(item,"name",1024)?;text_field(item,"model",320)?;text_field(item,"revision",160)?;
   },

   _=>return Err("Unknown setting".into())
  }
 }
 Ok(())
}
fn doc_key(item:&Value)->String{let fields=["title","source","version","text"];let val=fields.map(|k|item.get(k).cloned().unwrap_or(Value::Null));hash(serde_json::to_string(&val).unwrap_or_default().as_bytes())}
fn merge_knowledge(local:Option<Value>,incoming:Option<Value>)->Result<Option<Value>>{
 let Some(incoming)=incoming else{return Ok(None)};validate_setting("knowledge",&incoming)?;
 let mut list=local.unwrap_or_else(||serde_json::json!([]));validate_setting("knowledge",&list)?;
 let out=list.as_array_mut().ok_or("Invalid local knowledge")?;
 let mut seen:std::collections::HashSet<String>=out.iter().map(doc_key).collect();
 for item in incoming.as_array().ok_or("Invalid source knowledge")?{
  let key=doc_key(item);if !seen.insert(key.clone()){continue}
  let mut doc=item.clone();doc["id"]=Value::String(format!("pkg-{}",&key[..32]));doc["type"]=Value::String("Не подтверждён (импорт)".into());out.push(doc);
 }
 validate_setting("knowledge",&list)?;Ok(Some(list))
}
impl Vault {
 pub fn open(path:&Path)->Result<Self> {
  if let Some(parent)=path.parent(){std::fs::create_dir_all(parent)?;}
  let conn=Connection::open(path)?; let version:i64=conn.query_row("PRAGMA user_version",[],|r|r.get(0))?; if version>1{return Err("Newer database version; do not modify".into());}
  conn.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA busy_timeout=10000;
  CREATE TABLE IF NOT EXISTS objects(hash TEXT PRIMARY KEY, raw_size INTEGER NOT NULL, codec TEXT NOT NULL, data BLOB NOT NULL);
  CREATE TABLE IF NOT EXISTS files(id INTEGER PRIMARY KEY, name TEXT NOT NULL, hash TEXT NOT NULL, size INTEGER NOT NULL);
  CREATE TABLE IF NOT EXISTS manifest(file_id INTEGER NOT NULL REFERENCES files(id), ordinal INTEGER NOT NULL, hash TEXT NOT NULL REFERENCES objects(hash), PRIMARY KEY(file_id,ordinal)); CREATE TABLE IF NOT EXISTS ui_settings(id TEXT PRIMARY KEY, value TEXT NOT NULL); CREATE TABLE IF NOT EXISTS journal(id INTEGER PRIMARY KEY AUTOINCREMENT, date TEXT NOT NULL, message TEXT NOT NULL); PRAGMA user_version=1;")?;
  Ok(Self{conn})
 }

 pub fn import(&mut self, source:&Path)->Result<Entry>{
  let mut input=BufReader::with_capacity(128*1024,File::open(source)?);
  let name=source.file_name().ok_or("Missing name")?.to_string_lossy().to_string();
  let tx=self.conn.transaction()?;let entry=Self::import_reader(&tx,&name,&mut input)?;tx.commit()?;Ok(entry)
 }
 fn import_reader<R:BufRead>(c:&Connection,name:&str,input:&mut R)->Result<Entry>{
  c.execute("INSERT INTO files(name,hash,size) VALUES(?1,'',0)",params![name])?;
  let id=c.last_insert_rowid();let mut raw=Vec::with_capacity(CHUNK);let mut total=0_u64;let mut seq=0_i64;let mut sha=Sha256::new();
  loop {let n=next_chunk(input,&mut raw)?;if n==0{break}let block=&raw[..n];sha.update(block);total+=n as u64;let h=hash(block);
   let exists:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM objects WHERE hash=?1)",params![h],|r|r.get(0))?;
   if !exists{let compressed=zstd::bulk::compress(block,3)?;let(codec,data)=if compressed.len()<n{("zstd",compressed)}else{("raw",block.to_vec())};c.execute("INSERT INTO objects(hash,raw_size,codec,data) VALUES(?1,?2,?3,?4)",params![h,n as i64,codec,data])?;}
   else{let(n,codec,data):(usize,String,Vec<u8>)=c.query_row("SELECT raw_size,codec,data FROM objects WHERE hash=?1",[&h],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;Self::verify_chunk(&h,n,&codec,data)?;}
   c.execute("INSERT INTO manifest(file_id,ordinal,hash) VALUES(?1,?2,?3)",params![id,seq,h])?;seq+=1;
  }
  let full=format!("{:x}",sha.finalize());c.execute("UPDATE files SET hash=?1,size=?2 WHERE id=?3",params![full,total,id])?;
  Ok(Entry{id,name:name.to_string(),hash:full,size:total})
 }

 pub fn setting(&self,id:&str)->Result<Option<serde_json::Value>> {
  let present:bool=self.conn.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='ui_settings' AND type='table')",[],|r|r.get(0))?;if !present{return Ok(None)}
  let mut q=self.conn.prepare("SELECT value,length(value) FROM ui_settings WHERE id=?1")?;
  let mut rows=q.query(params![id])?;
  match rows.next()? {Some(row)=>{let n:usize=row.get(1)?;if n>2*1024*1024{return Err("Setting too large".into())}let value:String=row.get(0)?;let decoded:Value=serde_json::from_str(&value)?;validate_setting(id,&decoded)?;Ok(Some(decoded))},None=>Ok(None)}
 }
 pub fn save_setting(&self,id:&str,value:&serde_json::Value)->Result<()> {
  if !["stock","knowledge","migrated_ui_v1","language","registry","sync_notices","peer_keys","registry_models"].contains(&id){return Err("Unknown setting".into());}
  validate_setting(id,value)?;let json=serde_json::to_string(value)?; if json.len()>2*1024*1024{return Err("Setting too large".into());}
  if id=="knowledge"{
   let tx=self.conn.unchecked_transaction()?;
   Self::capture_knowledge_history(&tx,value)?;
   tx.execute("INSERT INTO ui_settings(id,value) VALUES(?1,?2) ON CONFLICT(id) DO UPDATE SET value=excluded.value",params![id,json])?;tx.commit()?;return Ok(())
  }
  self.conn.execute("INSERT INTO ui_settings(id,value) VALUES(?1,?2) ON CONFLICT(id) DO UPDATE SET value=excluded.value",params![id,json])?;Ok(())
 }

 fn capture_knowledge_history(c:&Connection,value:&Value)->Result<()>{
   let old=Self::review_setting(c,"knowledge")?;let links=Self::review_setting(c,"knowledge_sources")?;let mut history=Self::review_setting(c,"knowledge_history")?;
   let rows=history.as_array_mut().ok_or("Invalid history")?;let next=value.as_array().ok_or("Invalid knowledge")?;
   let index:std::collections::HashMap<&str,&Value>=next.iter().filter_map(|v|v["id"].as_str().map(|id|(id,v))).collect();
   let at:String=c.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')",[],|r|r.get(0))?;
   let mut changed=0usize;
   for before in old.as_array().ok_or("Invalid knowledge")?{
    let id=before["id"].as_str().ok_or("Missing document ID")?;let after=index.get(id).copied();
    if after==Some(before){continue}
    if rows.len()>=256{return Err("Local knowledge revision history is full; preserve a private backup before further edits".into())}
    let source=links.as_array().ok_or("Invalid source links")?.iter().find(|l|l["id"]==id&&l["doc_hash"]==doc_key(before)).cloned().unwrap_or(Value::Null);
    let mut event=serde_json::json!({"id":id,"at":at,"before":before,"before_sha256":history_digest(before)?,"after_sha256":after.map(history_digest).transpose()?,"previous_event_sha256":rows.last().map(|r|r["sha256"].clone()).unwrap_or(Value::Null),"source_at_edit":source});
    event["sha256"]=history_digest(&event)?.into();rows.push(event);changed+=1;
   }
   if changed>0{validate_knowledge_history(&history)?;let h=serde_json::to_string(&history)?;if h.len()>2*1024*1024{return Err("Local knowledge revision history storage limit reached; preserve a private backup".into())}c.execute("INSERT INTO ui_settings(id,value) VALUES('knowledge_history',?1) ON CONFLICT(id) DO UPDATE SET value=excluded.value",[h])?;}
  Ok(())
 }
 pub fn knowledge_history_list(&self,id:&str)->Result<Value>{if id.is_empty()||id.len()>128{return Err("Invalid document ID".into())}let history=Self::review_setting(&self.conn,"knowledge_history")?;Ok(serde_json::json!(history.as_array().ok_or("Invalid history")?.iter().filter(|r|r["id"]==id).cloned().collect::<Vec<_>>()))}
 fn historical_source_on(c:&Connection,event_sha:&str,expected_file_hash:&str)->Result<Value>{
  if !crate::pocket_notes::valid_digest(event_sha)||!crate::pocket_notes::valid_digest(expected_file_hash){return Err("Expected history and source SHA required".into())}
  let history=Self::review_setting(c,"knowledge_history")?;let e=history.as_array().ok_or("Invalid history")?.iter().find(|r|r["sha256"]==event_sha).ok_or("Historical event not found")?;let l=&e["source_at_edit"];
  if l.is_null()||l["sha256"]!=expected_file_hash{return Err("Historical source absent or changed".into())}
  let fid=l["file_id"].as_i64().ok_or("Missing source file ID")?;let name=l["name"].as_str().ok_or("Missing source name")?;
  let exists:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM files WHERE id=?1 AND hash=?2 AND name=?3)",params![fid,expected_file_hash,name],|r|r.get(0))?;if !exists{return Err("Exact historical original not available in this vault".into())}Ok(l.clone())
 }
 pub fn historical_source_preview(&self,event_sha:&str,expected_file_hash:&str)->Result<Value>{Self::historical_source_on(&self.conn,event_sha,expected_file_hash)}
 pub fn historical_source_restore(&mut self,event_sha:&str,expected_file_hash:&str,target:&Path)->Result<()>{
  if target.exists(){return Err("Destination exists; refusing to overwrite".into())}let tx=self.conn.transaction()?;let l=Self::historical_source_on(&tx,event_sha,expected_file_hash)?;
  let mut out=NamedTempFile::new_in(target.parent().ok_or("Invalid target parent")?)?;Self::stream_entry_on(&tx,l["file_id"].as_i64().ok_or("Missing file ID")?,&mut out)?;out.as_file().sync_all()?;out.persist_noclobber(target)?;tx.commit()?;Ok(())
 }
 pub fn knowledge_history_export(&self,target:&Path)->Result<Value>{
  let rows=Self::review_setting(&self.conn,"knowledge_history")?;validate_knowledge_history(&rows)?;
  let payload=serde_json::json!({"scope":"PRIVATE_LOCAL_HISTORY_NOT_APPROVED_KNOWLEDGE","events":rows});
  let envelope=serde_json::json!({"schema":"ARK-PRIVATE-KNOWLEDGE-HISTORY-1","sha256":history_digest(&payload)?,"payload":payload});
  let bytes=serde_json::to_vec_pretty(&envelope)?;if bytes.len()>4*1024*1024{return Err("History export exceeds size bound".into())}
  let mut tmp=NamedTempFile::new_in(target.parent().ok_or("Invalid destination")?)?;tmp.write_all(&bytes)?;tmp.as_file().sync_all()?;tmp.persist_noclobber(target)?;
  Ok(serde_json::json!({"sha256":hash(&bytes),"bytes":bytes.len(),"events":envelope["payload"]["events"].as_array().unwrap().len(),"private":true,"technical_knowledge_approved":false}))
 }
 // Derived full-text index: built in memory from the validated knowledge snapshot.
 // It is never exported and cannot mutate provenance or trust status.
 pub fn search_knowledge(&self, query:&str)->Result<Vec<String>>{
   if query.len()>512{return Err("Search query too long".into());}
   let docs=self.setting("knowledge")?.unwrap_or_else(||serde_json::json!([]));
   let items=docs.as_array().ok_or("Invalid knowledge")?;
   if query.trim().is_empty(){return Ok(items.iter().filter_map(|d|d["id"].as_str().map(str::to_owned)).collect())}
   let mut idx=Connection::open_in_memory()?;
   idx.execute_batch("CREATE VIRTUAL TABLE search USING fts5(id UNINDEXED,title,source,version,body,tokenize='unicode61');")?;
   let tx=idx.transaction()?;
   for d in items{tx.execute("INSERT INTO search(id,title,source,version,body) VALUES(?1,?2,?3,?4,?5)",params![d["id"].as_str(),d["title"].as_str(),d["source"].as_str(),d["version"].as_str(),d["text"].as_str()])?;}
   tx.commit()?;
   let terms:Vec<String>=query.split(|c:char|!c.is_alphanumeric()).filter(|t|!t.is_empty()).take(24).map(|t|format!("\"{}\"*",t)).collect();
   let mut out=Vec::new();
   if !terms.is_empty(){let mut q=idx.prepare("SELECT id FROM search WHERE search MATCH ?1 ORDER BY bm25(search) LIMIT 10000")?;let rows=q.query_map(params![terms.join(" AND ")],|r|r.get::<_,String>(0))?;for r in rows{out.push(r?);}}
   // Literal compatibility for identifiers, partial punctuation and version strings.
   let needle=query.to_lowercase();let mut seen:std::collections::HashSet<String>=out.iter().cloned().collect();
   for d in items{let id=d["id"].as_str().unwrap_or("");let literal=["id","title","source","version","text"].iter().filter_map(|k|d[*k].as_str()).collect::<Vec<_>>().join(" ").to_lowercase();
    if literal.contains(&needle)&&seen.insert(id.to_owned()){out.push(id.to_owned())}}
   Ok(out)
 }
 // Import one bounded UTF-8 text document as an original file and unverified knowledge.
 // Text and exact file bytes are committed together; no external parsing or network.
 pub fn import_text_document(&mut self,source:&Path)->Result<String>{
   use std::io::Read;
   let name=source.file_name().and_then(|n|n.to_str()).ok_or("Invalid file name")?;
   let ext=source.extension().and_then(|e|e.to_str()).unwrap_or("").to_ascii_lowercase();
   if !["txt","md","csv","json","docx"].contains(&ext.as_str()){return Err("Only UTF-8 TXT, MD, CSV, JSON or bounded DOCX main body are supported".into());}
   let limit=if ext=="docx"{crate::docx_text::MAX_DOCX}else{80000};
   let mut raw=Vec::new();File::open(source)?.take((limit+1) as u64).read_to_end(&mut raw)?;
   if raw.len()>limit{return Err("Document exceeds format limit; use Vault for the original".into());}
   let body=if ext=="docx"{crate::docx_text::extract(&raw)?}else{std::str::from_utf8(&raw)?.trim_start_matches('\u{feff}').to_owned()};
   if body.trim().is_empty(){return Err("Empty document".into());}
   let digest=hash(&raw);let id=format!("text-{}",&digest[..32]);
   let tx=self.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
   let mut docs=Self::review_setting(&tx,"knowledge")?;
   let arr=docs.as_array_mut().ok_or("Invalid knowledge")?;
   if let Some(existing)=arr.iter().find(|d|d["id"]==id){
    // A repeat import never overwrites edits or recreates an explicitly removed link.
    // If the existing link still refers to this precise source and version, verify its bytes.
    let fingerprint=doc_key(existing);let links=Self::review_setting(&tx,"knowledge_sources")?;
    if let Some(link)=links.as_array().ok_or("Invalid links")?.iter().find(|r|r["id"]==id&&r["sha256"]==digest&&r["doc_hash"]==fingerprint){
      let fid=link["file_id"].as_i64().ok_or("Invalid linked file")?;
      let found:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM files WHERE id=?1 AND hash=?2)",params![fid,digest],|r|r.get(0))?;
      if !found{return Err("Linked original is missing or changed; review the archive".into())}
      Self::stream_entry_on(&tx,fid,&mut std::io::sink())?;
    }
    return Ok(id)
   }
   let record=serde_json::json!({"id":id,"title":name,"source":format!("ARK Vault / {} / SHA-256 {}{}",name,digest,if ext=="docx"{" / DOCX main body text only"}else{""}),"version":"1.0","text":body,"type":"Не подтверждён"});
   let fingerprint=doc_key(&record);arr.push(record);
   validate_setting("knowledge",&docs)?;let json=serde_json::to_string(&docs)?;if json.len()>2*1024*1024{return Err("Knowledge database limit reached".into());}
   // Import through the same verified deduplicating path; corrupt reused blocks are refused.
   let entry=Self::import_reader(&tx,name,&mut std::io::Cursor::new(&raw))?;
   if entry.hash!=digest{return Err("Original fingerprint mismatch".into())}
   let mut links=Self::review_setting(&tx,"knowledge_sources")?;
   let rows=links.as_array_mut().ok_or("Invalid links")?;
   if rows.iter().any(|r|r["id"]==id){return Err("Existing source link; manual review required".into())}
   rows.push(serde_json::json!({"id":id,"file_id":entry.id,"name":entry.name,"sha256":entry.hash,"doc_hash":fingerprint}));
   Self::store_knowledge_sources(&tx,&links)?;
   tx.execute("INSERT INTO ui_settings(id,value) VALUES('knowledge',?1) ON CONFLICT(id) DO UPDATE SET value=excluded.value",[json])?;
   tx.execute("INSERT INTO journal(date,message) VALUES(strftime('%Y-%m-%dT%H:%M:%fZ','now'),?1)",[format!("TEXT-SOURCE-IMPORT {} {}",id,digest)])?;
   tx.commit()?;Ok(id)
 }


 // Registry is user-authored descriptive data, not an instruction approval mechanism.
 // Source fingerprint is captured from the actual current knowledge record; never from an input assertion.
 pub fn registry_upsert(&self,mut input:Value)->Result<String>{
  let id=text_field(&input,"id",128)?.to_owned();
  let selected=input.get("source_id").and_then(Value::as_str).unwrap_or("unknown").to_owned();
  let docs=self.setting("knowledge")?.unwrap_or_else(||serde_json::json!([]));
  let found=docs.as_array().ok_or("Invalid knowledge")?.iter().find(|d|d["id"]==selected);
  input["source_hash"]=Value::String(found.map(doc_key).unwrap_or_else(||"unknown".into()));
  input["source_id"]=Value::String(found.map(|d|d["id"].as_str().unwrap_or("unknown")).unwrap_or("unknown").to_owned());
  input["source_version"]=Value::String(found.map(|d|d["version"].as_str().unwrap_or("unknown")).unwrap_or("unknown").to_owned());
  input["type"]=Value::String("Не подтверждён".into());
  let mut records=self.setting("registry")?.unwrap_or_else(||serde_json::json!([]));
  let rows=records.as_array_mut().ok_or("Invalid registry")?;
  if let Some(record)=rows.iter_mut().find(|d|d["id"]==id){*record=input;}else{rows.push(input);}
  self.save_setting("registry",&records)?;
  Ok(id)
 }
 pub fn registry_list(&self)->Result<Value>{
  let mut records=self.setting("registry")?.unwrap_or_else(||serde_json::json!([]));
  let docs=self.setting("knowledge")?.unwrap_or_else(||serde_json::json!([]));
  let sources=docs.as_array().ok_or("Invalid knowledge")?;
  for row in records.as_array_mut().ok_or("Invalid registry")?{
   let fingerprint=row["source_hash"].as_str().unwrap_or("unknown");
   let exact=sources.iter().find(|d|doc_key(d)==fingerprint);
   row["resolved_source_id"]=Value::String(exact.and_then(|d|d["id"].as_str()).unwrap_or("unknown").to_string());
   row["source_status"]=Value::String(exact.and_then(|d|d["type"].as_str()).unwrap_or("Не подтверждён").to_string());
  }
  Ok(records)
 }


 // Versioned transfer of one descriptive object, with privacy-preserving defaults.
 // SHA-256 covers the canonical JSON payload; it is integrity checking, not sender authentication.

 fn object_envelope(&self,id:&str,include_source:bool,include_private:bool)->Result<Value>{
  let records=self.setting("registry")?.unwrap_or_else(||serde_json::json!([]));
  let original=records.as_array().ok_or("Invalid registry")?.iter().find(|r|r["id"]==id).ok_or("Unknown object")?;
  // Explicit field allowlist, including nested components, prevents accidental export of auxiliary fields.
  let components:Vec<Value>=original["components"].as_array().ok_or("Invalid components")?.iter().map(|c|serde_json::json!({"code":c["code"],"name":c["name"],"revision":c["revision"]})).collect();
  let record=serde_json::json!({"id":original["id"],"title":original["title"],"model":original["model"],"revision":original["revision"],"serial":if include_private{original["serial"].clone()}else{"unknown".into()},"location":if include_private{original["location"].clone()}else{"unknown".into()},"notes":if include_private{original["notes"].clone()}else{"".into()},"source_id":if include_source{original["source_id"].clone()}else{"unknown".into()},"source_hash":original["source_hash"],"source_version":original["source_version"],"type":"Не подтверждён","components":components});
  let docs=self.setting("knowledge")?.unwrap_or_else(||serde_json::json!([]));let exact=docs.as_array().ok_or("Invalid knowledge")?.iter().find(|d|doc_key(d)==record["source_hash"].as_str().unwrap_or("unknown"));
  let source_status=exact.and_then(|d|d["type"].as_str()).unwrap_or("Не подтверждён");
  let source=if include_source{exact.map(|d|serde_json::json!({"id":d["id"],"title":d["title"],"source":d["source"],"version":d["version"],"text":d["text"],"type":d["type"]}))}else{None};
  let payload=serde_json::json!({"record":record,"source":source,"source_status_at_export":source_status,"private_included":include_private});
  let digest=hash(serde_json::to_string(&payload)?.as_bytes());let env=serde_json::json!({"schema":"ARK-OBJECT-1","payload":payload,"sha256":digest});
  Self::validate_object_packet(&env)?;Ok(env)
 }
 pub fn export_object(&self,id:&str,target:&Path,include_source:bool,include_private:bool)->Result<()>{
  if target.exists(){return Err("Destination exists; refusing to overwrite".into());}
  let bytes=serde_json::to_vec_pretty(&self.object_envelope(id,include_source,include_private)?)?;
  if bytes.len()>512*1024{return Err("Object package too large".into());}
  let mut f=NamedTempFile::new_in(target.parent().ok_or("Invalid target parent")?)?;f.write_all(&bytes)?;f.as_file().sync_all()?;f.persist_noclobber(target)?;Ok(())
 }

 pub fn read_object_packet(path:&Path)->Result<Value>{
  use std::io::Read;let mut data=Vec::new();File::open(path)?.take(512*1024+1).read_to_end(&mut data)?;
  if data.len()>512*1024{return Err("Object package too large".into());}
  let envelope:Value=serde_json::from_slice(&data)?;
  Self::validate_object_packet(&envelope)?;Ok(envelope)
 }
 fn validate_object_packet(envelope:&Value)->Result<()>{
  if envelope["schema"]!="ARK-OBJECT-1"{return Err("Unknown object package schema".into());}
  let payload=envelope.get("payload").ok_or("Missing payload")?;
  let digest=hash(serde_json::to_string(payload)?.as_bytes());
  if envelope["sha256"]!=digest{return Err("Object package integrity check failed".into());}
  let record=payload.get("record").ok_or("Missing object record")?;
  validate_setting("registry",&serde_json::json!([record]))?;
  if !payload["private_included"].is_boolean(){return Err("Missing private-field flag".into());}
  if payload["private_included"]==false&&(record["serial"]!="unknown"||record["location"]!="unknown"||record["notes"]!=""){return Err("Private-field flag does not match data".into());}
  if !payload["source"].is_null(){let d=&payload["source"];validate_setting("knowledge",&serde_json::json!([d]))?;if record["source_hash"]!=doc_key(d){return Err("Source fingerprint mismatch".into());}}
  Ok(())
 }
 pub fn inspect_object_packet(envelope:&Value)->Result<Value>{
  Self::validate_object_packet(envelope)?;
  let p=&envelope["payload"];let r=&p["record"];
  Ok(serde_json::json!({"title":r["title"],"model":r["model"],"revision":r["revision"],"components":r["components"].as_array().map(|a|a.len()).unwrap_or(0),"source_included":!p["source"].is_null(),"private_included":p["private_included"],"source_status_at_export":p["source_status_at_export"],"sha256":envelope["sha256"]}))
 }
 pub fn import_object_packet(&mut self,envelope:&Value)->Result<String>{
  Self::validate_object_packet(envelope)?;
  let payload=&envelope["payload"];let mut record=payload["record"].clone();let digest=envelope["sha256"].as_str().ok_or("Missing digest")?;
  let id=format!("object-{}",&digest[..32]);record["id"]=Value::String(id.clone());record["type"]="Не подтверждён".into();record["source_id"]="unknown".into();
  if let Some(obj)=record.as_object_mut(){obj.remove("resolved_source_id");obj.remove("source_status");}
  let mut records=self.setting("registry")?.unwrap_or_else(||serde_json::json!([]));
  let rows=records.as_array_mut().ok_or("Invalid registry")?;
  if rows.iter().any(|r|r["id"]==id){return Ok(id)}
  rows.push(record);validate_setting("registry",&records)?;
  let reg_json=serde_json::to_string(&records)?;if reg_json.len()>2*1024*1024{return Err("Registry limit reached".into());}
  let source=if payload["source"].is_null(){None}else{Some(serde_json::json!([payload["source"]]))};
  let docs=merge_knowledge(self.setting("knowledge")?,source)?;
  let doc_json=docs.map(|v|serde_json::to_string(&v)).transpose()?;
  if doc_json.as_ref().is_some_and(|s|s.len()>2*1024*1024){return Err("Knowledge limit reached".into());}
  let tx=self.conn.transaction()?;
  tx.execute("INSERT INTO ui_settings(id,value) VALUES('registry',?1) ON CONFLICT(id) DO UPDATE SET value=excluded.value",params![reg_json])?;
  if let Some(value)=doc_json{tx.execute("INSERT INTO ui_settings(id,value) VALUES('knowledge',?1) ON CONFLICT(id) DO UPDATE SET value=excluded.value",params![value])?;}
  tx.commit()?;Ok(id)
 }


 // Portable Noosphere proof: exchange a content inventory and reviewed missing records by files,
 // without a server or network. Integrity is SHA-256, not sender authentication.
 fn sync_envelope(schema:&str,payload:Value)->Result<Value>{
  let digest=hash(serde_json::to_string(&payload)?.as_bytes());Ok(serde_json::json!({"schema":schema,"payload":payload,"sha256":digest}))
 }
 fn sync_validate(envelope:&Value,schema:&str)->Result<()>{
  if envelope["schema"]!=schema{return Err("Unsupported synchronization format".into());}
  let p=envelope.get("payload").ok_or("Missing payload")?;
  if envelope["sha256"]!=hash(serde_json::to_string(p)?.as_bytes()){return Err("Synchronization integrity check failed".into());}
  Ok(())
 }
 fn sync_write(path:&Path,envelope:&Value)->Result<()>{
  if path.exists(){return Err("Destination exists; refusing to overwrite".into());}
  let bytes=serde_json::to_vec_pretty(envelope)?;if bytes.len()>4*1024*1024{return Err("Synchronization file too large".into());}
  let mut f=NamedTempFile::new_in(path.parent().ok_or("Invalid target parent")?)?;f.write_all(&bytes)?;f.as_file().sync_all()?;f.persist_noclobber(path)?;Ok(())
 }
 pub fn sync_read(path:&Path,schema:&str)->Result<Value>{
  use std::io::Read;let mut data=Vec::new();File::open(path)?.take(4*1024*1024+1).read_to_end(&mut data)?;if data.len()>4*1024*1024{return Err("Synchronization file too large".into());}
  let env:Value=serde_json::from_slice(&data)?;Self::sync_validate(&env,schema)?;Ok(env)
 }
 pub fn sync_export_index(&self,path:&Path)->Result<()>{
  let docs=self.setting("knowledge")?.unwrap_or_else(||serde_json::json!([]));
  let mut hashes:Vec<String>=docs.as_array().ok_or("Invalid knowledge")?.iter().map(doc_key).collect();hashes.sort();hashes.dedup();
  let env=Self::sync_envelope("ARK-INDEX-1",serde_json::json!({"hashes":hashes}))?;Self::sync_write(path,&env)
 }
 pub fn sync_candidates(&self,index:&Value)->Result<Value>{
  Self::sync_validate(index,"ARK-INDEX-1")?;
  let hashes=index["payload"]["hashes"].as_array().ok_or("Invalid inventory")?;
  if hashes.len()>10000{return Err("Inventory too large".into());}
  let mut known=std::collections::HashSet::new();for h in hashes{let s=h.as_str().ok_or("Invalid fingerprint")?;if s.len()!=64||!s.bytes().all(|b|b.is_ascii_hexdigit()){return Err("Invalid fingerprint".into());}known.insert(s.to_lowercase());}
  let docs=self.setting("knowledge")?.unwrap_or_else(||serde_json::json!([]));
  let mut ordered:Vec<&Value>=docs.as_array().ok_or("Invalid knowledge")?.iter().collect();ordered.sort_by_key(|d|d["type"]!="Отозван");let mut emitted=std::collections::HashSet::new();let records:Vec<Value>=ordered.into_iter().filter_map(|d|{let h=doc_key(d);if !emitted.insert(h.clone()){return None}let missing=!known.contains(&h);let revoked=d["type"]=="Отозван";if !missing&&!revoked{return None}Some(serde_json::json!({"id":d["id"],"title":d["title"],"source":d["source"],"version":d["version"],"fingerprint":h,"missing":missing,"revoked":revoked,"bytes":d["text"].as_str().unwrap_or("").len()}))}).collect();
  Ok(serde_json::json!({"receiver_known":known.len(),"candidates":records}))
 }
 pub fn sync_export_delta(&self,index:&Value,selected:&[String],path:&Path)->Result<Value>{
  let summary=self.sync_candidates(index)?;let mut seen=std::collections::HashSet::new();
  for id in selected{if !seen.insert(id.clone()){return Err("Duplicate selection".into());}}
  if seen.is_empty(){return Err("Select records to transfer".into());}
  let candidates=summary["candidates"].as_array().ok_or("Invalid candidates")?;
  for id in &seen{if !candidates.iter().any(|d|d["id"]==id.as_str()){return Err("Selection no longer matches inventory".into());}}
  let docs=self.setting("knowledge")?.unwrap_or_else(||serde_json::json!([]));let mut outgoing=Vec::new();
  for d in docs.as_array().ok_or("Invalid knowledge")?{if seen.contains(d["id"].as_str().unwrap_or("")){outgoing.push(serde_json::json!({"fingerprint":doc_key(d),"record":d}));}}
  let env=Self::sync_envelope("ARK-DELTA-1",serde_json::json!({"records":outgoing,"receiver_index":index["sha256"]}))?;Self::sync_write(path,&env)?;
  Ok(serde_json::json!({"records":outgoing.len(),"bytes":std::fs::metadata(path)?.len(),"sha256":env["sha256"]}))
 }
 fn sync_records(delta:&Value)->Result<Vec<Value>>{
  Self::sync_validate(delta,"ARK-DELTA-1")?;
  let records=delta["payload"]["records"].as_array().ok_or("Invalid delta records")?;if records.len()>10000{return Err("Too many records".into());}
  let mut out=Vec::new();let mut seen=std::collections::HashSet::new();for item in records{
   let d=item.get("record").ok_or("Missing record")?;let fingerprint=doc_key(d);
   if item["fingerprint"]!=fingerprint||!seen.insert(fingerprint){return Err("Invalid or duplicate record fingerprint".into());}
   validate_setting("knowledge",&serde_json::json!([d]))?;out.push(d.clone());
  }Ok(out)
 }
 pub fn sync_preview_delta(&self,delta:&Value)->Result<Value>{Self::sync_preview_records(delta,&Self::review_setting(&self.conn,"knowledge")?)} fn sync_preview_records(delta:&Value,local:&Value)->Result<Value>{
  let incoming=Self::sync_records(delta)?;
  let local=local.as_array().ok_or("Invalid knowledge")?;
  let mut missing=0;let mut duplicates=0;let mut revocation=0;let mut conflicts=0;
  let mut items=Vec::new();
  for d in &incoming{
   let key=doc_key(d);let exists=local.iter().any(|x|doc_key(x)==key);let conflict=local.iter().any(|x|x["title"]==d["title"]&&x["source"]==d["source"]&&x["version"]==d["version"]&&doc_key(x)!=key);
   let revoked=d["type"]=="Отозван";if exists{duplicates+=1}else{missing+=1}if conflict{conflicts+=1}if revoked{revocation+=1}
   items.push(serde_json::json!({"title":d["title"],"source":d["source"],"version":d["version"],"fingerprint":key,"already_present":exists,"conflict":conflict,"revocation_advisory":revoked}));
  }
  Ok(serde_json::json!({"missing":missing,"duplicates":duplicates,"conflicts":conflicts,"revocations":revocation,"records":items,"integrity":"verified","sha256":delta["sha256"]}))
 }
 pub fn sync_import_delta(&mut self,delta:&Value)->Result<Value>{self.sync_import_delta_checked(delta,None)} fn sync_import_delta_checked(&mut self,delta:&Value,peer:Option<(&str,&str,&Value)>)->Result<Value>{let tx=self.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;if let Some((fp,_,_))=peer{Self::require_pinned(&tx,fp)?;}
  let local=Self::review_setting(&tx,"knowledge")?;let summary=Self::sync_preview_records(delta,&local)?;if let Some((_,_,expected))=peer{if &summary!=expected{return Err("Receiver evidence changed; preview the signed package again".into());}}let incoming=Self::sync_records(delta)?;
  let docs=merge_knowledge(Some(local),Some(serde_json::json!(incoming)))?.ok_or("Missing delta")?;
  // Notices are explicit evidence only. No untrusted peer can silently change local trust or erase versions.
  let mut notices=Self::review_setting(&tx,"sync_notices")?;
  let list=notices.as_array_mut().ok_or("Invalid sync journal")?;
  let digest=delta["sha256"].as_str().ok_or("Missing delta digest")?;
  for row in summary["records"].as_array().ok_or("Invalid summary")?{
   if row["conflict"]!=true&&row["revocation_advisory"]!=true{continue}
   let key=row["fingerprint"].as_str().ok_or("Missing fingerprint")?;
   let notice_id=format!("notice-{}",&hash(format!("{digest}:{key}").as_bytes())[..32]);
   if !list.iter().any(|n|n["id"]==notice_id){let mut notice=row.clone();notice["id"]=Value::String(notice_id);notice["delta"]=Value::String(digest.to_string());list.push(notice);}
  }
  validate_setting("sync_notices",&notices)?;let docs_json=serde_json::to_string(&docs)?;let notice_json=serde_json::to_string(&notices)?;if docs_json.len()>2*1024*1024||notice_json.len()>2*1024*1024{return Err("Synchronization storage limit reached".into());}
  if let Some((fp,sha,_))=peer{Self::audit_signed(&tx,"arkdelta",fp,sha)?;}for(id,value)in[("knowledge",docs_json),("sync_notices",notice_json)]{tx.execute("INSERT INTO ui_settings(id,value) VALUES(?1,?2) ON CONFLICT(id) DO UPDATE SET value=excluded.value",params![id,value])?;}
  tx.commit()?;Ok(summary)
 }


 // Binary content-addressed transfer pilot. Only explicitly selected files are exported.
 // The receiver's inventory has digests only; digests can still reveal possession of known content.
 pub fn chunk_export_index(&self,path:&Path)->Result<()> {
  let mut q=self.conn.prepare("SELECT hash FROM objects ORDER BY hash LIMIT 40001")?;
  let hashes=q.query_map([],|r|r.get::<_,String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
  if hashes.len()>40000{return Err("Chunk inventory exceeds pilot limit".into());}
  Self::sync_write(path,&Self::sync_envelope("ARK-CHUNKS-1",serde_json::json!({"hashes":hashes}))?)
 }
 fn chunk_index(index:&Value)->Result<std::collections::HashSet<String>>{
  Self::sync_validate(index,"ARK-CHUNKS-1")?;
  let a=index["payload"]["hashes"].as_array().ok_or("Invalid chunk inventory")?;
  if a.len()>40000{return Err("Chunk inventory exceeds pilot limit".into());}
  let mut out=std::collections::HashSet::new();
  for v in a{let h=v.as_str().ok_or("Invalid chunk fingerprint")?;if h.len()!=64||!h.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))||!out.insert(h.to_string()){return Err("Invalid or duplicate chunk fingerprint".into());}}
  Ok(out)
 }
 pub fn chunk_candidates(&self,index:&Value)->Result<Value>{
  let known=Self::chunk_index(index)?;
  let mut list=Vec::new();
  for f in self.list()?.into_iter().take(500){
   let mut q=self.conn.prepare("SELECT DISTINCT o.hash,o.raw_size,length(o.data) FROM manifest m JOIN objects o ON o.hash=m.hash WHERE m.file_id=?1")?;
   let rows=q.query_map([f.id],|r|Ok((r.get::<_,String>(0)?,r.get::<_,u64>(1)?,r.get::<_,u64>(2)?)))?;
   let(mut chunks,mut missing,mut reuse,mut stored)=(0,0,0,0);
   for row in rows{let(h,n,b)=row?;chunks+=1;if known.contains(&h){reuse+=n}else{missing+=1;stored+=b}}
   list.push(serde_json::json!({"id":f.id,"name":f.name,"size":f.size,"chunks":chunks,"missing_chunks":missing,"reused_raw_bytes":reuse,"transfer_payload_bytes":stored}));
  }
  Ok(serde_json::json!({"receiver_known":known.len(),"files":list,"limit_files":500,"limit_file_bytes":512*1024*1024}))
 }
 fn verify_chunk(h:&str,n:usize,codec:&str,data:Vec<u8>)->Result<Vec<u8>>{
  if n==0||n>CHUNK||data.len()>CHUNK{return Err("Invalid chunk size".into());}
  let raw=match codec{"raw"=>data,"zstd"=>zstd::bulk::decompress(&data,n)?,_=>return Err("Unknown block codec".into())};
  if raw.len()!=n||hash(&raw)!=h{return Err("Chunk integrity mismatch".into());}Ok(raw)
 }
 pub fn chunk_export_delta(&self,index:&Value,selected:&[i64],path:&Path)->Result<Value>{
  let known=Self::chunk_index(index)?;
  let chosen:std::collections::HashSet<i64>=selected.iter().copied().collect();
  if chosen.is_empty()||chosen.len()!=selected.len()||chosen.len()>500{return Err("Select one to 500 distinct files".into());}
  if path.exists(){return Err("Destination exists; refusing to overwrite".into());}
  let entries:Vec<_>=self.list()?.into_iter().filter(|f|chosen.contains(&f.id)).collect();
  if entries.len()!=chosen.len(){return Err("Selected file no longer exists".into());}
  let mut logical=0u64;for f in &entries{logical=logical.checked_add(f.size).ok_or("Size overflow")?;self.stream_entry(f.id,&mut std::io::sink())?;}
  if logical>512*1024*1024{return Err("Selected files exceed 512 MiB pilot limit".into());}
  let temp=NamedTempFile::new_in(path.parent().ok_or("Invalid destination")?)?;
  let mut out=Connection::open(temp.path())?;
  out.execute_batch("PRAGMA journal_mode=DELETE; PRAGMA trusted_schema=OFF; CREATE TABLE package_info(kind TEXT NOT NULL); INSERT INTO package_info VALUES('ARK-BITS-1'); CREATE TABLE files(id INTEGER PRIMARY KEY,name TEXT NOT NULL,hash TEXT NOT NULL,size INTEGER NOT NULL); CREATE TABLE manifest(file_id INTEGER NOT NULL,ordinal INTEGER NOT NULL,hash TEXT NOT NULL,PRIMARY KEY(file_id,ordinal)); CREATE TABLE objects(hash TEXT PRIMARY KEY,raw_size INTEGER NOT NULL,codec TEXT NOT NULL,data BLOB NOT NULL);")?;
  let tx=out.transaction()?;let mut unique=std::collections::HashSet::new();let(mut reused,mut payload,mut manifest_count,mut sent)=(0u64,0u64,0usize,0usize);
  for f in &entries{
   tx.execute("INSERT INTO files VALUES(?1,?2,?3,?4)",params![f.id,f.name,f.hash,f.size])?;
   let mut q=self.conn.prepare("SELECT m.ordinal,o.hash,o.raw_size,o.codec,o.data FROM manifest m JOIN objects o ON o.hash=m.hash WHERE m.file_id=?1 ORDER BY m.ordinal")?;let mut rows=q.query([f.id])?;
   while let Some(r)=rows.next()?{
    manifest_count+=1;if manifest_count>4096{return Err("Too many manifest chunks".into());}
    let seq:i64=r.get(0)?;let h:String=r.get(1)?;let n:usize=r.get(2)?;
    tx.execute("INSERT INTO manifest VALUES(?1,?2,?3)",params![f.id,seq,h])?;
    if !unique.insert(h.clone()){continue}
    if known.contains(&h){reused+=n as u64;continue}
    let codec:String=r.get(3)?;let data:Vec<u8>=r.get(4)?;
    payload+=data.len() as u64;if payload>100*1024*1024{return Err("Delta exceeds 100 MiB pilot payload limit".into());}
    tx.execute("INSERT INTO objects VALUES(?1,?2,?3,?4)",params![h,n,codec,data])?;sent+=1;
   }
  }
  tx.commit()?;drop(out);temp.as_file().sync_all()?;temp.persist_noclobber(path)?;
  Ok(serde_json::json!({"files":entries.len(),"logical_bytes":logical,"reused_raw_bytes":reused,"reused_chunks":unique.len()-sent,"sent_chunks":sent,"transfer_payload_bytes":payload,"package_bytes":std::fs::metadata(path)?.len()}))
 }
 fn chunk_open_delta(path:&Path)->Result<Connection>{
  if std::fs::metadata(path)?.len()>128*1024*1024{return Err("Delta exceeds 128 MiB package limit".into());}
  let c=Connection::open_with_flags(path,OpenFlags::SQLITE_OPEN_READ_ONLY|OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
  c.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA query_only=ON; BEGIN;")?;
  let k:String=c.query_row("SELECT kind FROM package_info LIMIT 1",[],|r|r.get(0))?;if k!="ARK-BITS-1"{return Err("Unsupported binary delta".into());}
  for (table,limit) in [("files",500),("manifest",4096),("objects",4096)]{
   let count:i64=c.query_row(&format!("SELECT count(*) FROM (SELECT 1 FROM {table} LIMIT {})",limit+1),[],|r|r.get(0))?;
   if count>limit{return Err("Delta record limit exceeded".into());}
  }
  Ok(c)
 }
 // Fully reconstruct in memory one verified chunk at a time; no files are extracted by name.
 // The same verifier runs inside the final receiver transaction.
 fn chunk_validate_delta(local:&Connection,src:&Connection)->Result<(Vec<Entry>,Value)>{
  let mut q=src.prepare("SELECT id,name,hash,size FROM files ORDER BY id")?;
  let files=q.query_map([],|r|Ok(Entry{id:r.get(0)?,name:r.get(1)?,hash:r.get(2)?,size:r.get(3)?}))?.collect::<rusqlite::Result<Vec<_>>>()?;
  let (mut logical,mut reused,mut stored,mut duplicates)=(0u64,0u64,0u64,0usize);
  let mut supplied=std::collections::HashSet::new();let mut cached=std::collections::HashSet::new();let mut manifest_count=0i64;
  let mut names=Vec::new();
  for f in &files{
   if f.name.is_empty()||f.name.len()>1024||f.name.contains('/')||f.name.contains('\\')||f.name.contains('\0'){return Err("Invalid file name".into());}
   logical=logical.checked_add(f.size).ok_or("Size overflow")?;if logical>512*1024*1024{return Err("Logical file limit exceeded".into());}
   let mut sha=Sha256::new();let mut total=0u64;let mut ordinal=0i64;
   let mut m=src.prepare("SELECT ordinal,hash FROM manifest WHERE file_id=?1 ORDER BY ordinal")?;let mut rows=m.query([f.id])?;
   while let Some(row)=rows.next()?{
    let seq:i64=row.get(0)?;let h:String=row.get(1)?;if seq!=ordinal{return Err("Invalid manifest order".into());}ordinal+=1;manifest_count+=1;
    let read=|c:&Connection|->Result<Option<(usize,String,Vec<u8>)>>{
      let mut s=c.prepare("SELECT raw_size,codec,length(data),data FROM objects WHERE hash=?1")?;let mut rr=s.query([&h])?;
      if let Some(r)=rr.next()?{let n:usize=r.get(0)?;let codec:String=r.get(1)?;let len:usize=r.get(2)?;if len>CHUNK||n>CHUNK{return Err("Invalid chunk length".into());}let data:Vec<u8>=r.get(3)?;Ok(Some((n,codec,data)))}else{Ok(None)}
    };
    let raw=if let Some((n,codec,data))=read(src)?{if supplied.insert(h.clone()){stored+=data.len() as u64;if stored>100*1024*1024{return Err("Payload limit exceeded".into());}}Self::verify_chunk(&h,n,&codec,data)?}
    else if let Some((n,codec,data))=read(local)?{if cached.insert(h.clone()){reused+=n as u64;}Self::verify_chunk(&h,n,&codec,data)?}
    else{return Err("Missing receiver chunk: create a fresh inventory".into());};
    total=total.checked_add(raw.len() as u64).ok_or("Size overflow")?;if total>f.size{return Err("Manifest exceeds claimed size".into());}sha.update(&raw);
   }
   if total!=f.size||format!("{:x}",sha.finalize())!=f.hash{return Err("Reconstructed file digest mismatch".into());}
   let exists:bool=local.query_row("SELECT EXISTS(SELECT 1 FROM files WHERE name=?1 AND hash=?2 AND size=?3)",params![f.name,f.hash,f.size],|r|r.get(0))?;
   if exists{duplicates+=1}names.push(serde_json::json!({"name":f.name,"size":f.size,"sha256":f.hash,"already_present":exists}));
  }
  let n:i64=src.query_row("SELECT count(*) FROM manifest",[],|r|r.get(0))?;let o:i64=src.query_row("SELECT count(*) FROM objects",[],|r|r.get(0))?;
  if n!=manifest_count||o!=supplied.len() as i64{return Err("Orphan manifest or chunk".into());}
  let summary=serde_json::json!({"files":files.len(),"new_files":files.len()-duplicates,"duplicates":duplicates,"logical_bytes":logical,"reused_raw_bytes":reused,"reused_chunks":cached.len(),"sent_chunks":supplied.len(),"transfer_payload_bytes":stored,"names":names,"status":"verified"});
  Ok((files,summary))
 }
 pub fn chunk_preview_delta(&self,path:&Path)->Result<Value>{
  let src=Self::chunk_open_delta(path)?;let(_,mut summary)=Self::chunk_validate_delta(&self.conn,&src)?;
  summary["package_bytes"]=serde_json::json!(std::fs::metadata(path)?.len());Ok(summary)
 }
 pub fn chunk_import_delta(&mut self,path:&Path)->Result<Value>{self.chunk_import_delta_checked(path,None)} fn chunk_import_delta_checked(&mut self,path:&Path,peer:Option<(&str,&str,&Value)>)->Result<Value>{
  let src=Self::chunk_open_delta(path)?;let tx=self.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;if let Some((fp,_,_))=peer{Self::require_pinned(&tx,fp)?;}
  let(files,summary)=Self::chunk_validate_delta(&tx,&src)?;if let Some((fp,sha,expected))=peer{if &summary!=expected{return Err("Receiver file state changed; preview the signed package again".into());}Self::audit_signed(&tx,"arkbits",fp,sha)?;}
  for f in files{
   let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM files WHERE name=?1 AND hash=?2 AND size=?3)",params![f.name,f.hash,f.size],|r|r.get(0))?;
   if exists{continue}
   tx.execute("INSERT INTO files(name,hash,size) VALUES(?1,?2,?3)",params![f.name,f.hash,f.size])?;
   let id=tx.last_insert_rowid();let mut q=src.prepare("SELECT ordinal,hash FROM manifest WHERE file_id=?1 ORDER BY ordinal")?;let mut rows=q.query([f.id])?;
   while let Some(r)=rows.next()?{
    let ordinal:i64=r.get(0)?;let h:String=r.get(1)?;
    let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM objects WHERE hash=?1)",[&h],|r|r.get(0))?;
    if !exists{let(n,codec,data):(usize,String,Vec<u8>)=src.query_row("SELECT raw_size,codec,data FROM objects WHERE hash=?1",[&h],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;tx.execute("INSERT INTO objects VALUES(?1,?2,?3,?4)",params![h,n,codec,data])?;}
    else {
     // If a sender provided a valid copy but the local copy is damaged, refuse rather than preserve corruption.
     let(n,codec,data):(usize,String,Vec<u8>)=tx.query_row("SELECT raw_size,codec,data FROM objects WHERE hash=?1",[&h],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
     Self::verify_chunk(&h,n,&codec,data)?;
    }
    tx.execute("INSERT INTO manifest VALUES(?1,?2,?3)",params![id,ordinal,h])?;
   }
  }
  tx.commit()?;Ok(summary)
 }


 // Local evidence review is not sender authentication or automatic truth selection.
 fn review_setting(c:&Connection,id:&str)->Result<Value>{
  let mut q=c.prepare("SELECT value,length(value) FROM ui_settings WHERE id=?1")?;let mut rows=q.query([id])?;
  if let Some(row)=rows.next()?{let n:usize=row.get(1)?;if n>2*1024*1024{return Err("Setting too large".into());}let raw:String=row.get(0)?;let v:Value=serde_json::from_str(&raw)?;validate_setting(id,&v)?;Ok(v)}
  else{Ok(serde_json::json!([]))}
 }
 fn review_details(notices:&Value,docs:&Value,id:&str)->Result<Value>{
  let notice=notices.as_array().ok_or("Invalid notices")?.iter().find(|n|n["id"]==id).ok_or("Notice not found")?;
  let mut variants=Vec::new();
  for d in docs.as_array().ok_or("Invalid knowledge")?{
   if d["title"]!=notice["title"]||d["source"]!=notice["source"]||d["version"]!=notice["version"]{continue}
   let key=doc_key(d);let mut item=d.clone();item["fingerprint"]=serde_json::json!(key);item["incoming_fingerprint"]=serde_json::json!(notice["fingerprint"]==key);variants.push(item);
  }
  variants.sort_by(|a,b|a["id"].as_str().cmp(&b["id"].as_str()));
  let snapshot=hash(serde_json::to_string(&serde_json::json!({"notice":notice,"variants":variants}))?.as_bytes());
  Ok(serde_json::json!({"notice":notice,"variants":variants,"snapshot":snapshot}))
 }
 pub fn sync_review_details(&self,id:&str)->Result<Value>{
  Self::review_details(&Self::review_setting(&self.conn,"sync_notices")?,&Self::review_setting(&self.conn,"knowledge")?,id)
 }
 pub fn sync_record_review(&mut self,id:&str,snapshot:&str,decision:&str,selected:Option<&str>,reason:&str)->Result<Value>{
  if reason.trim().is_empty()||reason.len()>2000{return Err("A review reason is required, maximum 2000 bytes".into());}
  if !matches!(decision,"keep"|"revoke"){return Err("Unknown review decision".into());}
  let tx=self.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
  let mut notices=Self::review_setting(&tx,"sync_notices")?;let mut docs=Self::review_setting(&tx,"knowledge")?;
  let details=Self::review_details(&notices,&docs,id)?;
  if details["snapshot"]!=snapshot{return Err("Evidence changed; open the review again".into());}
  let variants=details["variants"].as_array().ok_or("Invalid evidence")?;
  let mut evidence=Vec::new();for v in variants{evidence.push(serde_json::json!({"id":v["id"],"fingerprint":v["fingerprint"],"type":v["type"]}));}
  let mut target=Value::Null;
  if decision=="keep" {if selected.is_some(){return Err("Keep decision must not select a record".into());}}
  else {
   let selected=selected.ok_or("Select a local record to revoke")?;
   let v=variants.iter().find(|v|v["id"]==selected).ok_or("Selected record is not in this review")?;
   if v["type"]=="Отозван"{return Err("Record already revoked".into());}
   let d=docs.as_array_mut().ok_or("Invalid knowledge")?.iter_mut().find(|d|d["id"]==selected).ok_or("Missing record")?;
   if doc_key(d)!=v["fingerprint"].as_str().ok_or("Invalid record digest")?{return Err("Selected evidence changed".into());}
   target=serde_json::json!({"id":selected,"fingerprint":v["fingerprint"],"previous_type":d["type"]});
   d["type"]=Value::String("Отозван".into());
  }
  let date:String=tx.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')",[],|r|r.get(0))?;
  let item=notices.as_array_mut().ok_or("Invalid notices")?.iter_mut().find(|n|n["id"]==id).ok_or("Notice not found")?;
  if item.get("reviews").is_none(){item["reviews"]=serde_json::json!([]);}
  let history=item["reviews"].as_array_mut().ok_or("Invalid review history")?;
  if history.len()>=32{return Err("Review history limit reached".into());}
  history.push(serde_json::json!({"decision":decision,"reason":reason.trim(),"date":date,"target":target,"evidence":evidence,"snapshot":snapshot}));
  validate_setting("sync_notices",&notices)?;validate_setting("knowledge",&docs)?;Self::capture_knowledge_history(&tx,&docs)?;
  for (key,value) in [("sync_notices",&notices),("knowledge",&docs)]{
   let raw=serde_json::to_string(value)?;if raw.len()>2*1024*1024{return Err("Review storage limit reached".into());}
   tx.execute("INSERT INTO ui_settings(id,value) VALUES(?1,?2) ON CONFLICT(id) DO UPDATE SET value=excluded.value",params![key,raw])?;
  }
  tx.commit()?;Self::review_details(&notices,&docs,id)
 }


 pub fn peer_keys(&self)->Result<Value>{Ok(self.setting("peer_keys")?.unwrap_or_else(||serde_json::json!([])))}
 pub fn peer_key_status(&self,fingerprint:&str)->Result<String>{let list=self.peer_keys()?;Ok(list.as_array().ok_or("Invalid peer registry")?.iter().find(|p|p["id"]==fingerprint).and_then(|p|p["status"].as_str()).unwrap_or("unknown").to_string())}
 pub fn pin_peer(&mut self,verified:&Value,confirmed:&str,label:&str)->Result<Value>{
  let fingerprint=text_field(verified,"fingerprint",64)?;
  let public=text_field(verified,"public_key",64)?;
  if verified["verified"]!=true||confirmed!=fingerprint||label.trim().is_empty()||label.len()>160{return Err("Compare the verified fingerprint independently and enter a local label".into());}
  // The verification object originates from the native verifier, not from UI-supplied key material.
  let tx=self.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
  let mut list=Self::review_setting(&tx,"peer_keys")?;let rows=list.as_array_mut().ok_or("Invalid peer registry")?;
  if rows.iter().any(|r|r["id"]==fingerprint){return Err("Peer key already registered; revoked keys cannot be silently re-enabled".into());}
  let date:String=tx.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')",[],|r|r.get(0))?;
  rows.push(serde_json::json!({"id":fingerprint,"public_key":public,"label":label.trim(),"date":date,"status":"pinned"}));validate_setting("peer_keys",&list)?;
  let raw=serde_json::to_string(&list)?;if raw.len()>2*1024*1024{return Err("Peer registry limit reached".into());}
  tx.execute("INSERT INTO ui_settings(id,value) VALUES('peer_keys',?1) ON CONFLICT(id) DO UPDATE SET value=excluded.value",[raw])?;tx.commit()?;Ok(list)
 }
 pub fn revoke_peer(&mut self,fingerprint:&str)->Result<Value>{
  let tx=self.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;let mut list=Self::review_setting(&tx,"peer_keys")?;
  let item=list.as_array_mut().ok_or("Invalid registry")?.iter_mut().find(|p|p["id"]==fingerprint).ok_or("Unknown peer key")?;
  if item["status"]=="revoked"{return Err("Peer key already revoked".into());}
  item["status"]="revoked".into();let date:String=tx.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')",[],|r|r.get(0))?;item["date"]=date.into();
  let raw=serde_json::to_string(&list)?;tx.execute("UPDATE ui_settings SET value=?1 WHERE id='peer_keys'",[raw])?;tx.commit()?;Ok(list)
 }


 // Signed receive is a separate known-sender gate; conventional offline imports remain available.
 fn require_pinned(c:&Connection,fingerprint:&str)->Result<()>{
  let peers=Self::review_setting(c,"peer_keys")?;
  if !peers.as_array().ok_or("Invalid peer registry")?.iter().any(|p|p["id"]==fingerprint&&p["status"]=="pinned"){return Err("Sender key is unknown or revoked; verify and pin the key independently first".into());}Ok(())
 }
 pub fn signed_preview(&self,path:&Path,signature:&Path)->Result<Value>{
  let verified=crate::identity::verify(path,signature)?;let fp=verified["fingerprint"].as_str().ok_or("Invalid signature result")?;
  Self::require_pinned(&self.conn,fp)?;
  let summary=match verified["kind"].as_str(){Some("arkdelta")=>self.sync_preview_delta(&Self::sync_read(path,"ARK-DELTA-1")?)?,Some("arkbits")=>self.chunk_preview_delta(path)?,Some("arkcapsule")=>self.capsule_preview(path)?,_=>return Err("Unsupported signed package format".into())};
  Ok(serde_json::json!({"signature":verified,"summary":summary,"sender_status":"pinned"}))
 }
 pub fn signed_confirm(&mut self,path:&Path,signature:&Path,expected:&Value)->Result<Value>{
  let verified=crate::identity::verify(path,signature)?;
  if verified!=expected["signature"]||expected["sender_status"]!="pinned"{return Err("The signed package changed; preview again".into());}
  let fp=verified["fingerprint"].as_str().ok_or("Invalid signature result")?;let sha=verified["sha256"].as_str().ok_or("Invalid package digest")?;
  let mut summary=expected["summary"].clone();
  match verified["kind"].as_str(){
   Some("arkdelta")=>self.sync_import_delta_checked(&Self::sync_read(path,"ARK-DELTA-1")?,Some((fp,sha,&summary))),
   Some("arkbits")=>{summary.as_object_mut().ok_or("Invalid preview summary")?.remove("package_bytes");self.chunk_import_delta_checked(path,Some((fp,sha,&summary)))},
   Some("arkcapsule")=>self.capsule_import_checked(path,Some(&summary),Some((fp,sha))),_=>Err("Unsupported signed package format".into())
  }
 }
 fn audit_signed(c:&Connection,kind:&str,fp:&str,sha:&str)->Result<()>{
  let date:String=c.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')",[],|r|r.get(0))?;
  let message=format!("SIGNED-IMPORT {kind} / sender={fp} / package={sha}");
  c.execute("INSERT INTO journal(date,message) VALUES(?1,?2)",params![date,message])?;Ok(())
 }


 // Verified bounded original GLB bytes for the local viewer. Never fetch linked resources.
 pub fn read_glb(&self,id:i64)->Result<Vec<u8>>{
  let(name,n):(String,u64)=self.conn.query_row("SELECT name,size FROM files WHERE id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?)))?;
  if !name.to_ascii_lowercase().ends_with(".glb")||n<20||n>8*1024*1024{return Err("Select a GLB model up to 8 MiB".into());}
  let mut bytes=Vec::with_capacity(n as usize);self.stream_entry(id,&mut bytes)?;
  if bytes.get(0..4)!=Some(b"glTF")||u32::from_le_bytes(bytes[4..8].try_into()?)!=2||u32::from_le_bytes(bytes[8..12].try_into()?) as usize!=bytes.len(){return Err("Invalid GLB 2.0 header".into());}
  let json_len=u32::from_le_bytes(bytes[12..16].try_into()?) as usize;
  if json_len==0||json_len>bytes.len()-20||bytes.get(16..20)!=Some(b"JSON"){return Err("Invalid GLB JSON chunk".into());}
  Ok(bytes)
 }


 // Source evidence links are local metadata. A verified byte match is not a trust decision.
 fn knowledge_source_state(c:&Connection,link:&Value,docs:&Value)->Result<&'static str>{
  let Some(doc)=docs.as_array().ok_or("Invalid documents")?.iter().find(|d|d["id"]==link["id"]) else{return Ok("missing-document")};
  if link["doc_hash"]!=doc_key(doc){return Ok("stale-revision")}
  let found:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM files WHERE id=?1 AND hash=?2)",params![link["file_id"].as_i64(),link["sha256"].as_str()],|r|r.get(0))?;
  Ok(if found{"available"}else{"missing-original"})
 }
 pub fn knowledge_source_links(&self)->Result<Value>{
  let docs=Self::review_setting(&self.conn,"knowledge")?;let mut links=Self::review_setting(&self.conn,"knowledge_sources")?;
  for row in links.as_array_mut().ok_or("Invalid links")?{row["status"]=Value::String(Self::knowledge_source_state(&self.conn,row,&docs)?.into());}Ok(links)
 }
 fn store_knowledge_sources(c:&Connection,list:&Value)->Result<()>{
  validate_setting("knowledge_sources",list)?;let raw=serde_json::to_string(list)?;
  if raw.len()>2*1024*1024{return Err("Source link registry too large".into())}
  c.execute("INSERT INTO ui_settings(id,value) VALUES('knowledge_sources',?1) ON CONFLICT(id) DO UPDATE SET value=excluded.value",[raw])?;Ok(())
 }
 pub fn knowledge_link_source(&mut self,expected:&Value,file_id:i64,expected_sha:&str)->Result<Value>{
  let tx=self.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
  let docs=Self::review_setting(&tx,"knowledge")?;let id=text_field(expected,"id",128)?;
  let doc=docs.as_array().ok_or("Invalid documents")?.iter().find(|d|d["id"]==id).ok_or("Document missing")?;
  let key=doc_key(doc);if key!=doc_key(expected){return Err("Document revision changed; refresh".into())}
  let(name,sha):(String,String)=tx.query_row("SELECT name,hash FROM files WHERE id=?1",[file_id],|r|Ok((r.get(0)?,r.get(1)?)))?;
  if sha!=expected_sha{return Err("Archived file changed; refresh".into())}
  Self::stream_entry_on(&tx,file_id,&mut std::io::sink())?;
  let item=serde_json::json!({"id":id,"file_id":file_id,"name":name,"sha256":sha,"doc_hash":key});
  let mut list=Self::review_setting(&tx,"knowledge_sources")?;let rows=list.as_array_mut().ok_or("Invalid links")?;
  if let Some(old)=rows.iter_mut().find(|r|r["id"]==id){*old=item;}else{rows.push(item);}
  Self::store_knowledge_sources(&tx,&list)?;tx.execute("INSERT INTO journal(date,message) VALUES(strftime('%Y-%m-%dT%H:%M:%fZ','now'),?1)",[format!("SOURCE-LINK {} {}",id,sha)])?;
  tx.commit()?;self.knowledge_source_links()
 }
 pub fn knowledge_unlink_source(&mut self,id:&str,expected_sha:&str,expected_doc_hash:&str)->Result<Value>{
  let tx=self.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
  let mut list=Self::review_setting(&tx,"knowledge_sources")?;let rows=list.as_array_mut().ok_or("Invalid links")?;
  let index=rows.iter().position(|r|r["id"]==id&&r["sha256"]==expected_sha&&r["doc_hash"]==expected_doc_hash).ok_or("Source link changed; refresh")?;
  rows.remove(index);Self::store_knowledge_sources(&tx,&list)?;tx.commit()?;self.knowledge_source_links()
 }
 pub fn knowledge_restore_source(&mut self,expected:&Value,target:&Path)->Result<()>{
  if target.exists(){return Err("Destination exists; refusing to overwrite".into())}
  let tx=self.conn.transaction()?;
  let docs=Self::review_setting(&tx,"knowledge")?;let links=Self::review_setting(&tx,"knowledge_sources")?;
  let link=links.as_array().ok_or("Invalid links")?.iter().find(|r|r["id"]==expected["id"]).ok_or("Source link missing")?;
  for field in ["sha256","doc_hash","file_id"]{if link[field]!=expected[field]{return Err("Source link changed; refresh".into())}}
  if Self::knowledge_source_state(&tx,link,&docs)?!="available"{return Err("Original or document revision changed".into())}
  let mut out=NamedTempFile::new_in(target.parent().ok_or("Invalid target parent")?)?;
  Self::stream_entry_on(&tx,link["file_id"].as_i64().ok_or("Invalid file")?,&mut out)?;
  out.as_file().sync_all()?;tx.commit()?;out.persist_noclobber(target)?;Ok(())
 }

 // Private local link between a descriptive civil passport and a verified original GLB.
 fn model_link_state(c:&Connection,link:&Value,registry:&Value)->Result<&'static str>{
  let Some(record)=registry.as_array().ok_or("Invalid registry")?.iter().find(|r|r["id"]==link["id"]) else{return Ok("missing-passport")};
  if record["model"]!=link["model"]||record["revision"]!=link["revision"]{return Ok("stale-revision")}
  let fid=link["file_id"].as_i64().ok_or("Invalid linked file")?;let sha=link["sha256"].as_str().ok_or("Invalid linked fingerprint")?;
  let found:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM files WHERE id=?1 AND hash=?2 AND lower(name) LIKE '%.glb')",params![fid,sha],|r|r.get(0))?;
  Ok(if found{"available"}else{"missing-model"})
 }
 pub fn registry_model_links(&self)->Result<Value>{
  let registry=Self::review_setting(&self.conn,"registry")?;let mut links=Self::review_setting(&self.conn,"registry_models")?;
  for row in links.as_array_mut().ok_or("Invalid links")?{row["status"]=Value::String(Self::model_link_state(&self.conn,row,&registry)?.into());}
  Ok(links)
 }
 pub fn registry_link_model(&mut self,record_id:&str,file_id:i64,expected_model:&str,expected_revision:&str)->Result<Value>{
  // Validate exact existing archived bytes before linking. Never derive a revision from geometry.
  self.read_glb(file_id)?;
  let tx=self.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
  let registry=Self::review_setting(&tx,"registry")?;
  let record=registry.as_array().ok_or("Invalid registry")?.iter().find(|r|r["id"]==record_id).ok_or("Passport not found")?;
  if record["model"]!=expected_model||record["revision"]!=expected_revision{return Err("Passport changed; review its revision before linking".into());}
  let(name,sha):(String,String)=tx.query_row("SELECT name,hash FROM files WHERE id=?1",[file_id],|r|Ok((r.get(0)?,r.get(1)?)))?;
  let mut list=Self::review_setting(&tx,"registry_models")?;let rows=list.as_array_mut().ok_or("Invalid model links")?;
  let item=serde_json::json!({"id":record_id,"file_id":file_id,"name":name,"sha256":sha,"model":expected_model,"revision":expected_revision});
  if let Some(old)=rows.iter_mut().find(|r|r["id"]==record_id){*old=item;}else{rows.push(item);}
  validate_setting("registry_models",&list)?;let raw=serde_json::to_string(&list)?;if raw.len()>2*1024*1024{return Err("Model link registry too large".into());}
  tx.execute("INSERT INTO ui_settings(id,value) VALUES('registry_models',?1) ON CONFLICT(id) DO UPDATE SET value=excluded.value",[raw])?;
  tx.commit()?;self.registry_model_links()
 }
 pub fn registry_unlink_model(&mut self,record_id:&str,expected_sha:&str)->Result<Value>{
  let tx=self.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
  let mut list=Self::review_setting(&tx,"registry_models")?;let rows=list.as_array_mut().ok_or("Invalid model links")?;
  let index=rows.iter().position(|r|r["id"]==record_id&&r["sha256"]==expected_sha).ok_or("Link changed; refresh the passport")?;
  rows.remove(index);let raw=serde_json::to_string(&list)?;tx.execute("UPDATE ui_settings SET value=?1 WHERE id='registry_models'",[raw])?;
  tx.commit()?;self.registry_model_links()
 }
 pub fn registry_open_model(&self,record_id:&str)->Result<Value>{
  let rows=self.registry_model_links()?;let link=rows.as_array().ok_or("Invalid model links")?.iter().find(|r|r["id"]==record_id).ok_or("No linked model")?;
  if link["status"]!="available"{return Err("Linked model or passport revision no longer matches".into());}
  let fid=link["file_id"].as_i64().ok_or("Invalid file")?;let bytes=self.read_glb(fid)?;
  if link["sha256"]!=hash(&bytes){return Err("Linked model fingerprint mismatch".into());}
  Ok(link.clone())
 }


 // Portable civil knowledge capsule: descriptive passport, optional exact source, and verified original GLB.
 // Every byte is checked; this container is integrity-only, not an authenticated sender.
 pub fn capsule_export(&self,id:&str,target:&Path,include_source:bool,include_private:bool)->Result<Value>{
  self.capsule_export_profile(id,target,include_source,include_private,false)
 }
 pub fn capsule_export_pocket(&self,id:&str,target:&Path,include_source:bool)->Result<Value>{
  self.capsule_export_profile(id,target,include_source,false,true)
 }
 fn capsule_export_profile(&self,id:&str,target:&Path,include_source:bool,include_private:bool,force_raw:bool)->Result<Value>{
  if target.exists(){return Err("Destination exists; refusing to overwrite".into());}
  let link=self.registry_open_model(id)?;let fid=link["file_id"].as_i64().ok_or("Invalid linked file")?;let raw=self.read_glb(fid)?;
  let sha=hash(&raw);let name=if include_private{link["name"].as_str().ok_or("Missing model name")?.to_string()}else{format!("civil-model-{}.glb",&sha[..12])};
  let (codec,data)=if force_raw{("raw",raw.clone())}else{let compressed=zstd::bulk::compress(&raw,3)?;if compressed.len()<raw.len(){("zstd",compressed)}else{("raw",raw.clone())}};
  let object=self.object_envelope(id,include_source,include_private)?;let payload=serde_json::json!({"object":object,"model":{"name":name,"sha256":sha,"raw_bytes":raw.len(),"codec":codec,"payload_bytes":data.len()}});
  let header=serde_json::json!({"schema":"ARK-CAPSULE-1","payload":payload,"sha256":hash(serde_json::to_string(&payload)?.as_bytes())});
  let h=serde_json::to_vec(&header)?;if h.len()>512*1024{return Err("Capsule manifest too large".into());}
  let mut f=NamedTempFile::new_in(target.parent().ok_or("Invalid target parent")?)?;f.write_all(b"ARKCAPS1")?;f.write_all(&(h.len() as u32).to_le_bytes())?;f.write_all(&h)?;f.write_all(&data)?;f.as_file().sync_all()?;f.persist_noclobber(target)?;
  let (saved,verified,package_sha,package_bytes)=Self::capsule_read_with_digest(target)?;
  if saved["sha256"]!=header["sha256"]||verified!=raw{return Err("Saved capsule integrity mismatch".into())}
  Ok(serde_json::json!({"sha256":header["sha256"],"model_sha256":sha,"model_bytes":raw.len(),"package_bytes":package_bytes,"package_sha256":package_sha,"codec":codec,"source_included":!object["payload"]["source"].is_null(),"private_included":include_private}))
 }
 fn capsule_read(path:&Path)->Result<(Value,Vec<u8>)>{let(h,raw,_,_)=Self::capsule_read_with_digest(path)?;Ok((h,raw))}
 fn capsule_read_with_digest(path:&Path)->Result<(Value,Vec<u8>,String,usize)>{
  use std::io::Read;let mut bytes=Vec::new();File::open(path)?.take(9*1024*1024+1).read_to_end(&mut bytes)?;
  if bytes.len()<12||bytes.len()>9*1024*1024||&bytes[..8]!=b"ARKCAPS1"{return Err("Invalid capsule size or magic".into());}
  let n=u32::from_le_bytes(bytes[8..12].try_into()?) as usize;if n==0||n>512*1024||12+n>bytes.len(){return Err("Invalid capsule manifest length".into());}
  let header:Value=serde_json::from_slice(&bytes[12..12+n])?;let p=&header["payload"];
  if header["schema"]!="ARK-CAPSULE-1"||header["sha256"]!=hash(serde_json::to_string(p)?.as_bytes()){return Err("Capsule manifest integrity mismatch".into());}
  Self::validate_object_packet(&p["object"])?;
  let m=&p["model"];let name=text_field(m,"name",1024)?;if !name.to_ascii_lowercase().ends_with(".glb")||name.contains('/')||name.contains('\\')||name.chars().any(|c|c.is_control()){return Err("Invalid capsule model name".into());}
  let raw_len=m["raw_bytes"].as_u64().ok_or("Invalid model size")? as usize;let data=&bytes[12+n..];
  if raw_len<20||raw_len>8*1024*1024||data.len()>8*1024*1024||m["payload_bytes"]!=data.len(){return Err("Invalid capsule payload size".into());}
  let raw=match m["codec"].as_str(){Some("raw")=>data.to_vec(),Some("zstd")=>zstd::bulk::decompress(data,raw_len)?,_=>return Err("Unsupported capsule codec".into())};
  if raw.len()!=raw_len||m["sha256"]!=hash(&raw){return Err("Capsule original model digest mismatch".into());}
  if &raw[..4]!=b"glTF"||u32::from_le_bytes(raw[4..8].try_into()?)!=2||u32::from_le_bytes(raw[8..12].try_into()?) as usize!=raw.len(){return Err("Invalid original GLB header".into());}
  let j=u32::from_le_bytes(raw[12..16].try_into()?) as usize;if j==0||j>raw.len()-20||&raw[16..20]!=b"JSON"{return Err("Invalid original GLB chunk".into());}
  Ok((header,raw,hash(&bytes),bytes.len()))
 }
 fn capsule_preview_on(c:&Connection,h:&Value)->Result<Value>{
  let p=&h["payload"];let object=&p["object"];let model=&p["model"];let digest=h["sha256"].as_str().ok_or("Missing capsule digest")?;let id=format!("capsule-{}",&digest[..32]);
  let records=Self::review_setting(c,"registry")?;let docs=Self::review_setting(c,"knowledge")?;let duplicate=records.as_array().ok_or("Invalid registry")?.iter().any(|r|r["id"]==id);
  let sha=model["sha256"].as_str().ok_or("Missing model digest")?;
  let known_model:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM files WHERE hash=?1 AND size=?2 AND lower(name) LIKE '%.glb')",params![sha,model["raw_bytes"].as_u64().ok_or("Invalid length")?],|r|r.get(0))?;
  let source=&object["payload"]["source"];let known_source=!source.is_null()&&docs.as_array().ok_or("Invalid knowledge")?.iter().any(|d|doc_key(d)==doc_key(source));
  Ok(serde_json::json!({"passport":Self::inspect_object_packet(object)?,"id":id,"sha256":digest,"model_name":model["name"],"model_sha256":sha,"model_bytes":model["raw_bytes"],"passport_present":duplicate,"model_present":known_model,"source_present":known_source,"integrity":"verified"}))
 }
 pub fn pocket_note_validate(path:&Path,expected_sha:&str,bytes:&[u8])->Result<Value>{
  let (h,_,file_sha,_)=Self::capsule_read_with_digest(path)?;
  let n=crate::pocket_notes::PocketNote::parse(bytes)?;let o=&h["payload"]["object"];
  if h["sha256"]!=expected_sha||h["sha256"]!=n.capsule_manifest_sha256||o["sha256"]!=n.object_sha256||o["payload"]["private_included"]!=false{return Err("Observation does not match the selected non-private capsule".into())}
  let model=h["payload"]["model"]["sha256"].as_str().ok_or("Missing model SHA")?;
  Ok(n.preview(bytes,&file_sha,model,false))
 }
 pub fn pocket_note_preview(&self,path:&Path,expected_sha:&str,bytes:&[u8])->Result<Value>{
  let mut p=Self::pocket_note_validate(path,expected_sha,bytes)?;
  let records=Self::review_setting(&self.conn,"pocket_observations")?;let id=crate::pocket_notes::digest(bytes);
  let rows=records.as_array().ok_or("Invalid observation queue")?;let duplicate=rows.iter().any(|r|r["id"]==id);
  if !duplicate&&rows.len()>=crate::pocket_notes::MAX_RECORDS{return Err("Observation queue capacity exceeded".into())}
  p["already_present"]=duplicate.into();Ok(p)
 }
 pub fn pocket_note_confirm(&mut self,path:&Path,expected_sha:&str,bytes:&[u8],expected:&Value)->Result<Value>{
  let p=self.pocket_note_preview(path,expected_sha,bytes)?;
  if &p!=expected||p["already_present"]!=false{return Err("Observation preview changed or already saved".into())}
  let tx=self.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
  let mut records=Self::review_setting(&tx,"pocket_observations")?;let rows=records.as_array_mut().ok_or("Invalid observation queue")?;
  if rows.len()>=crate::pocket_notes::MAX_RECORDS||rows.iter().any(|r|r["id"]==p["id"]){return Err("Observation queue changed or full".into())}
  let received:String=tx.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')",[],|r|r.get(0))?;
  let r=crate::pocket_notes::PocketRecord::new(bytes,received.clone(),p["capsule_file_sha256"].as_str().ok_or("Missing capsule file SHA")?.to_owned(),p["model_sha256"].as_str().ok_or("Missing model SHA")?.to_owned())?;
  rows.push(serde_json::to_value(&r)?);validate_setting("pocket_observations",&records)?;let json=serde_json::to_string(&records)?;
  if json.len()>2*1024*1024{return Err("Observation queue too large".into())}
  tx.execute("INSERT INTO ui_settings(id,value) VALUES('pocket_observations',?1) ON CONFLICT(id) DO UPDATE SET value=excluded.value",[json])?;
  tx.execute("INSERT INTO journal(date,message) VALUES(?1,?2)",params![received,format!("POCKET-OBSERVATION-PENDING {}",r.id)])?;
  tx.commit()?;r.summary()
 }
 pub fn pocket_note_list(&self)->Result<Value>{
  let records=Self::review_setting(&self.conn,"pocket_observations")?;
  let mut out=Vec::new();for row in records.as_array().ok_or("Invalid observation queue")?{let r:crate::pocket_notes::PocketRecord=serde_json::from_value(row.clone())?;out.push(r.summary()?)}
  Ok(serde_json::json!(out))
 }
 pub fn pocket_review_preview(&self,id:&str,decision:&str,reason:&str)->Result<Value>{
  if !crate::pocket_notes::valid_digest(id){return Err("Invalid observation SHA".into())}
  let records=Self::review_setting(&self.conn,"pocket_observations")?;
  let item=records.as_array().ok_or("Invalid observation queue")?.iter().find(|r|r["id"]==id).ok_or("Observation not found")?;
  let r:crate::pocket_notes::PocketRecord=serde_json::from_value(item.clone())?;r.review_preview(decision,reason)
 }
 pub fn pocket_review_confirm(&mut self,expected:&Value)->Result<Value>{
  let id=expected["id"].as_str().ok_or("Missing observation SHA")?;
  if !crate::pocket_notes::valid_digest(id){return Err("Invalid observation SHA".into())}
  let tx=self.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
  let mut records=Self::review_setting(&tx,"pocket_observations")?;
  let item=records.as_array_mut().ok_or("Invalid observation queue")?.iter_mut().find(|r|r["id"]==id).ok_or("Observation not found")?;
  let mut r:crate::pocket_notes::PocketRecord=serde_json::from_value(item.clone())?;
  let at:String=tx.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')",[],|row|row.get(0))?;
  let result=r.apply_review(expected,&at)?;*item=serde_json::to_value(&r)?;
  validate_setting("pocket_observations",&records)?;let json=serde_json::to_string(&records)?;
  if json.len()>2*1024*1024{return Err("Observation queue too large".into())}
  tx.execute("UPDATE ui_settings SET value=?1 WHERE id='pocket_observations'",[json])?;
  tx.execute("INSERT INTO journal(date,message) VALUES(?1,?2)",params![at,format!("POCKET-REVIEW {} {} {}",r.id,r.status,result["history_head"].as_str().ok_or("Missing review digest")?)])?;
  tx.commit()?;Ok(result)
 }
 pub fn pocket_draft_preview(&self,path:&Path,expected_sha:&str,id:&str,text:&str)->Result<Value>{
  if !crate::pocket_notes::valid_digest(id){return Err("Invalid observation SHA".into())}
  let records=Self::review_setting(&self.conn,"pocket_observations")?;
  let item=records.as_array().ok_or("Invalid observation queue")?.iter().find(|r|r["id"]==id).ok_or("Observation not found")?;
  let r:crate::pocket_notes::PocketRecord=serde_json::from_value(item.clone())?;
  let bytes=r.original()?;let v=Self::pocket_note_validate(path,expected_sha,&bytes)?;
  if v["capsule_file_sha256"]!=r.capsule_file_sha256||v["model_sha256"]!=r.model_sha256{return Err("Exact original capsule required".into())}
  let (_,source_sha)=Self::capsule_extract_content(path,expected_sha,"source")?;
  r.draft_preview(&source_sha,text)
 }
 pub fn pocket_note_original(&self,id:&str)->Result<Vec<u8>>{
  if !crate::pocket_notes::valid_digest(id){return Err("Invalid observation SHA".into())}
  let records=Self::review_setting(&self.conn,"pocket_observations")?;
  let item=records.as_array().ok_or("Invalid observation queue")?.iter().find(|r|r["id"]==id).ok_or("Observation not found")?;
  let r:crate::pocket_notes::PocketRecord=serde_json::from_value(item.clone())?;r.original()
 }
 pub fn capsule_extract_content(path:&Path,expected_sha:&str,kind:&str)->Result<(Vec<u8>,String)>{
  let(h,raw)=Self::capsule_read(path)?;if h["sha256"]!=expected_sha{return Err("Capsule snapshot changed".into())}
  Self::capsule_extracted_verified(h,raw,kind)
 }
 pub fn capsule_shelf_summary(path:&Path)->Result<Value>{
  let(h,_,file_sha,file_bytes)=Self::capsule_read_with_digest(path)?;let p=&h["payload"];let object=&p["object"];let model=&p["model"];
  Ok(serde_json::json!({"passport":Self::inspect_object_packet(object)?,"sha256":h["sha256"],"file_sha256":file_sha,"model_sha256":model["sha256"],"model_bytes":model["raw_bytes"],"package_bytes":file_bytes,"integrity":"VERIFIED_BYTES_ONLY","content_trust":"UNVERIFIED_CONTENT"}))
 }
 pub fn capsule_recovery_receipt(path:&Path)->Result<Vec<u8>>{let(h,raw)=Self::capsule_read(path)?;Ok(Self::capsule_extracted_verified(h,raw,"receipt")?.0)}
 fn capsule_extracted_verified(h:Value,raw:Vec<u8>,kind:&str)->Result<(Vec<u8>,String)>{
  let p=&h["payload"];let object=&p["object"];let source=&object["payload"]["source"];
  let bytes=match kind{
   "model"=>raw,
   "source"=>source["text"].as_str().ok_or("No embedded source text")?.as_bytes().to_vec(),
   "receipt"=>{let text_sha=source["text"].as_str().map(|t|hash(t.as_bytes()));let source_key=if source.is_null(){None}else{Some(doc_key(source))};serde_json::to_vec_pretty(&serde_json::json!({"schema":"ARK-CAPSULE-RECEIPT-1","capsule_manifest_sha256":h["sha256"],"object_sha256":object["sha256"],"model_sha256":p["model"]["sha256"],"model_bytes":p["model"]["raw_bytes"],"source_fingerprint":source_key,"embedded_source_text_sha256":text_sha,"integrity":"VERIFIED_BYTES_ONLY","content_trust":"UNVERIFIED_CONTENT","author_authentication":"NOT_ESTABLISHED_BY_HASH","physical_validation":"NOT_ESTABLISHED"}))?},
   _=>return Err("Unsupported extraction kind".into())
  };let digest=hash(&bytes);Ok((bytes,digest))
 }
 pub fn capsule_read_content(path:&Path,expected_sha:&str)->Result<Value>{
  use base64::Engine;
  let(h,raw)=Self::capsule_read(path)?;if h["sha256"]!=expected_sha{return Err("Capsule snapshot changed".into())}
  let p=&h["payload"];let object=&p["object"]["payload"];let source=&object["source"];let record=&object["record"];
  let readable=if source.is_null(){Value::Null}else{serde_json::json!({"title":source["title"],"source":source["source"],"version":source["version"],"text":source["text"],"fingerprint":doc_key(source)})};
  Ok(serde_json::json!({"capsule_sha256":h["sha256"],"model_sha256":p["model"]["sha256"],"model_bytes":raw.len(),"model_base64":base64::engine::general_purpose::STANDARD.encode(&raw),"source":readable,"components":record["components"],"integrity":"verified","trust":"UNVERIFIED_CONTENT"}))
 }
 pub fn capsule_preview(&self,path:&Path)->Result<Value>{let(h,_)=Self::capsule_read(path)?;let mut preview=Self::capsule_preview_on(&self.conn,&h)?;preview["package_bytes"]=serde_json::json!(std::fs::metadata(path)?.len());Ok(preview)}
 pub fn capsule_import(&mut self,path:&Path,expected:Option<&Value>)->Result<Value>{self.capsule_import_checked(path,expected,None)} fn capsule_import_checked(&mut self,path:&Path,expected:Option<&Value>,peer:Option<(&str,&str)>)->Result<Value>{
  let(h,raw)=Self::capsule_read(path)?;let tx=self.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;if let Some((fp,_))=peer{Self::require_pinned(&tx,fp)?;}
  let mut summary=Self::capsule_preview_on(&tx,&h)?;summary["package_bytes"]=serde_json::json!(std::fs::metadata(path)?.len());
  if let Some(expected)=expected{if expected!=&summary{return Err("Receiver capsule state changed; preview again".into());}}
  if summary["passport_present"]==true{return Ok(summary)}
  let id=summary["id"].as_str().ok_or("Missing ID")?.to_string();let p=&h["payload"];let object=&p["object"]["payload"];let model=&p["model"];
  let mut record=object["record"].clone();record["id"]=Value::String(id.clone());record["type"]="Не подтверждён".into();record["source_id"]="unknown".into();
  if let Some(r)=record.as_object_mut(){r.remove("resolved_source_id");r.remove("source_status");}
  let mut registry=Self::review_setting(&tx,"registry")?;registry.as_array_mut().ok_or("Invalid registry")?.push(record.clone());validate_setting("registry",&registry)?;
  let docs=merge_knowledge(Some(Self::review_setting(&tx,"knowledge")?),if object["source"].is_null(){None}else{Some(serde_json::json!([object["source"]]))})?;
  let sha=model["sha256"].as_str().ok_or("Missing model hash")?;let size=raw.len() as u64;
  let existing:Option<(i64,String)>={let mut q=tx.prepare("SELECT id,name FROM files WHERE hash=?1 AND size=?2 AND lower(name) LIKE '%.glb' ORDER BY id LIMIT 1")?;let mut rows=q.query(params![sha,size])?;if let Some(row)=rows.next()?{Some((row.get(0)?,row.get(1)?))}else{None}};
  let(fid,name)=if let Some((fid,name))=existing{Self::stream_entry_on(&tx,fid,&mut std::io::sink())?;(fid,name)}else{let e=Self::import_reader(&tx,model["name"].as_str().ok_or("Missing model name")?,&mut std::io::Cursor::new(&raw))?;if e.hash!=sha{return Err("Imported GLB mismatch".into());}(e.id,e.name)};
  let mut links=Self::review_setting(&tx,"registry_models")?;links.as_array_mut().ok_or("Invalid model links")?.push(serde_json::json!({"id":id,"file_id":fid,"name":name,"sha256":sha,"model":record["model"],"revision":record["revision"]}));validate_setting("registry_models",&links)?;
  let mut updates=vec![("registry",registry),("registry_models",links)];if let Some(d)=docs{updates.push(("knowledge",d))}
  for(key,value)in updates{let s=serde_json::to_string(&value)?;if s.len()>2*1024*1024{return Err("Capsule exceeds local registry capacity".into());}tx.execute("INSERT INTO ui_settings(id,value) VALUES(?1,?2) ON CONFLICT(id) DO UPDATE SET value=excluded.value",params![key,s])?;}
  if let Some((fp,pkg_sha))=peer{Self::audit_signed(&tx,"arkcapsule",fp,pkg_sha)?;}else{let date:String=tx.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')",[],|r|r.get(0))?;tx.execute("INSERT INTO journal(date,message) VALUES(?1,?2)",params![date,format!("CAPSULE-IMPORT {} / model={}",summary["sha256"].as_str().unwrap_or(""),sha)])?;}tx.commit()?;Ok(summary)
 }


 // Built-in, wholly educational civil sample; no real user archive is read when generating the sample.

 // Original dimensional training reference, independent of user archive.
 pub fn demo_calibration_capsule(target:&Path)->Result<Value>{
  let temp=tempfile::tempdir()?;let model=temp.path().join("CAL-001.glb");std::fs::write(&model,include_bytes!("../../frontend/assets/cal-001.glb"))?;
  let mut v=Vault::open(&temp.path().join("calibration.sqlite"))?;let file=v.import(&model)?;
  v.save_setting("knowledge",&serde_json::json!([{"id":"ARK-CAL-001-SOURCE","title":"CAL-001 — dimensional training reference / Учебный размерный образец","source":"Original ARK authored geometry / R1; nominal, unvalidated","version":"R1","text":include_str!("../../frontend/assets/cal-001-reference.txt"),"type":"Учебный"}]))?;
  v.registry_upsert(serde_json::json!({"id":"ARK-CAL-001-PASSPORT","title":"CAL-001 — dimensional training model / Учебный размерный образец","model":"CAL-001","revision":"R1","serial":"unknown","location":"unknown","notes":"","source_id":"ARK-CAL-001-SOURCE","components":[{"code":"BASE","name":"Base / Основание 60×40×5 mm","revision":"R1"},{"code":"STEP-A","name":"Step A / Ступень A 20×20×10 mm","revision":"R1"},{"code":"STEP-B","name":"Step B / Ступень B 20×20×20 mm","revision":"R1"}]}))?;
  v.registry_link_model("ARK-CAL-001-PASSPORT",file.id,"CAL-001","R1")?;
  v.capsule_export_pocket("ARK-CAL-001-PASSPORT",target,true)
 }
 // Original civilian plain-bearing demonstration; independent of the personal archive.
 pub fn demo_mech_capsule(target:&Path)->Result<Value>{
  let temp=tempfile::tempdir()?;let model=temp.path().join("MECH-001.glb");std::fs::write(&model,include_bytes!("../../frontend/assets/mech-001.glb"))?;
  let mut v=Vault::open(&temp.path().join("mech.sqlite"))?;let file=v.import(&model)?;
  v.save_setting("knowledge",&serde_json::json!([{"id":"ARK-MECH-001-SOURCE","title":"MECH-001 — plain-bearing pivot / Учебный шарнир скольжения / Glidlagerled","source":"Original ARK authored geometry / R1; nominal, unvalidated","version":"R1","text":include_str!("../../frontend/assets/mech-001-reference.txt"),"type":"Учебный"}]))?;
  v.registry_upsert(serde_json::json!({"id":"ARK-MECH-001-PASSPORT","title":"MECH-001 — educational pivot / Учебный шарнир / Utbildningsled","model":"MECH-001","revision":"R1","serial":"unknown","location":"unknown","notes":"","source_id":"ARK-MECH-001-SOURCE","components":[{"code":"SLEEVE","name":"Sleeve / Втулка / Bussning","revision":"R1"},{"code":"PIN","name":"Pin / Ось / Axel","revision":"R1"},{"code":"COLLAR-A","name":"Collar A / Кольцо A / Ring A","revision":"R1"},{"code":"COLLAR-B","name":"Collar B / Кольцо B / Ring B","revision":"R1"}]}))?;
  v.registry_link_model("ARK-MECH-001-PASSPORT",file.id,"MECH-001","R1")?;
  v.capsule_export_pocket("ARK-MECH-001-PASSPORT",target,true)
 }

 pub fn demo_capsule(target:&Path)->Result<Value>{Self::demo_capsule_profile(target,false)}
 pub fn demo_pocket_capsule(target:&Path)->Result<Value>{Self::demo_capsule_profile(target,true)}
 fn demo_capsule_profile(target:&Path,pocket:bool)->Result<Value>{
  let temp=tempfile::tempdir()?;let model=temp.path().join("civil-educational.glb");std::fs::write(&model,include_bytes!("../../frontend/assets/edu-001.glb"))?;
  let mut v=Vault::open(&temp.path().join("demo.sqlite"))?;let file=v.import(&model)?;
  v.save_setting("knowledge",&serde_json::json!([{"id":"ARK-CIVIL-DEMO-1","title":"Civil educational model / Учебный макет","source":"Original ARK educational example","version":"R1","text":"Original static educational GLB, designed for local archive and visual inspection demonstration. Geometry is illustrative, not manufacturer documentation, not engineering instructions, and not approval for real equipment. / Оригинальный статический учебный макет GLB для демонстрации локального архива и визуального просмотра. Геометрия условная; это не документация производителя, не инженерная инструкция и не допуск к обслуживанию оборудования.","type":"Учебный"}]))?;
  v.registry_upsert(serde_json::json!({"id":"ARK-CIVIL-DEMO-PASSPORT","title":"Civil educational model / Учебный макет","model":"EDU-001","revision":"R1","serial":"unknown","location":"unknown","notes":"","source_id":"ARK-CIVIL-DEMO-1","components":[{"code":"BASE","name":"Base / Основание","revision":"R1"},{"code":"COLUMN","name":"Column / Стойка","revision":"R1"},{"code":"PLATE","name":"Plate / Площадка","revision":"R1"}]}))?;
  v.registry_link_model("ARK-CIVIL-DEMO-PASSPORT",file.id,"EDU-001","R1")?;
  if pocket{v.capsule_export_pocket("ARK-CIVIL-DEMO-PASSPORT",target,true)}else{v.capsule_export("ARK-CIVIL-DEMO-PASSPORT",target,true,false)}
 }


 // Read-only integrity audit. No repair, deletion or replacement; complete original content hash per selected file.
 pub fn audit_files(&mut self,selected:Option<&[i64]>)->Result<Value>{
  let start=std::time::Instant::now();
  let tx=self.conn.transaction()?;
  let total_files:usize=tx.query_row("SELECT count(*) FROM files",[],|r|r.get(0))?;let mut entries=Vec::new();
  if let Some(ids)=selected{let chosen:std::collections::HashSet<i64>=ids.iter().copied().collect();if chosen.is_empty()||chosen.len()!=ids.len()||chosen.len()>2000{return Err("Select one to 2000 distinct files".into());}
   let mut sorted=ids.to_vec();sorted.sort_unstable();for id in sorted{let entry=tx.query_row("SELECT id,name,hash,size FROM files WHERE id=?1",[id],|row|Ok(Entry{id:row.get(0)?,name:row.get(1)?,hash:row.get(2)?,size:row.get(3)?}))?;entries.push(entry);}
  }else{if total_files>2000{return Err("Archive exceeds 2000-file audit pilot; select a subset".into());}let mut q=tx.prepare("SELECT id,name,hash,size FROM files ORDER BY id")?;let mut rows=q.query([])?;while let Some(row)=rows.next()?{entries.push(Entry{id:row.get(0)?,name:row.get(1)?,hash:row.get(2)?,size:row.get(3)?});}}
  let missing:i64=tx.query_row("SELECT count(*) FROM manifest m LEFT JOIN objects o ON o.hash=m.hash LEFT JOIN files f ON f.id=m.file_id WHERE o.hash IS NULL OR f.id IS NULL",[],|r|r.get(0))?;
  let unreferenced:i64=tx.query_row("SELECT count(*) FROM objects o WHERE NOT EXISTS(SELECT 1 FROM manifest m WHERE m.hash=o.hash)",[],|r|r.get(0))?;
  let mut verified=0usize;let mut bytes=0u64;let mut records=Vec::new();
  for f in entries{
   bytes=bytes.saturating_add(f.size);
   let outcome=Self::stream_entry_on(&tx,f.id,&mut std::io::sink());let ok=outcome.is_ok();if ok{verified+=1;}
   records.push(serde_json::json!({"id":f.id,"name":f.name,"sha256":f.hash,"size":f.size,"verified":ok,"error":outcome.err().map(|e|e.to_string())}));
  }
  let date:String=tx.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')",[],|r|r.get(0))?;
  let failed=records.len()-verified;tx.commit()?;
  Ok(serde_json::json!({"scope":if selected.is_some(){"selected"}else{"all"},"total_files":total_files,"checked_files":records.len(),"verified_files":verified,"failed_files":failed,"logical_bytes_checked":bytes,"missing_references":missing,"unreferenced_objects":unreferenced,"status":if failed==0&&missing==0{"verified"}else{"issues"},"date":date,"elapsed_ms":start.elapsed().as_millis() as u64,"records":records}))
 }


 // Replace only damaged content-addressed blocks from an explicitly chosen exact independent original.
 // The user-supplied original never changes; plan and confirmation use matching private snapshots.
 fn repair_plan(c:&Connection,id:i64,source:&Path,apply:bool)->Result<Value>{
  let(name,expected,size):(String,String,u64)=c.query_row("SELECT name,hash,size FROM files WHERE id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
  if size>128*1024*1024||std::fs::metadata(source)?.len()!=size{return Err("Independent copy size mismatch or 128 MiB repair limit exceeded".into());}
  let mut manifest=Vec::new();{let mut q=c.prepare("SELECT ordinal,hash FROM manifest WHERE file_id=?1 ORDER BY ordinal LIMIT 1025")?;let mut rows=q.query([id])?;while let Some(r)=rows.next()?{let seq:i64=r.get(0)?;if seq!=manifest.len() as i64{return Err("Damaged manifest; use a verified full backup".into());}manifest.push(r.get::<_,String>(1)?);}}
  if manifest.len()>1024{return Err("Manifest exceeds repair pilot limit".into());}
  let mut reader=BufReader::with_capacity(128*1024,File::open(source)?);let mut raw=Vec::with_capacity(CHUNK);let mut seq=0usize;let mut total=0u64;let mut whole=Sha256::new();let mut seen=std::collections::HashSet::new();let mut damaged=Vec::new();let mut affected=std::collections::HashSet::new();
  loop{let n=next_chunk(&mut reader,&mut raw)?;if n==0{break}total=total.checked_add(n as u64).ok_or("File size overflow")?;if total>size{return Err("Original changed during verification".into());}
   whole.update(&raw[..n]);let h=hash(&raw[..n]);if manifest.get(seq)!=Some(&h){return Err("Independent copy does not match the stored original manifest".into());}seq+=1;
   if !seen.insert(h.clone()){continue}
   let mut state="missing";
   {let mut q=c.prepare("SELECT raw_size,codec,length(data),data FROM objects WHERE hash=?1")?;let mut rows=q.query([&h])?;
    if let Some(r)=rows.next()?{state="corrupt";let n:i64=r.get(0)?;let codec:String=r.get(1)?;let len:i64=r.get(2)?;if n>0&&n<=CHUNK as i64&&len>=0&&len<=CHUNK as i64{let bytes:Vec<u8>=r.get(3)?;if Self::verify_chunk(&h,n as usize,&codec,bytes).is_ok(){state="ok";}}}
   }
   if state=="ok"{continue}
   damaged.push(serde_json::json!({"sha256":h,"state":state,"raw_bytes":n}));
   {let mut q=c.prepare("SELECT DISTINCT file_id FROM manifest WHERE hash=?1")?;let mut rows=q.query([&h])?;while let Some(r)=rows.next()?{affected.insert(r.get::<_,i64>(0)?);if affected.len()>2000{return Err("Too many affected files; use a verified full backup".into());}}}
   if apply{let compressed=zstd::bulk::compress(&raw[..n],3)?;let(codec,data)=if compressed.len()<n{("zstd",compressed)}else{("raw",raw[..n].to_vec())};c.execute("INSERT INTO objects(hash,raw_size,codec,data) VALUES(?1,?2,?3,?4) ON CONFLICT(hash) DO UPDATE SET raw_size=excluded.raw_size,codec=excluded.codec,data=excluded.data",params![h,n,codec,data])?;}
  }
  if seq!=manifest.len()||total!=size||format!("{:x}",whole.finalize())!=expected{return Err("Independent copy is not byte-exact to the archived original".into());}
  damaged.sort_by(|a,b|a["sha256"].as_str().cmp(&b["sha256"].as_str()));let mut affected:Vec<i64>=affected.into_iter().collect();affected.sort_unstable();
  Ok(serde_json::json!({"id":id,"name":name,"sha256":expected,"size":size,"damage":damaged,"damaged_chunks":damaged.len(),"affected_file_ids":affected,"affected_files":affected.len(),"original_verified":true}))
 }
 pub fn repair_preview(&self,id:i64,source:&Path)->Result<Value>{Self::repair_plan(&self.conn,id,source,false)}
 pub fn repair_confirm(&mut self,id:i64,source:&Path,expected:&Value)->Result<Value>{
  let tx=self.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;let plan=Self::repair_plan(&tx,id,source,false)?;
  if &plan!=expected{return Err("Repair state changed; open the independent copy again".into());}
  if plan["damaged_chunks"]==0{return Err("No damaged blocks to repair".into());}
  let applied=Self::repair_plan(&tx,id,source,true)?;if applied!=plan{return Err("Repair plan changed".into());}
  for fid in plan["affected_file_ids"].as_array().ok_or("Invalid affected file list")?{Self::stream_entry_on(&tx,fid.as_i64().ok_or("Invalid affected file ID")?,&mut std::io::sink())?;}
  let date:String=tx.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')",[],|r|r.get(0))?;
  tx.execute("INSERT INTO journal(date,message) VALUES(?1,?2)",params![date,format!("EXACT-REPAIR file={} sha={} blocks={}",id,plan["sha256"].as_str().unwrap_or(""),plan["damaged_chunks"])])?;
  tx.commit()?;let mut result=plan;result["status"]="repaired-verified".into();Ok(result)
 }
 // Used only by the explicitly isolated native smoke test; the command never calls this on user's Vault.
 pub(crate) fn qa_corrupt_repair_fixture(&self,id:i64)->Result<()>{
  let name:String=self.conn.query_row("SELECT name FROM files WHERE id=?1",[id],|r|r.get(0))?;
  if name!="qa-repair-original.bin"{return Err("Invalid QA fixture identity".into());}
  self.conn.execute("UPDATE objects SET data=X'00',codec='raw' WHERE hash IN(SELECT hash FROM manifest WHERE file_id=?1)",[id])?;Ok(())
 }

 pub fn journal_add(&self,date:&str,message:&str)->Result<()>{
  if date.len()>128||message.len()>4096{return Err("Invalid journal entry".into());}
  self.conn.execute("INSERT INTO journal(date,message) VALUES(?1,?2)",params![date,message])?;Ok(())
 }
 pub fn journal_list(&self)->Result<Vec<JournalEntry>>{
  let mut q=self.conn.prepare("SELECT id,date,message FROM journal ORDER BY id DESC LIMIT 10000")?;
  let rows=q.query_map([],|r|Ok(JournalEntry{id:r.get(0)?,date:r.get(1)?,message:r.get(2)?}))?;
  Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
 }
 pub fn list(&self)->Result<Vec<Entry>>{
  let mut q=self.conn.prepare("SELECT id,name,hash,size FROM files ORDER BY id DESC")?;
  let rows=q.query_map([],|r|Ok(Entry{id:r.get(0)?,name:r.get(1)?,hash:r.get(2)?,size:r.get(3)?}))?;
  Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
 }
 pub fn stats(&self)->Result<Stats>{
  let total=self.conn.query_row("SELECT COALESCE(SUM(size),0) FROM files",[],|r|r.get(0))?;
  let (unique,stored)=self.conn.query_row("SELECT COALESCE(SUM(raw_size),0),COALESCE(SUM(length(data)),0) FROM objects",[],|r|Ok((r.get(0)?,r.get(1)?)))?;
  let count:u64=self.conn.query_row("PRAGMA page_count",[],|r|r.get(0))?;
  let page:u64=self.conn.query_row("PRAGMA page_size",[],|r|r.get(0))?;
  Ok(Stats{total,unique,stored,database:count*page})
 }
 pub fn restore(&self,id:i64,target:&Path)->Result<()>{
  if target.exists(){return Err("Destination exists; refusing to overwrite".into());}
  let parent=target.parent().ok_or("Invalid target parent")?;
  let mut out=NamedTempFile::new_in(parent)?;self.stream_entry(id,&mut out)?;
  out.as_file().sync_all()?;out.persist_noclobber(target)?; Ok(())
 }
 fn stream_entry_on<W:Write>(c:&Connection,id:i64,out:&mut W)->Result<()>{
  let (full,expected_size):(String,u64)=c.query_row("SELECT hash,size FROM files WHERE id=?1",params![id],|r|Ok((r.get(0)?,r.get(1)?)))?;
  let mut q=c.prepare("SELECT o.hash,o.raw_size,o.codec,o.data,length(o.data) FROM manifest m JOIN objects o ON o.hash=m.hash WHERE m.file_id=?1 ORDER BY m.ordinal")?;
  let mut rows=q.query(params![id])?; let mut sha=Sha256::new(); let mut total=0_u64;
  while let Some(row)=rows.next()? { let h:String=row.get(0)?;let n:usize=row.get(1)?;let codec:String=row.get(2)?;let stored:usize=row.get(4)?;if stored>CHUNK{return Err("Invalid stored length".into());}let data:Vec<u8>=row.get(3)?;
   if n>CHUNK{return Err("Invalid block length".into());}
   let raw=match codec.as_str(){"raw"=>data,"zstd"=>zstd::bulk::decompress(&data,n)?,_=>return Err("Unknown block codec".into())};
   if raw.len()!=n||hash(&raw)!=h{return Err("Corrupted block".into());}
   sha.update(&raw); out.write_all(&raw)?;total+=n as u64;
  }
  if total!=expected_size||format!("{:x}",sha.finalize())!=full{return Err("File integrity mismatch".into());}
  Ok(())
 }
 fn stream_entry<W:Write>(&self,id:i64,out:&mut W)->Result<()>{Self::stream_entry_on(&self.conn,id,out)}
 fn readonly(path:&Path)->Result<Self>{
  let conn=Connection::open_with_flags(path,OpenFlags::SQLITE_OPEN_READ_ONLY|OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
  conn.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA query_only=ON; BEGIN;")?;
  let version:i64=conn.query_row("PRAGMA user_version",[],|r|r.get(0))?;
  if version!=1{return Err("Unsupported ARK package version".into());}
  Ok(Self{conn})
 }
 fn verify(&self)->Result<()>{
  let bad:i64=self.conn.query_row("SELECT count(*) FROM manifest m LEFT JOIN objects o ON o.hash=m.hash LEFT JOIN files f ON f.id=m.file_id WHERE o.hash IS NULL OR f.id IS NULL",[],|r|r.get(0))?;
  if bad!=0{return Err("Invalid manifest references".into());}
  for f in self.list()?{self.stream_entry(f.id,&mut std::io::sink())?;}
  Ok(())
 }
 pub fn export_package(&self,target:&Path)->Result<()> {
  if target.exists(){return Err("Destination exists; refusing to overwrite".into());}
  let temp=NamedTempFile::new_in(target.parent().ok_or("Invalid target parent")?)?;
  let path=temp.path().to_str().ok_or("Invalid destination encoding")?;
  self.conn.execute("VACUUM INTO ?1",params![path])?;
  // Export only file objects and knowledge; journal, stock and workspace settings are private/local.
  {let copy=Connection::open(temp.path())?;copy.execute_batch("PRAGMA journal_mode=DELETE; PRAGMA secure_delete=ON; DELETE FROM ui_settings WHERE id!='knowledge'; DELETE FROM journal; VACUUM;")?;}
  {let package=Self::readonly(temp.path())?;package.verify()?;}
  temp.as_file().sync_all()?;temp.persist_noclobber(target)?;Ok(())
 }
 pub fn export_workspace_backup(&self,target:&Path)->Result<()>{
  if target.exists(){return Err("Destination exists; refusing to overwrite".into());}
  let temp=NamedTempFile::new_in(target.parent().ok_or("Invalid target parent")?)?;
  let path=temp.path().to_str().ok_or("Invalid destination encoding")?;
  self.conn.execute("VACUUM INTO ?1",params![path])?;
  {let c=Connection::open(temp.path())?;c.execute_batch("PRAGMA journal_mode=DELETE; CREATE TABLE IF NOT EXISTS package_info(kind TEXT NOT NULL); DELETE FROM package_info; INSERT INTO package_info(kind) VALUES('workspace-backup');")?;}
  {let package=Self::readonly(temp.path())?;package.verify()?;}
  temp.as_file().sync_all()?;temp.persist_noclobber(target)?;Ok(())
 }
 pub fn restore_workspace_backup(&mut self,source:&Path)->Result<usize>{
  let src=Self::readonly(source)?;let kind:String=src.conn.query_row("SELECT kind FROM package_info LIMIT 1",[],|r|r.get(0))?;
  if kind!="workspace-backup"{return Err("Not a full workspace backup".into());}
  src.verify()?;
  let entries=src.list()?;
  let mut settings=Vec::new();
  {let mut q=src.conn.prepare("SELECT id,value,length(value) FROM ui_settings ORDER BY id")?;let mut rows=q.query([])?;
   while let Some(row)=rows.next()? {let id:String=row.get(0)?;let len:usize=row.get(2)?;if len>2*1024*1024{return Err("Setting too large".into())}let raw:String=row.get(1)?;let value:Value=serde_json::from_str(&raw)?;validate_setting(&id,&value)?;settings.push((id,raw));}}
  // Only a new or unmodified educational workspace may be restored into. No replacement of users' own records.
  let local_knowledge=self.setting("knowledge")?;
  let demo_only=local_knowledge.as_ref().map(|k|k.as_array().is_some_and(|arr|arr.iter().all(|d| d["type"]=="Учебный"&&["EDU-DOC-01","EDU-DOC-02","EDU-DOC-03"].contains(&d["id"].as_str().unwrap_or(""))))).unwrap_or(true);
  if !demo_only||self.setting("stock")?.is_some()||self.setting("registry")?.as_ref().is_some_and(|v|v.as_array().is_some_and(|r|!r.is_empty()))||self.setting("sync_notices")?.as_ref().is_some_and(|v|v.as_array().is_some_and(|r|!r.is_empty()))||self.setting("peer_keys")?.as_ref().is_some_and(|v|v.as_array().is_some_and(|r|!r.is_empty()))||self.setting("registry_models")?.as_ref().is_some_and(|v|v.as_array().is_some_and(|r|!r.is_empty()))||self.setting("knowledge_sources")?.as_ref().is_some_and(|v|v.as_array().is_some_and(|r|!r.is_empty()))||self.setting("pocket_observations")?.as_ref().is_some_and(|v|v.as_array().is_some_and(|r|!r.is_empty())){return Err("Restore requires a clean workspace; custom records or stock exist".into());}
  let tx=self.conn.transaction()?;
  let n:i64=tx.query_row("SELECT (SELECT count(*) FROM files)+(SELECT count(*) FROM journal)",[],|r|r.get(0))?;
  if n!=0{return Err("Restore requires a clean workspace; current files or journal must not be overwritten".into());}
  for f in &entries{
   tx.execute("INSERT INTO files(id,name,hash,size) VALUES(?1,?2,?3,?4)",params![f.id,f.name,f.hash,f.size])?;
   let mut q=src.conn.prepare("SELECT m.ordinal,o.hash,o.raw_size,o.codec,o.data FROM manifest m JOIN objects o ON o.hash=m.hash WHERE m.file_id=?1 ORDER BY m.ordinal")?;let mut rows=q.query(params![f.id])?;
   while let Some(row)=rows.next()? {let seq:i64=row.get(0)?;let h:String=row.get(1)?;let n:usize=row.get(2)?;let codec:String=row.get(3)?;let data:Vec<u8>=row.get(4)?;
    tx.execute("INSERT OR IGNORE INTO objects(hash,raw_size,codec,data) VALUES(?1,?2,?3,?4)",params![h,n,codec,data])?;
    tx.execute("INSERT INTO manifest(file_id,ordinal,hash) VALUES(?1,?2,?3)",params![f.id,seq,h])?;}
  }
  tx.execute("DELETE FROM ui_settings",[])?;
  for (id,raw) in settings{tx.execute("INSERT INTO ui_settings(id,value) VALUES(?1,?2)",params![id,raw])?;}
  {let mut q=src.conn.prepare("SELECT id,date,message,length(date),length(message) FROM journal ORDER BY id")?;let mut rows=q.query([])?;
   while let Some(row)=rows.next()?{let id:i64=row.get(0)?;let dl:usize=row.get(3)?;let ml:usize=row.get(4)?;if dl>128||ml>4096{return Err("Invalid backup journal entry".into())}let date:String=row.get(1)?;let message:String=row.get(2)?;tx.execute("INSERT INTO journal(id,date,message) VALUES(?1,?2,?3)",params![id,date,message])?;}}
  tx.commit()?;Ok(entries.len())
 }

 pub fn inspect_package(&self,path:&Path)->Result<serde_json::Value>{
   let src=Self::readonly(path)?;
   let tagged:bool=src.conn.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='package_info' AND type='table')",[],|r|r.get(0))?;
   if tagged{let kind:String=src.conn.query_row("SELECT kind FROM package_info LIMIT 1",[],|r|r.get(0))?;if kind=="workspace-backup"{return Err("Full backup is private; use clean workspace restore".into());}}
   src.verify()?;
   let entries=src.list()?;let stats=src.stats()?;
   let incoming=src.setting("knowledge")?.unwrap_or_else(||serde_json::json!([]));
   let local=self.setting("knowledge")?.unwrap_or_else(||serde_json::json!([]));
   let seen:std::collections::HashSet<String>=local.as_array().ok_or("Invalid local knowledge")?.iter().map(doc_key).collect();
   let docs=incoming.as_array().ok_or("Invalid package knowledge")?;
   let new_docs=docs.iter().filter(|d|!seen.contains(&doc_key(d))).count();
   let names:Vec<&str>=entries.iter().take(50).map(|d|d.name.as_str()).collect();
   Ok(serde_json::json!({"files":entries.len(),"logical_bytes":stats.total,"package_bytes":std::fs::metadata(path)?.len(),"documents":docs.len(),"new_documents":new_docs,"names":names,"status":"verified"}))
 }

 pub fn import_package(&mut self,source:&Path)->Result<usize>{
  let src=Self::readonly(source)?;let tagged:bool=src.conn.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='package_info' AND type='table')",[],|r|r.get(0))?;if tagged{let kind:String=src.conn.query_row("SELECT kind FROM package_info LIMIT 1",[],|r|r.get(0))?;if kind=="workspace-backup"{return Err("Full backup is private; use clean workspace restore".into());}}src.verify()?;
  let entries=src.list()?;
  let merged=merge_knowledge(self.setting("knowledge")?,src.setting("knowledge")?)?;
  let tx=self.conn.transaction()?;
  for f in &entries{
   tx.execute("INSERT INTO files(name,hash,size) VALUES(?1,?2,?3)",params![f.name,f.hash,f.size])?;
   let id=tx.last_insert_rowid();
   let mut q=src.conn.prepare("SELECT m.ordinal,o.hash,o.raw_size,o.codec,o.data FROM manifest m JOIN objects o ON o.hash=m.hash WHERE m.file_id=?1 ORDER BY m.ordinal")?;
   let mut rows=q.query(params![f.id])?;
   while let Some(row)=rows.next()? {
    let seq:i64=row.get(0)?;let h:String=row.get(1)?;let n:usize=row.get(2)?;let codec:String=row.get(3)?;let data:Vec<u8>=row.get(4)?;
    tx.execute("INSERT OR IGNORE INTO objects(hash,raw_size,codec,data) VALUES(?1,?2,?3,?4)",params![h,n,codec,data])?;
    tx.execute("INSERT INTO manifest(file_id,ordinal,hash) VALUES(?1,?2,?3)",params![id,seq,h])?;
   }
  }
  if let Some(knowledge)=merged{let value=serde_json::to_string(&knowledge)?;if value.len()>2*1024*1024{return Err("Merged knowledge exceeds limit".into())}tx.execute("INSERT INTO ui_settings(id,value) VALUES('knowledge',?1) ON CONFLICT(id) DO UPDATE SET value=excluded.value",params![value])?;}
  tx.commit()?;Ok(entries.len())
 }
}
#[cfg(test)] mod tests{
 use super::*;
 #[test] fn roundtrip_duplicate_and_no_overwrite(){
  let dir=tempfile::tempdir().unwrap();let src=dir.path().join("source.bin");let dst=dir.path().join("restored.bin");
  let data=vec![42u8;CHUNK+37];std::fs::write(&src,&data).unwrap();
  let mut v=Vault::open(&dir.path().join("vault.sqlite")).unwrap();let a=v.import(&src).unwrap();v.import(&src).unwrap();
  let s=v.stats().unwrap();assert_eq!(s.total,(data.len()*2) as u64);assert!(s.unique<=data.len() as u64);assert!(s.stored<s.unique);
  v.restore(a.id,&dst).unwrap();assert_eq!(std::fs::read(&dst).unwrap(),data);assert!(v.restore(a.id,&dst).is_err());
 }
 #[test] fn corrupt_never_restore(){
  let dir=tempfile::tempdir().unwrap();let src=dir.path().join("source.bin");let dst=dir.path().join("restored.bin");
  std::fs::write(&src,b"exact fixture").unwrap();let mut v=Vault::open(&dir.path().join("vault.sqlite")).unwrap();let a=v.import(&src).unwrap();
  v.conn.execute("UPDATE objects SET data=X'00',codec='raw'",[]).unwrap();assert!(v.restore(a.id,&dst).is_err());assert!(!dst.exists());
 }
 #[test] fn package_roundtrip(){
  let dir=tempfile::tempdir().unwrap();let src=dir.path().join("source.txt");let pack=dir.path().join("backup.arkpack");let dst=dir.path().join("restored.txt");
  std::fs::write(&src,b"knowledge package fixture").unwrap();
  let mut v=Vault::open(&dir.path().join("one.sqlite")).unwrap();v.import(&src).unwrap();v.export_package(&pack).unwrap();
  let mut clean=Vault::open(&dir.path().join("two.sqlite")).unwrap();assert_eq!(clean.import_package(&pack).unwrap(),1);let id=clean.list().unwrap()[0].id;
  clean.restore(id,&dst).unwrap();assert_eq!(std::fs::read(dst).unwrap(),b"knowledge package fixture");
 }
 #[test] fn packages_transfer_knowledge_without_private_stock_or_journal(){
 let dir=tempfile::tempdir().unwrap();let package=dir.path().join("knowledge.arkpack");
 let src=Vault::open(&dir.path().join("source.sqlite")).unwrap();let doc=serde_json::json!([{"id":"doc1","title":"Fixture","source":"Local test","version":"1","text":"Original source","type":"Учебный"}]);
 src.save_setting("knowledge",&doc).unwrap();src.save_setting("stock",&serde_json::json!([{"id":"s1","name":"Local stock","count":9}])).unwrap();src.journal_add("2026-12-24","private fixture").unwrap();src.export_package(&package).unwrap();
 let p=Vault::readonly(&package).unwrap();assert!(p.setting("stock").unwrap().is_none());assert!(p.journal_list().unwrap().is_empty());assert_eq!(p.setting("knowledge").unwrap().unwrap(),doc);
 let mut dst=Vault::open(&dir.path().join("dest.sqlite")).unwrap();dst.save_setting("stock",&serde_json::json!([{"id":"s1","name":"Destination stock","count":4}])).unwrap();
 dst.import_package(&package).unwrap();dst.import_package(&package).unwrap();let k=dst.setting("knowledge").unwrap().unwrap();assert_eq!(k.as_array().unwrap().len(),1);assert_eq!(k[0]["type"],"Не подтверждён (импорт)");assert_eq!(dst.setting("stock").unwrap().unwrap()[0]["count"],4);assert!(dst.journal_list().unwrap().is_empty());
 }
 #[test] fn shifted_stream_reuses_content_blocks(){
  let dir=tempfile::tempdir().unwrap();let orig=dir.path().join("orig.bin");let shifted=dir.path().join("shifted.bin");let restored=dir.path().join("restored.bin");
  let mut seed=0x9b6241ac81df73e5u64;let mut data=vec![0;8*1024*1024];for b in &mut data{seed^=seed<<13;seed^=seed>>7;seed^=seed<<17;*b=seed as u8;}
  let mut prefixed=vec![0x6a;513];prefixed.extend_from_slice(&data);std::fs::write(&orig,&data).unwrap();std::fs::write(&shifted,&prefixed).unwrap();
  let mut v=Vault::open(&dir.path().join("cdc.sqlite")).unwrap();v.import(&orig).unwrap();let file=v.import(&shifted).unwrap();let stats=v.stats().unwrap();assert!(stats.unique<stats.total*9/10,"CDC should reuse blocks: {} vs {}",stats.unique,stats.total);v.restore(file.id,&restored).unwrap();assert_eq!(std::fs::read(restored).unwrap(),prefixed);
 }
 #[test] fn workspace_state_persists(){
  let dir=tempfile::tempdir().unwrap();let path=dir.path().join("vault.sqlite");
  {let v=Vault::open(&path).unwrap();v.save_setting("stock",&serde_json::json!([{"id":"EDU-B01","name":"Основание","count":3}])).unwrap();v.journal_add("2026-12-24T12:00:00Z","test entry").unwrap();}
  let v=Vault::open(&path).unwrap();assert_eq!(v.setting("stock").unwrap().unwrap()[0]["count"],3);assert_eq!(v.journal_list().unwrap()[0].message,"test entry");
  assert!(v.save_setting("unknown",&serde_json::json!(0)).is_err());
 }
 #[test] fn corrupt_package_import_is_atomic(){
 let dir=tempfile::tempdir().unwrap();let src=dir.path().join("source.bin");let pack=dir.path().join("corrupt.arkpack");std::fs::write(&src,b"synthetic knowledge file").unwrap();
 let mut v=Vault::open(&dir.path().join("source.sqlite")).unwrap();v.import(&src).unwrap();v.export_package(&pack).unwrap();
 {let c=Connection::open(&pack).unwrap();c.execute("UPDATE objects SET data=X'00',codec='raw'",[]).unwrap();}
 let mut dst=Vault::open(&dir.path().join("dest.sqlite")).unwrap();dst.import(&src).unwrap();let before=dst.list().unwrap().len();assert!(dst.import_package(&pack).is_err());assert_eq!(dst.list().unwrap().len(),before);
 }
 #[test] fn full_backup_clean_restore_preserves_private_workspace(){
  let dir=tempfile::tempdir().unwrap();let doc=dir.path().join("file.bin");let backup=dir.path().join("workspace.arkbackup");let restored=dir.path().join("restored.bin");
  std::fs::write(&doc,b"workspace original").unwrap();let mut src=Vault::open(&dir.path().join("source.sqlite")).unwrap();let f=src.import(&doc).unwrap();
  let stock=serde_json::json!([{"id":"s1","name":"local stock","count":4}]);src.save_setting("stock",&stock).unwrap();src.save_setting("language",&serde_json::json!("en")).unwrap();src.journal_add("2026-12-24","private fixture").unwrap();src.export_workspace_backup(&backup).unwrap();
  let mut dst=Vault::open(&dir.path().join("new.sqlite")).unwrap();assert_eq!(dst.restore_workspace_backup(&backup).unwrap(),1);assert_eq!(dst.list().unwrap()[0].id,f.id);dst.restore(f.id,&restored).unwrap();assert_eq!(std::fs::read(restored).unwrap(),b"workspace original");assert_eq!(dst.setting("stock").unwrap().unwrap(),stock);assert_eq!(dst.setting("language").unwrap().unwrap(),"en");assert_eq!(dst.journal_list().unwrap()[0].message,"private fixture");
  assert!(dst.restore_workspace_backup(&backup).is_err());assert!(src.import_package(&backup).is_err());
 }


 #[test] fn text_import_and_fts5_search(){
  let dir=tempfile::tempdir().unwrap();let source=dir.path().join("observation.txt");let restored=dir.path().join("restored.txt");
  let raw="Лунная станция хранит научные наблюдения. Swedish: Måne och vatten. Revision EDU-01.".as_bytes();
  std::fs::write(&source,raw).unwrap();let mut v=Vault::open(&dir.path().join("search.sqlite")).unwrap();
  let id=v.import_text_document(&source).unwrap();assert_eq!(v.import_text_document(&source).unwrap(),id);assert_eq!(v.list().unwrap().len(),1);
  assert_eq!(v.setting("knowledge").unwrap().unwrap()[0]["type"],"Не подтверждён");
  assert_eq!(v.search_knowledge("станц наблюд").unwrap(),vec![id.clone()]);
  assert_eq!(v.search_knowledge("måne vatten").unwrap(),vec![id.clone()]);
  assert_eq!(v.search_knowledge("EDU-01").unwrap(),vec![id]);
  assert!(v.search_knowledge("not found").unwrap().is_empty());
  assert!(v.search_knowledge("\" OR *").is_ok());
  let entry=&v.list().unwrap()[0];v.restore(entry.id,&restored).unwrap();assert_eq!(std::fs::read(restored).unwrap(),raw);
  let invalid=dir.path().join("bad.txt");std::fs::write(&invalid,[0xff,0x80]).unwrap();assert!(v.import_text_document(&invalid).is_err());assert_eq!(v.list().unwrap().len(),1);
 }


 #[test] fn package_inspection_is_read_only(){
  let dir=tempfile::tempdir().unwrap();let f=dir.path().join("notes.txt");let pack=dir.path().join("knowledge.arkpack");
  std::fs::write(&f,b"sample educational notes").unwrap();let mut src=Vault::open(&dir.path().join("src.sqlite")).unwrap();src.import_text_document(&f).unwrap();src.export_package(&pack).unwrap();
  let mut dst=Vault::open(&dir.path().join("dst.sqlite")).unwrap();let summary=dst.inspect_package(&pack).unwrap();
  assert_eq!(summary["files"],1);assert_eq!(summary["documents"],1);assert_eq!(summary["new_documents"],1);assert!(dst.list().unwrap().is_empty());assert!(dst.setting("knowledge").unwrap().is_none());
  dst.import_package(&pack).unwrap();assert_eq!(dst.inspect_package(&pack).unwrap()["new_documents"],0);
  let broken=dir.path().join("bad.arkpack");std::fs::write(&broken,b"invalid package").unwrap();assert!(dst.inspect_package(&broken).is_err());assert_eq!(dst.list().unwrap().len(),1);
 }


 #[test] fn registry_persists_and_resolves_exact_source(){
  let dir=tempfile::tempdir().unwrap();let path=dir.path().join("registry.sqlite");let v=Vault::open(&path).unwrap();
  let d=serde_json::json!([{"id":"s1","title":"Fixture source","source":"Local test","version":"1","text":"Original evidence","type":"Учебный"}]);
  v.save_setting("knowledge",&d).unwrap();
  let input=serde_json::json!({"id":"own-1","title":"Educational object","model":"TEST-A","revision":"R1","serial":"001","location":"Lab","notes":"Original descriptive record","source_id":"s1","source_hash":"forged","source_version":"99","type":"Учебный","components":[{"code":"P1","name":"Panel","revision":"R1"}]});
  assert_eq!(v.registry_upsert(input).unwrap(),"own-1");let result=v.registry_list().unwrap();
  assert_eq!(result[0]["type"],"Не подтверждён");assert_eq!(result[0]["source_version"],"1");assert_eq!(result[0]["source_status"],"Учебный");
  drop(v);let v=Vault::open(&path).unwrap();assert_eq!(v.registry_list().unwrap()[0]["components"][0]["code"],"P1");
  let mut revoked=d.clone();revoked[0]["type"]="Отозван".into();v.save_setting("knowledge",&revoked).unwrap();assert_eq!(v.registry_list().unwrap()[0]["source_status"],"Отозван");
  revoked[0]["text"]="Changed evidence".into();v.save_setting("knowledge",&revoked).unwrap();assert_eq!(v.registry_list().unwrap()[0]["resolved_source_id"],"unknown");
  let backup=dir.path().join("private.arkbackup");v.export_workspace_backup(&backup).unwrap();
  let pack=dir.path().join("public.arkpack");v.export_package(&pack).unwrap();assert!(Vault::readonly(&pack).unwrap().setting("registry").unwrap().is_none());
  let mut fresh=Vault::open(&dir.path().join("restore.sqlite")).unwrap();fresh.restore_workspace_backup(&backup).unwrap();assert_eq!(fresh.setting("registry").unwrap(),v.setting("registry").unwrap());
  assert!(fresh.restore_workspace_backup(&backup).is_err());
 }


 #[test] #[ignore="explicit local synthetic benchmark"] fn mixed_corpus_benchmark(){
  use std::time::Instant;
  let root=std::env::var_os("ARK_BENCH_DIR").expect("Explicit benchmark directory");let root=Path::new(&root);std::fs::create_dir_all(root).unwrap();
  let dir=tempfile::tempdir().unwrap();
  let corpus=dir.path().join("corpus");std::fs::create_dir(&corpus).unwrap();
  let put=|name:&str,data:&[u8]|std::fs::write(corpus.join(name),data).unwrap();
  let mut csv=String::from("index,temp_C,pressure_kPa,measurement\n");
  for i in 0..18000{csv.push_str(&format!("{},{:.3},{:.3},synthetic calibration row\n",i,18.0+(i%137) as f64/100.0,98.0+(i%97) as f64/100.0));}
  put("observations.csv",csv.as_bytes());
  put("observations-copy.csv",csv.as_bytes());
  put("reference.txt","ARK synthetic educational documentation: autonomous archive, source revision, exact recovery.\n".repeat(15000).as_bytes());
  let mut raw=vec![0u8;4*1024*1024];let mut x=0x9b6241ac81df73e5u64;for b in &mut raw{x^=x<<13;x^=x>>7;x^=x<<17;*b=x as u8}
  put("entropy.bin",&raw);
  let mut revision=vec![0x6a;513];revision.extend_from_slice(&raw);revision[1000000]=0x42;put("entropy-revision.bin",&revision);
  put("education.glb",include_bytes!("../../frontend/assets/edu-001.glb"));
  let compressed=zstd::bulk::compress(&raw,3).unwrap();put("already-compressed.zst",&compressed);
  let mut names:Vec<_>=std::fs::read_dir(&corpus).unwrap().map(|e|e.unwrap().path()).collect();names.sort();
  let start=Instant::now();let mut vault=Vault::open(&dir.path().join("bench.sqlite")).unwrap();for f in &names{vault.import(f).unwrap();}let import_ms=start.elapsed().as_millis() as u64;
  let stats=vault.stats().unwrap();let pack=dir.path().join("mixed.arkpack");let start=Instant::now();vault.export_package(&pack).unwrap();let pack_ms=start.elapsed().as_millis() as u64;
  let restored_dir=dir.path().join("restored");std::fs::create_dir(&restored_dir).unwrap();let start=Instant::now();let mut new=Vault::open(&dir.path().join("destination.sqlite")).unwrap();assert_eq!(new.import_package(&pack).unwrap(),names.len());for f in new.list().unwrap(){let dst=restored_dir.join(&f.name);new.restore(f.id,&dst).unwrap();assert_eq!(std::fs::read(dst).unwrap(),std::fs::read(corpus.join(f.name)).unwrap());}let restore_ms=start.elapsed().as_millis() as u64;
  // A serial archive records count, file names and lengths, then one Zstd stream.
  let mut stream=Vec::new();stream.extend_from_slice(&(names.len() as u32).to_le_bytes());for path in &names{let name=path.file_name().unwrap().to_str().unwrap().as_bytes();let data=std::fs::read(path).unwrap();stream.extend_from_slice(&(name.len() as u32).to_le_bytes());stream.extend_from_slice(name);stream.extend_from_slice(&(data.len() as u64).to_le_bytes());stream.extend_from_slice(&data)}
  let start=Instant::now();let single=zstd::stream::encode_all(stream.as_slice(),3).unwrap();let zstd_ms=start.elapsed().as_millis() as u64;assert_eq!(zstd::stream::decode_all(single.as_slice()).unwrap(),stream);
  let zstd_path=root.join("mixed.zst");std::fs::write(&zstd_path,&single).unwrap();
  let result_files=root.join("corpus");std::fs::create_dir_all(&result_files).unwrap();for f in &names{std::fs::copy(f,result_files.join(f.file_name().unwrap())).unwrap();}
  let bytes=std::fs::metadata(&pack).unwrap().len();std::fs::copy(&pack,root.join("mixed.arkpack")).unwrap();
  let result=serde_json::json!({"status":"PASS","synthetic_only":true,"file_count":names.len(),"logical_bytes":stats.total,"unique_bytes":stats.unique,"compressed_payload_bytes":stats.stored,"arkpack_bytes":bytes,"zstd_archive_bytes":single.len(),"import_ms":import_ms,"pack_ms":pack_ms,"restore_ms":restore_ms,"zstd_ms":zstd_ms,"note":"All seven restored files compared byte-for-byte; Zstd archive includes filename and size; ZIP comparison runs separately. Corpus deliberately mixes duplicates, shifted revisions, text, table, a GLB, pseudorandom and already compressed data. Not a real-world universal compression ratio."});
  std::fs::write(root.join("result.json"),serde_json::to_string_pretty(&result).unwrap()).unwrap();println!("{}",result);
 }


 #[test] fn selected_passport_portability(){
  let dir=tempfile::tempdir().unwrap();let src=Vault::open(&dir.path().join("src.sqlite")).unwrap();
  let docs=serde_json::json!([{"id":"s","title":"Test source","source":"Local test","version":"2","text":"Original evidence","type":"Учебный"}]);
  src.save_setting("knowledge",&docs).unwrap();
  let input=serde_json::json!({"id":"own","title":"Training object","model":"TEST","revision":"R2","serial":"private-serial","location":"private-location","notes":"private notes","source_id":"s","components":[{"code":"C1","name":"Panel","revision":"R1"}]});
  src.registry_upsert(input).unwrap();
  let pubpack=dir.path().join("redacted.arkobject");src.export_object("own",&pubpack,false,false).unwrap();
  let p=Vault::read_object_packet(&pubpack).unwrap();assert_eq!(p["payload"]["record"]["serial"],"unknown");assert_eq!(p["payload"]["record"]["notes"],"");assert!(p["payload"]["source"].is_null());
  let mut target=Vault::open(&dir.path().join("target.sqlite")).unwrap();let preview=Vault::inspect_object_packet(&p).unwrap();assert_eq!(preview["components"],1);assert!(target.setting("registry").unwrap().is_none());
  let imported=target.import_object_packet(&p).unwrap();assert_eq!(target.import_object_packet(&p).unwrap(),imported);assert_eq!(target.registry_list().unwrap().as_array().unwrap().len(),1);assert_eq!(target.registry_list().unwrap()[0]["resolved_source_id"],"unknown");
  let full=dir.path().join("full.arkobject");src.export_object("own",&full,true,true).unwrap();let p=Vault::read_object_packet(&full).unwrap();target.import_object_packet(&p).unwrap();let rows=target.registry_list().unwrap();assert_eq!(rows.as_array().unwrap().len(),2);assert!(rows.as_array().unwrap().iter().any(|r|r["serial"]=="private-serial"&&r["source_status"]=="Не подтверждён (импорт)"));
  let mut damaged=p.clone();damaged["payload"]["record"]["model"]="tampered".into();assert!(target.import_object_packet(&damaged).is_err());assert_eq!(target.registry_list().unwrap().as_array().unwrap().len(),2);
  assert!(src.export_object("own",&full,true,true).is_err());
 }


 #[test] fn noosphere_actual_three_vault_delta(){
  let dir=tempfile::tempdir().unwrap();
  let a=Vault::open(&dir.path().join("a.sqlite")).unwrap();let mut b=Vault::open(&dir.path().join("b.sqlite")).unwrap();let mut c=Vault::open(&dir.path().join("c.sqlite")).unwrap();
  let shared=serde_json::json!({"id":"common","title":"Shared","source":"Local test","version":"1","text":"Common","type":"Учебный"});
  let conflict_a=serde_json::json!({"id":"a1","title":"Observation","source":"Lab","version":"2","text":"Measurement A","type":"Учебный"});
  let conflict_b=serde_json::json!({"id":"b1","title":"Observation","source":"Lab","version":"2","text":"Measurement B","type":"Учебный"});
  let mut revoked=shared.clone();revoked["type"]="Отозван".into();
  a.save_setting("knowledge",&serde_json::json!([revoked,conflict_a])).unwrap();
  b.save_setting("knowledge",&serde_json::json!([shared,conflict_b])).unwrap();
  let index=dir.path().join("B.arkindex");b.sync_export_index(&index).unwrap();let idx=Vault::sync_read(&index,"ARK-INDEX-1").unwrap();
  let cand=a.sync_candidates(&idx).unwrap();assert_eq!(cand["candidates"].as_array().unwrap().len(),2);
  let delta=dir.path().join("AB.arkdelta");a.sync_export_delta(&idx,&["a1".into(),"common".into()],&delta).unwrap();
  let packet=Vault::sync_read(&delta,"ARK-DELTA-1").unwrap();let preview=b.sync_preview_delta(&packet).unwrap();
  assert_eq!(preview["missing"],1);assert_eq!(preview["duplicates"],1);assert_eq!(preview["conflicts"],1);assert_eq!(preview["revocations"],1);
  assert_eq!(b.setting("knowledge").unwrap().unwrap().as_array().unwrap().len(),2);
  b.sync_import_delta(&packet).unwrap();b.sync_import_delta(&packet).unwrap();let docs=b.setting("knowledge").unwrap().unwrap();
  assert_eq!(docs.as_array().unwrap().len(),3);assert_eq!(docs[0]["type"],"Учебный");assert_eq!(docs[2]["type"],"Не подтверждён (импорт)");
  assert_eq!(b.setting("sync_notices").unwrap().unwrap().as_array().unwrap().len(),2);
  let mut bad=packet.clone();bad["payload"]["records"][0]["record"]["text"]="damaged".into();assert!(b.sync_import_delta(&bad).is_err());
  let ci=dir.path().join("C.arkindex");c.sync_export_index(&ci).unwrap();let inv=Vault::sync_read(&ci,"ARK-INDEX-1").unwrap();let list=b.sync_candidates(&inv).unwrap();let ids=list["candidates"].as_array().unwrap().iter().map(|x|x["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
  let bc=dir.path().join("BC.arkdelta");b.sync_export_delta(&inv,&ids,&bc).unwrap();c.sync_import_delta(&Vault::sync_read(&bc,"ARK-DELTA-1").unwrap()).unwrap();assert_eq!(c.setting("knowledge").unwrap().unwrap().as_array().unwrap().len(),3);
  assert!(c.setting("registry").unwrap().is_none());
 }


 #[test] fn actual_binary_delta_three_independent_vaults(){
  let dir=tempfile::tempdir().unwrap();let p=dir.path();
  let mut a=Vault::open(&p.join("binary-a.db")).unwrap();let mut b=Vault::open(&p.join("binary-b.db")).unwrap();let mut c=Vault::open(&p.join("binary-c.db")).unwrap();
  // Fixed pseudo-random fixture is intentionally difficult to compress. Receiver already has its first blocks.
  let mut x=0x70b33aa5u32;let mut base=vec![0u8;6*1024*1024];for byte in &mut base{x^=x<<13;x^=x>>17;x^=x<<5;*byte=x as u8;}
  let mut update=base.clone();update.extend_from_slice(b"new revision of educational archive");
  let old_path=p.join("revision-old.bin");let new_path=p.join("revision-new.bin");std::fs::write(&old_path,&base).unwrap();std::fs::write(&new_path,&update).unwrap();
  let old_a=a.import(&old_path).unwrap();let change=a.import(&new_path).unwrap();b.import(&old_path).unwrap();c.import(&old_path).unwrap();
  a.save_setting("language",&serde_json::json!("sv")).unwrap();
  let idx_path=p.join("b.arkchunks");b.chunk_export_index(&idx_path).unwrap();let idx=Vault::sync_read(&idx_path,"ARK-CHUNKS-1").unwrap();
  let delta=p.join("update.arkbits");let sent=a.chunk_export_delta(&idx,&[change.id],&delta).unwrap();
  assert!(sent["reused_raw_bytes"].as_u64().unwrap()>1024*1024);
  assert!(sent["package_bytes"].as_u64().unwrap() < update.len() as u64);
  assert!(a.chunk_export_delta(&idx,&[old_a.id],&delta).is_err());
  assert_eq!(b.chunk_preview_delta(&delta).unwrap()["new_files"],1);
  assert_eq!(b.list().unwrap().len(),1);assert_eq!(b.chunk_import_delta(&delta).unwrap()["new_files"],1);
  assert_eq!(b.chunk_import_delta(&delta).unwrap()["new_files"],0);assert_eq!(b.list().unwrap().len(),2);
  let e=b.list().unwrap().into_iter().find(|f|f.name=="revision-new.bin").unwrap();b.restore(e.id,&p.join("restored-b.bin")).unwrap();assert_eq!(std::fs::read(p.join("restored-b.bin")).unwrap(),update);
  assert!(b.setting("language").unwrap().is_none());
  let ci=p.join("c.arkchunks");c.chunk_export_index(&ci).unwrap();let ci=Vault::sync_read(&ci,"ARK-CHUNKS-1").unwrap();let bc=p.join("bc.arkbits");b.chunk_export_delta(&ci,&[e.id],&bc).unwrap();
  c.chunk_import_delta(&bc).unwrap();let e=c.list().unwrap().into_iter().find(|f|f.name=="revision-new.bin").unwrap();c.restore(e.id,&p.join("restored-c.bin")).unwrap();assert_eq!(std::fs::read(p.join("restored-c.bin")).unwrap(),update);
  let mut d=Vault::open(&p.join("binary-d.db")).unwrap();assert!(d.chunk_import_delta(&delta).is_err());assert!(d.list().unwrap().is_empty());
  let broken=p.join("broken.arkbits");std::fs::copy(&delta,&broken).unwrap();Connection::open(&broken).unwrap().execute("UPDATE objects SET data=X'00',codec='raw'",[]).unwrap();
  let mut fresh=Vault::open(&p.join("fresh.db")).unwrap();fresh.import(&old_path).unwrap();assert!(fresh.chunk_import_delta(&broken).is_err());assert_eq!(fresh.list().unwrap().len(),1);
  println!("ARK_BINARY_DELTA {}",sent);
 }


 #[test] fn noosphere_evidence_review_atomic_and_local(){
  let dir=tempfile::tempdir().unwrap();let p=dir.path();
  let a=Vault::open(&p.join("review-a.sqlite")).unwrap();let mut b=Vault::open(&p.join("review-b.sqlite")).unwrap();
  let lhs=serde_json::json!({"id":"local","title":"Civil observation","source":"Laboratory","version":"R1","text":"Local test result","type":"Учебный"});
  let rhs=serde_json::json!({"id":"remote","title":"Civil observation","source":"Laboratory","version":"R1","text":"Other test result","type":"Отозван"});
  b.save_setting("knowledge",&serde_json::json!([lhs])).unwrap();a.save_setting("knowledge",&serde_json::json!([rhs])).unwrap();
  let ip=p.join("review.arkindex");b.sync_export_index(&ip).unwrap();let idx=Vault::sync_read(&ip,"ARK-INDEX-1").unwrap();
  let dp=p.join("review.arkdelta");a.sync_export_delta(&idx,&["remote".to_string()],&dp).unwrap();let delta=Vault::sync_read(&dp,"ARK-DELTA-1").unwrap();b.sync_import_delta(&delta).unwrap();
  let notices=b.setting("sync_notices").unwrap().unwrap();let id=notices[0]["id"].as_str().unwrap();
  let evidence=b.sync_review_details(id).unwrap();let snap=evidence["snapshot"].as_str().unwrap();
  assert_eq!(evidence["variants"].as_array().unwrap().len(),2);assert_eq!(evidence["variants"][0]["text"],"Local test result");
  assert!(b.sync_record_review(id,snap,"revoke",Some("unrelated"),"reason").is_err());
  assert!(b.sync_record_review(id,snap,"keep",None,"").is_err());
  let keep=b.sync_record_review(id,snap,"keep",None,"Preserve both observations").unwrap();
  assert_eq!(keep["notice"]["reviews"][0]["decision"],"keep");
  assert!(b.sync_record_review(id,snap,"revoke",Some("local"),"stale snapshot").is_err());
  let new_snap=keep["snapshot"].as_str().unwrap();
  let reviewed=b.sync_record_review(id,new_snap,"revoke",Some("local"),"Locally withdrawn after human review").unwrap();
  assert_eq!(reviewed["variants"][0]["type"],"Отозван");assert_eq!(reviewed["variants"][0]["text"],"Local test result");
  assert_eq!(reviewed["variants"][1]["type"],"Не подтверждён (импорт)");
  assert_eq!(reviewed["notice"]["reviews"].as_array().unwrap().len(),2);
  let local_history=b.knowledge_history_list("local").unwrap();assert_eq!(local_history.as_array().unwrap().len(),1);assert_eq!(local_history[0]["before"],lhs);assert_eq!(local_history[0]["after_sha256"],history_digest(&b.setting("knowledge").unwrap().unwrap()[0]).unwrap());
  b.sync_import_delta(&delta).unwrap();assert_eq!(b.sync_review_details(id).unwrap()["notice"]["reviews"].as_array().unwrap().len(),2);
  let backup=p.join("review.arkbackup");b.export_workspace_backup(&backup).unwrap();let mut c=Vault::open(&p.join("review-c.sqlite")).unwrap();c.restore_workspace_backup(&backup).unwrap();assert_eq!(c.sync_review_details(id).unwrap(),b.sync_review_details(id).unwrap());assert_eq!(c.knowledge_history_list("local").unwrap(),local_history);
  let share=p.join("review.arkpack");b.export_package(&share).unwrap();let mut other=Vault::open(&p.join("review-d.sqlite")).unwrap();other.import_package(&share).unwrap();assert!(other.setting("sync_notices").unwrap().is_none());assert!(other.setting("knowledge_history").unwrap().is_none());
 }


 #[test] fn sender_key_pin_requires_verified_fingerprint_and_stays_private(){
  let d=tempfile::tempdir().unwrap();let p=d.path();let k=p.join("node.pk8");let mut v=Vault::open(&p.join("local.db")).unwrap();let key=crate::identity::create(&k).unwrap();
  let f=p.join("file.arkdelta");std::fs::write(&f,b"local training fixture").unwrap();let signature=p.join("file.arksig");crate::identity::sign(&k,&f,&signature).unwrap();
  let verified=crate::identity::verify(&f,&signature).unwrap();let fp=key["fingerprint"].as_str().unwrap();
  assert_eq!(v.peer_key_status(fp).unwrap(),"unknown");assert!(v.pin_peer(&verified,"wrong","lab").is_err());
  v.pin_peer(&verified,fp,"Civil lab").unwrap();assert_eq!(v.peer_key_status(fp).unwrap(),"pinned");
  v.revoke_peer(fp).unwrap();assert_eq!(v.peer_key_status(fp).unwrap(),"revoked");assert!(v.pin_peer(&verified,fp,"lab").is_err());
  let public=p.join("share.arkpack");v.export_package(&public).unwrap();let mut b=Vault::open(&p.join("other.db")).unwrap();b.import_package(&public).unwrap();assert_eq!(b.peer_key_status(fp).unwrap(),"unknown");
  let private=p.join("backup.arkbackup");v.export_workspace_backup(&private).unwrap();b.restore_workspace_backup(&private).unwrap();assert_eq!(b.peer_key_status(fp).unwrap(),"revoked");
 }


 #[test] fn signed_receive_exact_snapshot_and_revoked_sender(){
  let d=tempfile::tempdir().unwrap();let p=d.path();let key=p.join("node.pk8");crate::identity::create(&key).unwrap();
  let mut a=Vault::open(&p.join("a.db")).unwrap();let mut b=Vault::open(&p.join("b.db")).unwrap();
  let doc=serde_json::json!({"id":"civil-source","title":"Civil education","source":"Local test","version":"1","text":"Original source","type":"Учебный"});
  a.save_setting("knowledge",&serde_json::json!([doc])).unwrap();
  let idx=p.join("b.arkindex");b.sync_export_index(&idx).unwrap();let inv=Vault::sync_read(&idx,"ARK-INDEX-1").unwrap();
  let delta=p.join("data.arkdelta");a.sync_export_delta(&inv,&["civil-source".into()],&delta).unwrap();let sig=p.join("data.arksig");crate::identity::sign(&key,&delta,&sig).unwrap();
  assert!(b.signed_preview(&delta,&sig).is_err());assert!(b.setting("knowledge").unwrap().is_none());
  let ver=crate::identity::verify(&delta,&sig).unwrap();let fp=ver["fingerprint"].as_str().unwrap();b.pin_peer(&ver,fp,"Civil test").unwrap();
  let preview=b.signed_preview(&delta,&sig).unwrap();assert_eq!(preview["summary"]["missing"],1);
  let changed=p.join("changed.arkdelta");std::fs::write(&changed,b"modified package").unwrap();assert!(b.signed_confirm(&changed,&sig,&preview).is_err());assert!(b.setting("knowledge").unwrap().is_none());
  b.signed_confirm(&delta,&sig,&preview).unwrap();assert_eq!(b.setting("knowledge").unwrap().unwrap()[0]["type"],"Не подтверждён (импорт)");
  assert!(b.signed_confirm(&delta,&sig,&preview).is_err());assert_eq!(b.journal_list().unwrap().len(),1);
  let source=p.join("educational.bin");std::fs::write(&source,b"exact fixture").unwrap();let f=a.import(&source).unwrap();let ci=p.join("b.arkchunks");b.chunk_export_index(&ci).unwrap();let ci=Vault::sync_read(&ci,"ARK-CHUNKS-1").unwrap();
  let binary=p.join("binary.arkbits");a.chunk_export_delta(&ci,&[f.id],&binary).unwrap();let bs=p.join("binary.arksig");crate::identity::sign(&key,&binary,&bs).unwrap();let bp=b.signed_preview(&binary,&bs).unwrap();assert_eq!(bp["summary"]["new_files"],1);
  b.revoke_peer(fp).unwrap();assert!(b.signed_confirm(&binary,&bs,&bp).is_err());assert!(b.list().unwrap().is_empty());assert_eq!(b.journal_list().unwrap().len(),1);
  let mut c=Vault::open(&p.join("c.db")).unwrap();c.pin_peer(&ver,fp,"Civil test").unwrap();let cp=c.signed_preview(&binary,&bs).unwrap();c.signed_confirm(&binary,&bs,&cp).unwrap();let entry=c.list().unwrap().pop().unwrap();c.restore(entry.id,&p.join("original.bin")).unwrap();assert_eq!(std::fs::read(p.join("original.bin")).unwrap(),b"exact fixture");assert_eq!(c.journal_list().unwrap().len(),1);
 }


 #[test] fn exact_local_glb_original_and_integrity(){
  let d=tempfile::tempdir().unwrap();let p=d.path().join("civil.glb");let original=include_bytes!("../../frontend/assets/edu-001.glb");std::fs::write(&p,original).unwrap();
  let mut v=Vault::open(&d.path().join("local.db")).unwrap();let e=v.import(&p).unwrap();assert_eq!(v.read_glb(e.id).unwrap().as_slice(),original.as_slice());
  let malformed=d.path().join("bad.glb");std::fs::write(&malformed,b"not a GLB").unwrap();let bad=v.import(&malformed).unwrap();assert!(v.read_glb(bad.id).is_err());
  v.conn.execute("UPDATE objects SET data=X'00',codec='raw' WHERE hash IN(SELECT hash FROM manifest WHERE file_id=?1)",[e.id]).unwrap();assert!(v.read_glb(e.id).is_err());
 }


 #[test] fn private_model_link_revision_and_original_integrity(){
  let d=tempfile::tempdir().unwrap();let p=d.path().join("civil.glb");std::fs::write(&p,include_bytes!("../../frontend/assets/edu-001.glb")).unwrap();
  let mut v=Vault::open(&d.path().join("a.db")).unwrap();let f=v.import(&p).unwrap();
  let mut rec=serde_json::json!({"id":"civil-passport","title":"Civil education","model":"EDU","revision":"R1","serial":"S1","location":"Local lab","source_id":"unknown","notes":"Descriptive model link","components":[]});
  v.registry_upsert(rec.clone()).unwrap();
  assert!(v.registry_link_model("civil-passport",f.id,"EDU","R2").is_err());
  assert_eq!(v.registry_link_model("civil-passport",f.id,"EDU","R1").unwrap()[0]["status"],"available");
  assert_eq!(v.registry_open_model("civil-passport").unwrap()["sha256"],f.hash);
  assert_eq!(v.registry_list().unwrap()[0]["type"],"Не подтверждён");
  rec["revision"]="R2".into();v.registry_upsert(rec).unwrap();assert_eq!(v.registry_model_links().unwrap()[0]["status"],"stale-revision");assert!(v.registry_open_model("civil-passport").is_err());
  v.registry_link_model("civil-passport",f.id,"EDU","R2").unwrap();
  let backup=d.path().join("private.arkbackup");v.export_workspace_backup(&backup).unwrap();let mut b=Vault::open(&d.path().join("b.db")).unwrap();b.restore_workspace_backup(&backup).unwrap();assert_eq!(b.registry_open_model("civil-passport").unwrap()["sha256"],f.hash);
  let share=d.path().join("shared.arkpack");v.export_package(&share).unwrap();let mut c=Vault::open(&d.path().join("c.db")).unwrap();c.import_package(&share).unwrap();assert!(c.registry_model_links().unwrap().as_array().unwrap().is_empty());
  assert!(v.registry_unlink_model("civil-passport","wrong").is_err());v.registry_unlink_model("civil-passport",&f.hash).unwrap();assert_eq!(v.list().unwrap().len(),1);assert_eq!(v.registry_list().unwrap().as_array().unwrap().len(),1);
  v.registry_link_model("civil-passport",f.id,"EDU","R2").unwrap();
  v.conn.execute("UPDATE objects SET data=X'00',codec='raw' WHERE hash IN(SELECT hash FROM manifest WHERE file_id=?1)",[f.id]).unwrap();assert!(v.registry_open_model("civil-passport").is_err());
 }


 #[test] fn capsule_selected_model_source_private_redaction_and_atomic_import(){
  let d=tempfile::tempdir().unwrap();let p=d.path().join("private-model.glb");let original=include_bytes!("../../frontend/assets/edu-001.glb");std::fs::write(&p,original).unwrap();
  let mut a=Vault::open(&d.path().join("a.db")).unwrap();let f=a.import(&p).unwrap();
  let doc=serde_json::json!({"id":"source","title":"Civil education","source":"Local test","version":"R1","text":"Exact evidence","type":"Учебный","unshared_extra":"PRIVATE MARKER"});
  a.save_setting("knowledge",&serde_json::json!([doc])).unwrap();
  let rec=serde_json::json!({"id":"passport","title":"Civil model","model":"EDU","revision":"R1","serial":"PRIVATE SERIAL","location":"PRIVATE LOCATION","source_id":"source","notes":"PRIVATE NOTES","components":[{"code":"B","name":"Base","revision":"1","hidden":"PRIVATE COMPONENT"}],"hidden":"PRIVATE EXTRA"});
  a.registry_upsert(rec).unwrap();a.registry_link_model("passport",f.id,"EDU","R1").unwrap();
  let cap=d.path().join("civil.arkcapsule");let sent=a.capsule_export("passport",&cap,true,false).unwrap();assert_eq!(sent["model_sha256"],f.hash);assert_eq!(sent["private_included"],false);
  let(h,raw)=Vault::capsule_read(&cap).unwrap();assert_eq!(raw.as_slice(),original.as_slice());let s=serde_json::to_string(&h).unwrap();for private in ["PRIVATE SERIAL","PRIVATE LOCATION","PRIVATE NOTES","PRIVATE EXTRA","PRIVATE COMPONENT","PRIVATE MARKER","private-model.glb"]{assert!(!s.contains(private));}
  let priv_cap=d.path().join("private.arkcapsule");a.capsule_export("passport",&priv_cap,true,true).unwrap();let (priv_h,_,_,_)=Vault::capsule_read_with_digest(&priv_cap).unwrap();let private_note=serde_json::to_vec(&serde_json::json!({"schema":"ARK-POCKET-NOTE-1","capsule_manifest_sha256":priv_h["sha256"],"object_sha256":priv_h["payload"]["object"]["sha256"],"created_at":"2026-12-25T06:00:00.001Z","note":"Civil sample","trust":"UNVERIFIED_OBSERVATION","archive_imported":false})).unwrap();assert!(a.pocket_note_preview(&priv_cap,priv_h["sha256"].as_str().unwrap(),&private_note).is_err());
  let pocket=d.path().join("pocket.arkcapsule");let raw_export=a.capsule_export_pocket("passport",&pocket,true).unwrap();assert_eq!(raw_export["codec"],"raw");assert_eq!(raw_export["private_included"],false);assert_eq!(raw_export["model_sha256"],sent["model_sha256"]);assert_eq!(raw_export["package_sha256"],hash(&std::fs::read(&pocket).unwrap()));assert!(a.capsule_export_pocket("passport",&pocket,true).is_err());
  let(ph,pr)=Vault::capsule_read(&pocket).unwrap();assert_eq!(pr,raw);assert_eq!(ph["payload"]["object"],h["payload"]["object"]);assert_eq!(ph["payload"]["model"]["raw_bytes"],h["payload"]["model"]["raw_bytes"]);let mut b=Vault::open(&d.path().join("b.db")).unwrap();let preview=b.capsule_preview(&cap).unwrap();assert_eq!(preview["passport_present"],false);
  let result=b.capsule_import(&cap,Some(&preview)).unwrap();let id=result["id"].as_str().unwrap();let link=b.registry_open_model(id).unwrap();assert_eq!(link["sha256"],f.hash);assert_eq!(b.registry_list().unwrap()[0]["type"],"Не подтверждён");assert_eq!(b.setting("knowledge").unwrap().unwrap()[0]["type"],"Не подтверждён (импорт)");
  assert!(b.capsule_import(&cap,Some(&preview)).is_err());b.capsule_import(&cap,None).unwrap();assert_eq!(b.list().unwrap().len(),1);assert_eq!(b.registry_list().unwrap().as_array().unwrap().len(),1);
  let damaged=d.path().join("damaged.arkcapsule");let mut bytes=std::fs::read(&cap).unwrap();let last=bytes.len()-1;bytes[last]^=1;std::fs::write(&damaged,bytes).unwrap();let mut c=Vault::open(&d.path().join("c.db")).unwrap();assert!(c.capsule_import(&damaged,None).is_err());assert!(c.list().unwrap().is_empty());assert!(c.registry_list().unwrap().as_array().unwrap().is_empty());
  let mut existing=Vault::open(&d.path().join("existing.db")).unwrap();existing.import(&p).unwrap();let check=existing.capsule_preview(&cap).unwrap();assert_eq!(check["model_present"],true);existing.capsule_import(&cap,Some(&check)).unwrap();assert_eq!(existing.list().unwrap().len(),1);
 }


 #[test] fn signed_capsule_pinned_sender_atomic_and_exact(){
  let d=tempfile::tempdir().unwrap();let key=d.path().join("sender.pk8");crate::identity::create(&key).unwrap();
  let model=d.path().join("civil.glb");let original=include_bytes!("../../frontend/assets/edu-001.glb");std::fs::write(&model,original).unwrap();
  let mut a=Vault::open(&d.path().join("sender.db")).unwrap();let f=a.import(&model).unwrap();
  a.save_setting("knowledge",&serde_json::json!([{"id":"s","title":"Civil reference","source":"Local test","version":"R1","text":"Exact evidence","type":"Учебный"}])).unwrap();
  a.registry_upsert(serde_json::json!({"id":"p","title":"Civil object","model":"EDU","revision":"R1","serial":"Private serial","location":"Private location","notes":"Private note","source_id":"s","components":[]})).unwrap();a.registry_link_model("p",f.id,"EDU","R1").unwrap();
  let cap=d.path().join("package.arkcapsule");let sent=a.capsule_export("p",&cap,true,false).unwrap();let sg=d.path().join("package.arksig");crate::identity::sign(&key,&cap,&sg).unwrap();
  let verified=crate::identity::verify(&cap,&sg).unwrap();let fp=verified["fingerprint"].as_str().unwrap();
  let mut b=Vault::open(&d.path().join("receiver.db")).unwrap();assert!(b.signed_preview(&cap,&sg).is_err());b.pin_peer(&verified,fp,"Civil lab sender").unwrap();
  let preview=b.signed_preview(&cap,&sg).unwrap();assert_eq!(preview["summary"]["passport_present"],false);b.revoke_peer(fp).unwrap();assert!(b.signed_confirm(&cap,&sg,&preview).is_err());assert!(b.list().unwrap().is_empty());assert!(b.registry_list().unwrap().as_array().unwrap().is_empty());
  let mut c=Vault::open(&d.path().join("other.db")).unwrap();c.pin_peer(&verified,fp,"Civil lab sender").unwrap();let fresh=c.signed_preview(&cap,&sg).unwrap();
  let result=c.signed_confirm(&cap,&sg,&fresh).unwrap();let id=result["id"].as_str().unwrap();assert_eq!(c.registry_open_model(id).unwrap()["sha256"],f.hash);
  assert_eq!(c.registry_list().unwrap()[0]["type"],"Не подтверждён");assert_eq!(c.setting("knowledge").unwrap().unwrap()[0]["text"],"Exact evidence");
  assert_eq!(c.journal_list().unwrap().len(),1);assert!(c.journal_list().unwrap()[0].message.starts_with("SIGNED-IMPORT arkcapsule"));
  assert!(c.signed_confirm(&cap,&sg,&fresh).is_err());assert_eq!(c.list().unwrap().len(),1);
  let broken=d.path().join("bad.arkcapsule");let mut bytes=std::fs::read(&cap).unwrap();let last=bytes.len()-1;bytes[last]^=1;std::fs::write(&broken,bytes).unwrap();assert!(c.signed_preview(&broken,&sg).is_err());
  let mut damaged=Vault::open(&d.path().join("damaged.db")).unwrap();let existing=damaged.import(&model).unwrap();damaged.conn.execute("UPDATE objects SET data=X'00',codec='raw' WHERE hash IN(SELECT hash FROM manifest WHERE file_id=?1)",[existing.id]).unwrap();damaged.pin_peer(&verified,fp,"Civil test").unwrap();let preview=damaged.signed_preview(&cap,&sg).unwrap();assert!(damaged.signed_confirm(&cap,&sg,&preview).is_err());assert!(damaged.registry_list().unwrap().as_array().unwrap().is_empty());assert!(damaged.journal_list().unwrap().is_empty());
  println!("ARK_SIGNED_CAPSULE {}",serde_json::json!({"package_bytes":sent["package_bytes"],"signature_bytes":std::fs::metadata(sg).unwrap().len(),"model_bytes":original.len(),"model_sha256":f.hash,"exact_source":true,"private_included":false,"signed_atomic_import":true}));
 }


 #[test] fn pocket_observation_exact_private_queue_and_backup(){
  let d=tempfile::tempdir().unwrap();let cap=d.path().join("civil.arkcapsule");let sent=Vault::demo_capsule(&cap).unwrap();
  let (h,_,_,_)=Vault::capsule_read_with_digest(&cap).unwrap();let n=serde_json::json!({"schema":"ARK-POCKET-NOTE-1","capsule_manifest_sha256":h["sha256"],"object_sha256":h["payload"]["object"]["sha256"],"created_at":"2026-12-25T06:00:00.001Z","note":"Synthetic civil observation","trust":"UNVERIFIED_OBSERVATION","archive_imported":false});let bytes=serde_json::to_vec_pretty(&n).unwrap();
  let mut v=Vault::open(&d.path().join("notes.sqlite")).unwrap();let expected=sent["sha256"].as_str().unwrap();let p=v.pocket_note_preview(&cap,expected,&bytes).unwrap();assert_eq!(p["already_present"],false);assert_eq!(v.pocket_note_list().unwrap(),serde_json::json!([]));assert_eq!(v.journal_list().unwrap().len(),0);
  assert!(v.pocket_note_preview(&cap,&"0".repeat(64),&bytes).is_err());let mut wrong=n.clone();wrong["object_sha256"]="0".repeat(64).into();assert!(v.pocket_note_preview(&cap,expected,&serde_json::to_vec(&wrong).unwrap()).is_err());
  let mut stale=p.clone();stale["note"]="changed".into();assert!(v.pocket_note_confirm(&cap,expected,&bytes,&stale).is_err());assert!(v.pocket_note_list().unwrap().as_array().unwrap().is_empty());
  let saved=v.pocket_note_confirm(&cap,expected,&bytes,&p).unwrap();let id=saved["id"].as_str().unwrap();assert_eq!(saved["trust"],"UNVERIFIED_OBSERVATION");assert_eq!(v.pocket_note_original(id).unwrap(),bytes);assert!(v.pocket_note_confirm(&cap,expected,&bytes,&p).is_err());assert_eq!(v.pocket_note_list().unwrap().as_array().unwrap().len(),1);assert!(v.setting("knowledge").unwrap().is_none());assert!(v.list().unwrap().is_empty());
  assert!(v.pocket_draft_preview(&cap,expected,id,"premature").is_err());
  let pending=v.pocket_review_preview(id,"keep","Check civil source separately").unwrap();assert_eq!(pending["knowledge_approved"],false);assert!(v.pocket_review_preview(id,"keep"," ").is_err());assert!(v.pocket_review_preview(id,"approve","not allowed").is_err());
  let mut stale=pending.clone();stale["reason"]="tampered".into();assert!(v.pocket_review_confirm(&stale).is_err());assert_eq!(v.pocket_note_list().unwrap()[0]["status"],"pending_review");
  let kept=v.pocket_review_confirm(&pending).unwrap();assert_eq!(kept["status"],"retained_for_study");assert_eq!(kept["trust"],"UNVERIFIED_OBSERVATION");assert!(v.pocket_review_confirm(&pending).is_err());assert_eq!(v.pocket_note_original(id).unwrap(),bytes);
  let draft=v.pocket_draft_preview(&cap,expected,id,"Independent study draft, not a technical instruction.").unwrap();assert_eq!(draft["payload"]["trust"],"PRIVATE_UNVERIFIED_DRAFT");assert_eq!(draft["payload"]["knowledge_approved"],false);assert_eq!(draft["payload"]["review_head_sha256"],kept["history_head"]);let (_,verified_source)=Vault::capsule_extract_content(&cap,expected,"source").unwrap();assert_eq!(draft["payload"]["embedded_source_text_sha256"],verified_source);assert_eq!(draft["sha256"],crate::pocket_notes::digest(&serde_json::to_vec(&draft["payload"]).unwrap()));assert!(v.pocket_draft_preview(&cap,expected,id," ").is_err());assert!(v.pocket_draft_preview(&cap,&"0".repeat(64),id,"wrong source").is_err());assert!(v.setting("knowledge").unwrap().is_none());
  let decline=v.pocket_review_preview(id,"decline","No independently verified evidence yet").unwrap();let refused=v.pocket_review_confirm(&decline).unwrap();assert_eq!(refused["status"],"declined");assert_eq!(refused["review_history"].as_array().unwrap().len(),2);assert_eq!(refused["review_history"][1]["previous_event_sha256"],kept["history_head"]);assert_eq!(v.pocket_note_original(id).unwrap(),bytes);assert!(v.setting("knowledge").unwrap().is_none());
  assert!(v.pocket_draft_preview(&cap,expected,id,"after decline").is_err());
  let mut altered=v.setting("pocket_observations").unwrap().unwrap();altered[0]["review_history"][0]["reason"]="Changed".into();assert!(validate_setting("pocket_observations",&altered).is_err());
  let exported=d.path().join("share.arkpack");v.export_package(&exported).unwrap();let share=Vault::readonly(&exported).unwrap();assert!(share.setting("pocket_observations").unwrap().is_none());assert!(share.journal_list().unwrap().is_empty());
  let backup=d.path().join("private.arkbackup");v.export_workspace_backup(&backup).unwrap();let mut restored=Vault::open(&d.path().join("restored.db")).unwrap();restored.restore_workspace_backup(&backup).unwrap();assert_eq!(restored.pocket_note_original(id).unwrap(),bytes);assert_eq!(restored.pocket_note_list().unwrap(),v.pocket_note_list().unwrap());assert!(restored.restore_workspace_backup(&backup).is_err());
 }
 #[test] fn built_in_demo_capsule_is_real_repeatable_and_private_off(){
  let d=tempfile::tempdir().unwrap();let one=d.path().join("demo1.arkcapsule");let two=d.path().join("demo2.arkcapsule");
  let a=Vault::demo_capsule(&one).unwrap();let b=Vault::demo_capsule(&two).unwrap();assert_eq!(a,b);assert_eq!(std::fs::read(&one).unwrap(),std::fs::read(&two).unwrap());assert_eq!(a["private_included"],false);
  let mut receiver=Vault::open(&d.path().join("receiver.db")).unwrap();let preview=receiver.capsule_preview(&one).unwrap();assert_eq!(preview["passport"]["source_included"],true);assert!(receiver.list().unwrap().is_empty());
  receiver.capsule_import(&one,Some(&preview)).unwrap();let id=preview["id"].as_str().unwrap();let link=receiver.registry_open_model(id).unwrap();assert_eq!(link["sha256"],a["model_sha256"]);assert_eq!(receiver.registry_list().unwrap()[0]["type"],"Не подтверждён");
 }


 #[test] fn docx_import_exact_original_and_unverified_fts(){
  use std::io::Write;let dir=tempfile::tempdir().unwrap();
  let src=dir.path().join("civil-observation.docx");let xml=r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>Independent civil optical prototype evidence</w:t></w:r></w:p><w:p><w:r><w:t>Document body &amp; source.</w:t></w:r></w:p></w:body></w:document>"#;
  let mut z=zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));let o=zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);z.start_file("word/document.xml",o).unwrap();z.write_all(xml.as_bytes()).unwrap();let raw=z.finish().unwrap().into_inner();std::fs::write(&src,&raw).unwrap();
  let mut v=Vault::open(&dir.path().join("docx.db")).unwrap();let id=v.import_text_document(&src).unwrap();let docs=v.setting("knowledge").unwrap().unwrap();let links=v.knowledge_source_links().unwrap();
  assert_eq!(docs[0]["text"],"Independent civil optical prototype evidence\nDocument body & source.");assert_eq!(docs[0]["type"],"\u{41d}\u{435} \u{43f}\u{43e}\u{434}\u{442}\u{432}\u{435}\u{440}\u{436}\u{434}\u{451}\u{43d}");assert!(docs[0]["source"].as_str().unwrap().contains("DOCX main body text only"));assert_eq!(v.search_knowledge("optical prototype").unwrap(),vec![id.clone()]);
  assert_eq!(links[0]["sha256"],hash(&raw));let restored=dir.path().join("restored.docx");v.knowledge_restore_source(&links[0],&restored).unwrap();assert_eq!(std::fs::read(&restored).unwrap(),raw);
  assert_eq!(v.import_text_document(&src).unwrap(),id);assert_eq!(v.list().unwrap().len(),1);let bad=dir.path().join("malformed.docx");std::fs::write(&bad,b"not a docx").unwrap();assert!(v.import_text_document(&bad).is_err());assert_eq!(v.list().unwrap().len(),1);assert_eq!(v.knowledge_source_links().unwrap(),links);
 }
 #[test] fn text_import_atomically_links_original_and_refuses_corrupt_reuse(){
  let dir=tempfile::tempdir().unwrap();let src=dir.path().join("civil-notes.txt");std::fs::write(&src,b"Educational documentation for a civil geometry fixture.").unwrap();
  let mut v=Vault::open(&dir.path().join("good.db")).unwrap();let id=v.import_text_document(&src).unwrap();let docs=v.setting("knowledge").unwrap().unwrap();let links=v.knowledge_source_links().unwrap();
  assert_eq!(links[0]["id"],id);assert_eq!(links[0]["status"],"available");assert_eq!(links[0]["doc_hash"],doc_key(&docs[0]));assert_eq!(links[0]["sha256"],hash(&std::fs::read(&src).unwrap()));
  let saved=dir.path().join("saved.txt");v.knowledge_restore_source(&links[0],&saved).unwrap();assert_eq!(std::fs::read(&saved).unwrap(),std::fs::read(&src).unwrap());
  assert_eq!(v.import_text_document(&src).unwrap(),id);assert_eq!(v.list().unwrap().len(),1);assert_eq!(v.knowledge_source_links().unwrap(),links);
  v.knowledge_unlink_source(&id,links[0]["sha256"].as_str().unwrap(),links[0]["doc_hash"].as_str().unwrap()).unwrap();assert_eq!(v.import_text_document(&src).unwrap(),id);assert_eq!(v.knowledge_source_links().unwrap(),serde_json::json!([]));
  let mut duplicate=Vault::open(&dir.path().join("duplicate.db")).unwrap();duplicate.import_text_document(&src).unwrap();let entry=duplicate.list().unwrap().remove(0);
  duplicate.conn.execute("UPDATE objects SET data=x'00' WHERE hash=?1",[&entry.hash]).unwrap();
  assert!(duplicate.import_text_document(&src).is_err());assert_eq!(duplicate.list().unwrap().len(),1);assert_eq!(duplicate.knowledge_source_links().unwrap().as_array().unwrap().len(),1);
  let mut bad=Vault::open(&dir.path().join("bad.db")).unwrap();let e=bad.import(&src).unwrap();bad.conn.execute("UPDATE objects SET data=x'00' WHERE hash=?1",[&e.hash]).unwrap();
  assert!(bad.import_text_document(&src).is_err());assert!(bad.setting("knowledge").unwrap().is_none());assert_eq!(bad.knowledge_source_links().unwrap(),serde_json::json!([]));assert_eq!(bad.list().unwrap().len(),1);
 }
 #[test] fn knowledge_history_records_local_edits_and_stays_private(){
  let dir=tempfile::tempdir().unwrap();let src=dir.path().join("civil-revision.txt");std::fs::write(&src,b"Educational optics notes, first revision.").unwrap();let mut v=Vault::open(&dir.path().join("v.db")).unwrap();let id=v.import_text_document(&src).unwrap();let original=v.setting("knowledge").unwrap().unwrap();let link=v.knowledge_source_links().unwrap();
  let mut changed=original.clone();changed[0]["text"]="Second independent draft, not verified".into();changed[0]["version"]="2.0".into();v.save_setting("knowledge",&changed).unwrap();let first=v.knowledge_history_list(&id).unwrap();assert_eq!(first.as_array().unwrap().len(),1);assert_eq!(first[0]["before"],original[0]);assert_eq!(first[0]["before_sha256"],history_digest(&original[0]).unwrap());assert_eq!(first[0]["source_at_edit"]["sha256"],link[0]["sha256"]);assert_eq!(first[0]["after_sha256"],history_digest(&changed[0]).unwrap());v.save_setting("knowledge",&changed).unwrap();assert_eq!(v.knowledge_history_list(&id).unwrap(),first);
  let mut second=changed.clone();second[0]["text"]="Third local draft".into();v.save_setting("knowledge",&second).unwrap();let hist=v.knowledge_history_list(&id).unwrap();assert_eq!(hist[1]["previous_event_sha256"],hist[0]["sha256"]);assert_eq!(hist[1]["source_at_edit"],Value::Null);assert_eq!(v.setting("knowledge").unwrap().unwrap(),second);
  let event_sha=hist[0]["sha256"].as_str().unwrap();let historical_hash=hist[0]["source_at_edit"]["sha256"].as_str().unwrap();let recovered=dir.path().join("older-original.txt");v.historical_source_restore(event_sha,historical_hash,&recovered).unwrap();assert_eq!(std::fs::read(&recovered).unwrap(),std::fs::read(&src).unwrap());assert!(v.historical_source_restore(event_sha,historical_hash,&recovered).is_err());assert!(v.historical_source_restore(event_sha,&"0".repeat(64),&dir.path().join("wrong.txt")).is_err());
  let hx=dir.path().join("private-history.json");let receipt=v.knowledge_history_export(&hx).unwrap();assert_eq!(receipt["sha256"],hash(&std::fs::read(&hx).unwrap()));assert_eq!(receipt["events"],2);assert!(v.knowledge_history_export(&hx).is_err());
  let mut tampered=hist.clone();tampered[0]["before"]["text"]="forged".into();assert!(validate_knowledge_history(&tampered).is_err());assert!(v.save_setting("knowledge_history",&hist).is_err());
  let public=dir.path().join("public.arkpack");v.export_package(&public).unwrap();let p=Vault::readonly(&public).unwrap();assert!(p.setting("knowledge_history").unwrap().is_none());let backup=dir.path().join("private.arkbackup");v.export_workspace_backup(&backup).unwrap();let mut restored=Vault::open(&dir.path().join("restored.db")).unwrap();restored.restore_workspace_backup(&backup).unwrap();assert_eq!(restored.knowledge_history_list(&id).unwrap(),hist);
 }
 #[test] fn exact_local_source_link_and_revision(){
  let dir=tempfile::tempdir().unwrap();let mut v=Vault::open(&dir.path().join("v.db")).unwrap();
  let src=dir.path().join("civil-source.txt");std::fs::write(&src,b"Independent civil education source").unwrap();
  let id=v.import_text_document(&src).unwrap();let docs=v.setting("knowledge").unwrap().unwrap();let d=docs[0].clone();
  let e=v.list().unwrap().remove(0);assert!(v.knowledge_link_source(&d,e.id,"incorrect").is_err());
  let linked=v.knowledge_link_source(&d,e.id,&e.hash).unwrap();assert_eq!(linked[0]["status"],"available");
  let copy=dir.path().join("original-copy.txt");v.knowledge_restore_source(&linked[0],&copy).unwrap();assert_eq!(std::fs::read(&copy).unwrap(),std::fs::read(&src).unwrap());
  assert!(v.knowledge_restore_source(&linked[0],&copy).is_err());
  let backup=dir.path().join("backup.arkpack");v.export_workspace_backup(&backup).unwrap();
  let mut restored=Vault::open(&dir.path().join("restored.db")).unwrap();restored.restore_workspace_backup(&backup).unwrap();assert_eq!(restored.knowledge_source_links().unwrap(),linked);
  let pack=dir.path().join("public.arkpack");v.export_package(&pack).unwrap();let mut other=Vault::open(&dir.path().join("other.db")).unwrap();other.import_package(&pack).unwrap();assert_eq!(other.knowledge_source_links().unwrap(),serde_json::json!([]));
  let mut edited=docs.clone();edited[0]["version"]=serde_json::json!("2.0");v.save_setting("knowledge",&edited).unwrap();
  assert_eq!(v.knowledge_source_links().unwrap()[0]["status"],"stale-revision");assert!(v.knowledge_restore_source(&linked[0],&dir.path().join("stale.txt")).is_err());
  assert!(v.knowledge_link_source(&d,e.id,&e.hash).is_err());let updated=v.knowledge_link_source(&edited[0],e.id,&e.hash).unwrap();
  v.conn.execute("UPDATE objects SET data=x'00' WHERE hash=?1",[&e.hash]).unwrap();
  assert!(v.knowledge_restore_source(&updated[0],&dir.path().join("bad.txt")).is_err());assert!(!dir.path().join("bad.txt").exists());
  assert!(v.knowledge_link_source(&edited[0],e.id,&e.hash).is_err());v.knowledge_unlink_source(&id,&e.hash,updated[0]["doc_hash"].as_str().unwrap()).unwrap();assert_eq!(v.list().unwrap().len(),1);
 }
 #[test] fn vault_integrity_audit_reports_damage_without_mutation(){
  let d=tempfile::tempdir().unwrap();let p=d.path().join("good.bin");let q=d.path().join("damaged.bin");std::fs::write(&p,b"good original").unwrap();std::fs::write(&q,b"secret other synthetic fixture").unwrap();
  let mut v=Vault::open(&d.path().join("audit.db")).unwrap();let good=v.import(&p).unwrap();let damaged=v.import(&q).unwrap();
  let all=v.audit_files(None).unwrap();assert_eq!(all["verified_files"],2);assert_eq!(all["status"],"verified");assert_eq!(v.list().unwrap().len(),2);
  v.conn.execute("UPDATE objects SET data=X'00',codec='raw' WHERE hash IN(SELECT hash FROM manifest WHERE file_id=?1)",[damaged.id]).unwrap();
  let all=v.audit_files(None).unwrap();assert_eq!(all["verified_files"],1);assert_eq!(all["failed_files"],1);assert_eq!(all["status"],"issues");assert_eq!(all["records"][1]["id"],damaged.id);assert_eq!(all["records"][1]["verified"],false);
  let sel=v.audit_files(Some(&[good.id])).unwrap();assert_eq!(sel["scope"],"selected");assert_eq!(sel["verified_files"],1);assert_eq!(sel["total_files"],2);
  assert!(v.audit_files(Some(&[99999])).is_err());assert!(v.audit_files(Some(&[good.id,good.id])).is_err());assert_eq!(v.list().unwrap().len(),2);assert!(v.restore(damaged.id,&d.path().join("invalid.bin")).is_err());
  assert!(v.import(&q).is_err());assert_eq!(v.list().unwrap().len(),2);
 }


 #[test] fn exact_repair_shared_chunks_only_from_verified_independent_copy(){
  let d=tempfile::tempdir().unwrap();let p=d.path().join("original.bin");let q=d.path().join("duplicate.bin");let wrong=d.path().join("wrong.bin");let bytes=vec![42u8;CHUNK+37];std::fs::write(&p,&bytes).unwrap();std::fs::write(&q,&bytes).unwrap();let mut altered=bytes.clone();altered[3]=9;std::fs::write(&wrong,&altered).unwrap();
  let mut v=Vault::open(&d.path().join("repair.db")).unwrap();let a=v.import(&p).unwrap();let b=v.import(&q).unwrap();v.conn.execute("UPDATE objects SET data=X'00',codec='raw' WHERE hash=(SELECT hash FROM manifest WHERE file_id=?1 ORDER BY ordinal LIMIT 1)",[a.id]).unwrap();
  assert!(v.repair_preview(a.id,&wrong).is_err());let plan=v.repair_preview(a.id,&p).unwrap();assert_eq!(plan["affected_files"],2);assert!(plan["damaged_chunks"].as_u64().unwrap()>=1);
  assert_eq!(v.audit_files(None).unwrap()["failed_files"],2);assert!(v.repair_confirm(a.id,&wrong,&plan).is_err());
  let result=v.repair_confirm(a.id,&p,&plan).unwrap();assert_eq!(result["status"],"repaired-verified");assert_eq!(v.audit_files(None).unwrap()["verified_files"],2);
  assert!(v.repair_confirm(a.id,&p,&plan).is_err());assert_eq!(v.list().unwrap().len(),2);assert_eq!(v.journal_list().unwrap().len(),1);
  v.restore(b.id,&d.path().join("restored.bin")).unwrap();assert_eq!(std::fs::read(d.path().join("restored.bin")).unwrap(),bytes);assert_eq!(std::fs::read(p).unwrap(),bytes);
 }

 #[test] fn cal_001_dimensions_source_and_original(){
   let d=tempfile::tempdir().unwrap();let cap=d.path().join("CAL-001.arkcapsule");
   let receipt=Vault::demo_calibration_capsule(&cap).unwrap();
   let (h,raw)=Vault::capsule_read(&cap).unwrap();
   assert_eq!(raw.as_slice(),include_bytes!("../../frontend/assets/cal-001.glb"));
   assert_eq!(receipt["codec"],"raw");assert_eq!(receipt["private_included"],false);
   assert_eq!(receipt["model_sha256"],"81f80034502fde0efaebe53f1f6d3b8c7096f10cac65551090ef48bbd64e30a5");
   assert_eq!(h["payload"]["object"]["payload"]["source"]["text"],include_str!("../../frontend/assets/cal-001-reference.txt"));
   let v=Vault::open(&d.path().join("recipient.sqlite")).unwrap();let p=v.capsule_preview(&cap).unwrap();assert_eq!(p["passport_present"],false);assert_eq!(p["model_present"],false);assert_eq!(p["model_sha256"],receipt["model_sha256"]);
   assert!(Vault::demo_calibration_capsule(&cap).is_err());
  }
  #[test]
  fn educational_pivot_capsule_exact_and_private_off(){
   let d=tempfile::tempdir().unwrap();let cap=d.path().join("MECH-001.arkcapsule");
   let receipt=Vault::demo_mech_capsule(&cap).unwrap();
   let (h,raw)=Vault::capsule_read(&cap).unwrap();
   assert_eq!(raw.as_slice(),include_bytes!("../../frontend/assets/mech-001.glb"));
   assert_eq!(receipt["codec"],"raw");assert_eq!(receipt["private_included"],false);
   assert_eq!(receipt["model_sha256"],"31cef532826a729c61b39920034890b22fc13723878f272280220beb9947d1a7");
   assert_eq!(h["payload"]["object"]["payload"]["source"]["text"],include_str!("../../frontend/assets/mech-001-reference.txt"));
   let v=Vault::open(&d.path().join("recipient.sqlite")).unwrap();let p=v.capsule_preview(&cap).unwrap();
   assert_eq!(p["passport_present"],false);assert_eq!(p["model_present"],false);
   assert_eq!(p["model_sha256"],receipt["model_sha256"]);assert!(Vault::demo_mech_capsule(&cap).is_err());
  }

  #[test]
  fn training_kit_roundtrip(){
   let dir=tempfile::tempdir().unwrap();
   let source=dir.path().join("EDU-001-reference.txt");
   let model=dir.path().join("EDU-001.glb");
   let notes=b"ARK EDU-001: decorative educational tabletop model. Demonstration only. Not a real equipment service manual.";
   let glb=include_bytes!("../../frontend/assets/edu-001.glb");
   std::fs::write(&source,notes).unwrap();std::fs::write(&model,glb).unwrap();
   let mut src=Vault::open(&dir.path().join("training.sqlite")).unwrap();
   src.import(&source).unwrap();src.import(&model).unwrap();
   src.save_setting("knowledge",&serde_json::json!([{"id":"ARK-DEMO-001","title":"EDU-001 — учебный комплект","source":"ARK / author-created educational fixture","version":"1.0","text":"Original decorative model, source note and GLB; provenance must be reviewed after import. No real equipment service instruction.","type":"Учебный"}])).unwrap();
   let pack=dir.path().join("EDU-001.arkpack");src.export_package(&pack).unwrap();
   let mut dst=Vault::open(&dir.path().join("recipient.sqlite")).unwrap();assert_eq!(dst.import_package(&pack).unwrap(),2);
   for row in dst.list().unwrap(){let out=dir.path().join(format!("restored-{}",row.id));dst.restore(row.id,&out).unwrap();let restored=std::fs::read(out).unwrap();match row.name.as_str(){"EDU-001-reference.txt"=>assert_eq!(restored,notes),"EDU-001.glb"=>assert_eq!(restored,glb),_=>panic!("Unexpected fixture file")}}
   assert_eq!(dst.setting("knowledge").unwrap().unwrap()[0]["type"],"Не подтверждён (импорт)");
   assert!(dst.journal_list().unwrap().is_empty());assert!(dst.setting("stock").unwrap().is_none());
   if let Some(target)=std::env::var_os("ARK_TRAINING_PACK"){src.export_package(Path::new(&target)).unwrap();}
 }
 #[test] fn empty_file_roundtrip(){
  let dir=tempfile::tempdir().unwrap();let src=dir.path().join("empty");let dst=dir.path().join("restored");std::fs::write(&src,[]).unwrap();
  let mut v=Vault::open(&dir.path().join("vault.sqlite")).unwrap();let a=v.import(&src).unwrap();v.restore(a.id,&dst).unwrap();assert_eq!(std::fs::metadata(dst).unwrap().len(),0);
 }
}
