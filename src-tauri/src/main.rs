#![cfg_attr(not(debug_assertions),windows_subsystem = "windows")]
mod release_update;mod core_index;mod core_client;mod pocket_notes;
mod docx_text;mod vault;mod identity;mod node_lab;mod peer_exchange;use peer_exchange::{PeerBook,peer_exchange_status,peer_exchange_receive,peer_exchange_select,peer_exchange_invite_preview,peer_exchange_send,peer_exchange_clear,peer_exchange_save,peer_exchange_qa_prepare,peer_exchange_qa_delta,peer_exchange_qa_save};mod key_storage;mod holostation;mod holo_panels;use holo_panels::{holostation_panel_open,holostation_panel_update,holostation_panel_get,holostation_panel_status,holostation_panel_edu_open,holostation_panel_edu_update,holostation_panel_capsule_open,holostation_panel_evidence_open,holostation_panel_capsule_update,holostation_panel_capsule_model,holostation_panel_capsule_clear,holostation_panel_monitors,holostation_panel_place,holostation_panel_windowed,holostation_panel_escape,holostation_panel_trial_export,holostation_panel_trial_qa,holostation_panel_mode,holostation_panel_close,holostation_panel_qa_report,holostation_lifecycle_qa_close};
use tauri::{AppHandle,Manager};
use tauri_plugin_dialog::DialogExt;
use vault::{Vault,Entry,Stats,JournalEntry};
struct SmokeState { temp:tempfile::TempDir }
fn open(app:&AppHandle)->Result<Vault,String>{
 let path=if let Some(s)=app.try_state::<SmokeState>(){s.temp.path().join("ark-vault.sqlite")}else{app.path().app_data_dir().map_err(|e|e.to_string())?.join("ark-vault.sqlite")};
 Vault::open(&path).map_err(|e|e.to_string())
}
#[tauri::command] fn vault_list(app:AppHandle)->Result<Vec<Entry>,String>{open(&app)?.list().map_err(|e|e.to_string())}
#[tauri::command] fn vault_stats(app:AppHandle)->Result<Stats,String>{open(&app)?.stats().map_err(|e|e.to_string())}
#[tauri::command] async fn vault_import(app:AppHandle)->Result<Vec<Entry>,String>{
 tauri::async_runtime::spawn_blocking(move||{
  let files=app.dialog().file().blocking_pick_files().unwrap_or_default();
  let mut v=open(&app)?; let mut entries=Vec::new();
  for f in files { let path=f.into_path().map_err(|e|e.to_string())?;entries.push(v.import(&path).map_err(|e|e.to_string())?); } Ok(entries)
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn vault_restore(app:AppHandle,id:i64)->Result<bool,String>{
 tauri::async_runtime::spawn_blocking(move||{
  let v=open(&app)?;let entry=v.list().map_err(|e|e.to_string())?.into_iter().find(|f|f.id==id).ok_or("Unknown file")?;
  let Some(target)=app.dialog().file().set_file_name(entry.name).blocking_save_file() else {return Ok(false)};
  v.restore(id,&target.into_path().map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;Ok(true)
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn vault_export(app:AppHandle)->Result<bool,String>{
 tauri::async_runtime::spawn_blocking(move||{
  let Some(target)=app.dialog().file().add_filter("ARK package",&["arkpack"]).set_file_name("ARK-library.arkpack").blocking_save_file() else {return Ok(false)};
  open(&app)?.export_package(&target.into_path().map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;Ok(true)
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn vault_import_package(app:AppHandle)->Result<usize,String>{
 tauri::async_runtime::spawn_blocking(move||{
  let Some(source)=app.dialog().file().add_filter("ARK package",&["arkpack"]).blocking_pick_file() else {return Ok(0)};
  open(&app)?.import_package(&source.into_path().map_err(|e|e.to_string())?).map_err(|e|e.to_string())
 }).await.map_err(|e|e.to_string())?
}

#[tauri::command] async fn knowledge_search(app:AppHandle,query:String)->Result<Vec<String>,String>{
 tauri::async_runtime::spawn_blocking(move||open(&app)?.search_knowledge(&query).map_err(|e|e.to_string())).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn knowledge_import_text(app:AppHandle)->Result<Option<String>,String>{
 tauri::async_runtime::spawn_blocking(move||{
  let Some(p)=app.dialog().file().add_filter("UTF-8 text and bounded DOCX body",&["txt","md","csv","json","docx"]).blocking_pick_file() else{return Ok(None)};
  open(&app)?.import_text_document(&p.into_path().map_err(|e|e.to_string())?).map(Some).map_err(|e|e.to_string())
 }).await.map_err(|e|e.to_string())?
}


#[derive(Default)] struct PendingPack(std::sync::Mutex<Option<tempfile::NamedTempFile>>);
#[tauri::command] async fn vault_preview_package(app:AppHandle)->Result<Option<serde_json::Value>,String>{
 tauri::async_runtime::spawn_blocking(move||{
  let Some(p)=app.dialog().file().add_filter("ARK package",&["arkpack"]).blocking_pick_file() else{return Ok(None)};
  let source=p.into_path().map_err(|e|e.to_string())?;
  let mut snapshot=tempfile::NamedTempFile::new().map_err(|e|e.to_string())?;
  let mut input=std::fs::File::open(&source).map_err(|e|e.to_string())?;
  std::io::copy(&mut input,snapshot.as_file_mut()).map_err(|e|e.to_string())?;
  snapshot.as_file().sync_all().map_err(|e|e.to_string())?;
  let mut result=open(&app)?.inspect_package(snapshot.path()).map_err(|e|e.to_string())?;
  result["name"]=serde_json::Value::String(source.file_name().unwrap_or_default().to_string_lossy().to_string());
  let pending=app.state::<PendingPack>();*pending.0.lock().map_err(|_|"Preview unavailable")?=Some(snapshot);
  Ok(Some(result))
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn vault_confirm_package(app:AppHandle)->Result<usize,String>{
 tauri::async_runtime::spawn_blocking(move||{
  let pending=app.state::<PendingPack>();let snap=pending.0.lock().map_err(|_|"Preview unavailable")?.take().ok_or("No verified package selected")?;
  open(&app)?.import_package(snap.path()).map_err(|e|e.to_string())
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] fn vault_cancel_package(app:AppHandle)->Result<(),String>{let pending=app.state::<PendingPack>();pending.0.lock().map_err(|_|"Preview unavailable")?.take();Ok(())}


#[tauri::command] fn registry_list(app:AppHandle)->Result<serde_json::Value,String>{open(&app)?.registry_list().map_err(|e|e.to_string())}
#[tauri::command] fn registry_upsert(app:AppHandle,record:serde_json::Value)->Result<String,String>{open(&app)?.registry_upsert(record).map_err(|e|e.to_string())}


#[derive(Default)] struct PendingObject(std::sync::Mutex<Option<serde_json::Value>>);
#[tauri::command] async fn registry_export_object(app:AppHandle,id:String,include_source:bool,include_private:bool)->Result<bool,String>{
 tauri::async_runtime::spawn_blocking(move||{
  let Some(target)=app.dialog().file().add_filter("ARK passport",&["arkobject"]).set_file_name("ARK-object.arkobject").blocking_save_file() else{return Ok(false)};
  open(&app)?.export_object(&id,&target.into_path().map_err(|e|e.to_string())?,include_source,include_private).map_err(|e|e.to_string())?;Ok(true)
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn registry_preview_object(app:AppHandle)->Result<Option<serde_json::Value>,String>{
 tauri::async_runtime::spawn_blocking(move||{
  let Some(source)=app.dialog().file().add_filter("ARK passport",&["arkobject"]).blocking_pick_file() else{return Ok(None)};
  let envelope=Vault::read_object_packet(&source.into_path().map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
  let summary=Vault::inspect_object_packet(&envelope).map_err(|e|e.to_string())?;
  let pending=app.state::<PendingObject>();*pending.0.lock().map_err(|_|"Preview unavailable")?=Some(envelope);Ok(Some(summary))
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] fn registry_confirm_object(app:AppHandle)->Result<String,String>{
 let pending=app.state::<PendingObject>();let packet=pending.0.lock().map_err(|_|"Preview unavailable")?.take().ok_or("No verified passport selected")?;
 open(&app)?.import_object_packet(&packet).map_err(|e|e.to_string())
}
#[tauri::command] fn registry_cancel_object(app:AppHandle)->Result<(),String>{app.state::<PendingObject>().0.lock().map_err(|_|"Preview unavailable")?.take();Ok(())}


#[derive(Default)] struct PendingSync {index:std::sync::Mutex<Option<serde_json::Value>>,delta:std::sync::Mutex<Option<serde_json::Value>>}
#[tauri::command] fn sync_status(app:AppHandle)->Result<serde_json::Value,String>{
 let v=open(&app)?;let docs=v.setting("knowledge").map_err(|e|e.to_string())?.unwrap_or_else(||serde_json::json!([]));let notices=v.setting("sync_notices").map_err(|e|e.to_string())?.unwrap_or_else(||serde_json::json!([]));
 Ok(serde_json::json!({"local_count":docs.as_array().map(|a|a.len()).unwrap_or(0),"notices":notices}))
}
#[tauri::command] async fn sync_export_index(app:AppHandle)->Result<bool,String>{
 tauri::async_runtime::spawn_blocking(move||{let Some(p)=app.dialog().file().add_filter("ARK inventory",&["arkindex"]).set_file_name("ARK-inventory.arkindex").blocking_save_file() else{return Ok(false)};
 open(&app)?.sync_export_index(&p.into_path().map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;Ok(true)}).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn sync_select_index(app:AppHandle)->Result<Option<serde_json::Value>,String>{
 tauri::async_runtime::spawn_blocking(move||{let Some(p)=app.dialog().file().add_filter("ARK inventory",&["arkindex"]).blocking_pick_file() else{return Ok(None)};
 let index=Vault::sync_read(&p.into_path().map_err(|e|e.to_string())?,"ARK-INDEX-1").map_err(|e|e.to_string())?;
 let summary=open(&app)?.sync_candidates(&index).map_err(|e|e.to_string())?;
 let pending=app.state::<PendingSync>();*pending.index.lock().map_err(|_|"Inventory unavailable")?=Some(index);Ok(Some(summary))}).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn sync_export_delta(app:AppHandle,selected:Vec<String>)->Result<Option<serde_json::Value>,String>{
 tauri::async_runtime::spawn_blocking(move||{let pending=app.state::<PendingSync>();let index=pending.index.lock().map_err(|_|"Inventory unavailable")?.clone().ok_or("Select receiver inventory first")?;
 let Some(p)=app.dialog().file().add_filter("ARK delta",&["arkdelta"]).set_file_name("ARK-update.arkdelta").blocking_save_file() else{return Ok(None)};
 open(&app)?.sync_export_delta(&index,&selected,&p.into_path().map_err(|e|e.to_string())?).map(Some).map_err(|e|e.to_string())}).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn sync_preview_delta(app:AppHandle)->Result<Option<serde_json::Value>,String>{
 tauri::async_runtime::spawn_blocking(move||{let Some(p)=app.dialog().file().add_filter("ARK delta",&["arkdelta"]).blocking_pick_file() else{return Ok(None)};
 let delta=Vault::sync_read(&p.into_path().map_err(|e|e.to_string())?,"ARK-DELTA-1").map_err(|e|e.to_string())?;
 let summary=open(&app)?.sync_preview_delta(&delta).map_err(|e|e.to_string())?;
 let pending=app.state::<PendingSync>();*pending.delta.lock().map_err(|_|"Delta unavailable")?=Some(delta);Ok(Some(summary))}).await.map_err(|e|e.to_string())?
}
#[tauri::command] fn sync_confirm_delta(app:AppHandle)->Result<serde_json::Value,String>{
 let pending=app.state::<PendingSync>();let delta=pending.delta.lock().map_err(|_|"Delta unavailable")?.take().ok_or("No delta selected")?;
 open(&app)?.sync_import_delta(&delta).map_err(|e|e.to_string())
}
#[tauri::command] fn sync_cancel_delta(app:AppHandle)->Result<(),String>{app.state::<PendingSync>().delta.lock().map_err(|_|"Delta unavailable")?.take();Ok(())}


#[derive(Default)] struct PendingBits{index:std::sync::Mutex<Option<serde_json::Value>>,delta:std::sync::Mutex<Option<tempfile::NamedTempFile>>}
#[tauri::command] async fn chunk_export_index(app:AppHandle)->Result<bool,String>{
 tauri::async_runtime::spawn_blocking(move||{let Some(p)=app.dialog().file().add_filter("ARK chunk inventory",&["arkchunks"]).set_file_name("ARK-chunks.arkchunks").blocking_save_file() else{return Ok(false)};
 open(&app)?.chunk_export_index(&p.into_path().map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;Ok(true)}).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn chunk_select_index(app:AppHandle)->Result<Option<serde_json::Value>,String>{
 tauri::async_runtime::spawn_blocking(move||{let Some(p)=app.dialog().file().add_filter("ARK chunk inventory",&["arkchunks"]).blocking_pick_file() else{return Ok(None)};
 let index=Vault::sync_read(&p.into_path().map_err(|e|e.to_string())?,"ARK-CHUNKS-1").map_err(|e|e.to_string())?;
 let summary=open(&app)?.chunk_candidates(&index).map_err(|e|e.to_string())?;
 *app.state::<PendingBits>().index.lock().map_err(|_|"Inventory unavailable")?=Some(index);Ok(Some(summary))}).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn chunk_export_delta(app:AppHandle,selected:Vec<i64>)->Result<Option<serde_json::Value>,String>{
 tauri::async_runtime::spawn_blocking(move||{let index=app.state::<PendingBits>().index.lock().map_err(|_|"Inventory unavailable")?.clone().ok_or("Select receiver inventory first")?;
 let Some(p)=app.dialog().file().add_filter("ARK binary delta",&["arkbits"]).set_file_name("ARK-files.arkbits").blocking_save_file() else{return Ok(None)};
 open(&app)?.chunk_export_delta(&index,&selected,&p.into_path().map_err(|e|e.to_string())?).map(Some).map_err(|e|e.to_string())}).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn chunk_preview_delta(app:AppHandle)->Result<Option<serde_json::Value>,String>{
 tauri::async_runtime::spawn_blocking(move||{use std::io::Read;let Some(p)=app.dialog().file().add_filter("ARK binary delta",&["arkbits"]).blocking_pick_file() else{return Ok(None)};
 let src=p.into_path().map_err(|e|e.to_string())?;let mut snap=tempfile::NamedTempFile::new().map_err(|e|e.to_string())?;
 let mut input=std::fs::File::open(src).map_err(|e|e.to_string())?.take(128*1024*1024+1);
 if std::io::copy(&mut input,snap.as_file_mut()).map_err(|e|e.to_string())?>128*1024*1024{return Err("Delta exceeds pilot limit".into());}
 snap.as_file().sync_all().map_err(|e|e.to_string())?;
 let summary=open(&app)?.chunk_preview_delta(snap.path()).map_err(|e|e.to_string())?;
 *app.state::<PendingBits>().delta.lock().map_err(|_|"Delta unavailable")?=Some(snap);Ok(Some(summary))
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn chunk_confirm_delta(app:AppHandle)->Result<serde_json::Value,String>{
 tauri::async_runtime::spawn_blocking(move||{let delta=app.state::<PendingBits>().delta.lock().map_err(|_|"Delta unavailable")?.take().ok_or("No delta selected")?;
 open(&app)?.chunk_import_delta(delta.path()).map_err(|e|e.to_string())}).await.map_err(|e|e.to_string())?
}
#[tauri::command] fn chunk_cancel_delta(app:AppHandle)->Result<(),String>{app.state::<PendingBits>().delta.lock().map_err(|_|"Delta unavailable")?.take();Ok(())}


#[tauri::command] fn sync_review_details(app:AppHandle,id:String)->Result<serde_json::Value,String>{open(&app)?.sync_review_details(&id).map_err(|e|e.to_string())}
#[tauri::command] fn sync_record_review(app:AppHandle,id:String,snapshot:String,decision:String,selected:Option<String>,reason:String)->Result<serde_json::Value,String>{
 open(&app)?.sync_record_review(&id,&snapshot,&decision,selected.as_deref(),&reason).map_err(|e|e.to_string())
}


#[derive(Default)] struct PendingSignature(std::sync::Mutex<Option<serde_json::Value>>);
fn identity_path(app:&AppHandle)->Result<std::path::PathBuf,String>{
 Ok(if let Some(s)=app.try_state::<SmokeState>(){s.temp.path().join("node-identity.pk8")}else{app.path().app_data_dir().map_err(|e|e.to_string())?.join("identity").join("node-identity.pk8")})
}
#[tauri::command] fn identity_status(app:AppHandle)->Result<serde_json::Value,String>{
 let mut status=identity::status(&identity_path(&app)?).map_err(|e|e.to_string())?;status["peers"]=open(&app)?.peer_keys().map_err(|e|e.to_string())?;Ok(status)
}
#[tauri::command] fn identity_create(app:AppHandle)->Result<serde_json::Value,String>{identity::create(&identity_path(&app)?).map_err(|e|e.to_string())?;identity_status(app.clone())}
#[tauri::command] async fn identity_sign(app:AppHandle)->Result<Option<serde_json::Value>,String>{
 tauri::async_runtime::spawn_blocking(move||{let Some(f)=app.dialog().file().add_filter("ARK exchange",&["arkdelta","arkbits","arkindex","arkchunks","arkobject","arkpack","arkcapsule"]).blocking_pick_file() else{return Ok(None)};
 let Some(s)=app.dialog().file().add_filter("ARK signature",&["arksig"]).set_file_name("ARK-package.arksig").blocking_save_file() else{return Ok(None)};
 identity::sign(&identity_path(&app)?,&f.into_path().map_err(|e|e.to_string())?,&s.into_path().map_err(|e|e.to_string())?).map(Some).map_err(|e|e.to_string())}).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn identity_verify(app:AppHandle)->Result<Option<serde_json::Value>,String>{
 tauri::async_runtime::spawn_blocking(move||{let pending=app.state::<PendingSignature>();pending.0.lock().map_err(|_|"Verification unavailable")?.take();
 let Some(f)=app.dialog().file().add_filter("ARK exchange",&["arkdelta","arkbits","arkindex","arkchunks","arkobject","arkpack","arkcapsule"]).blocking_pick_file() else{return Ok(None)};
 let Some(s)=app.dialog().file().add_filter("ARK signature",&["arksig"]).blocking_pick_file() else{return Ok(None)};
 let mut result=identity::verify(&f.into_path().map_err(|e|e.to_string())?,&s.into_path().map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
 result["peer_status"]=serde_json::Value::String(open(&app)?.peer_key_status(result["fingerprint"].as_str().ok_or("Invalid verification")?).map_err(|e|e.to_string())?);
 *pending.0.lock().map_err(|_|"Verification unavailable")?=Some(result.clone());Ok(Some(result))}).await.map_err(|e|e.to_string())?
}
#[tauri::command] fn identity_pin(app:AppHandle,fingerprint:String,label:String)->Result<serde_json::Value,String>{
 let pending=app.state::<PendingSignature>();let verified=pending.0.lock().map_err(|_|"Verification unavailable")?.clone().ok_or("Verify a signed package first")?;
 open(&app)?.pin_peer(&verified,&fingerprint,&label).map_err(|e|e.to_string())?;identity_status(app.clone())
}
#[tauri::command] fn identity_contact_create(app:AppHandle,window:tauri::WebviewWindow)->Result<String,String>{
 if window.label()!="main"{return Err("Main control only".into())}
 identity::contact_create(&identity_path(&app)?).map_err(|e|e.to_string())
}
#[tauri::command] fn identity_contact_preview(app:AppHandle,window:tauri::WebviewWindow,card:String)->Result<serde_json::Value,String>{
 if window.label()!="main"{return Err("Main control only".into())}
 let mut v=identity::contact_verify(&card).map_err(|e|e.to_string())?;
 let local=identity::status(&identity_path(&app)?).map_err(|e|e.to_string())?;
 let fp=v["fingerprint"].as_str().ok_or("Missing verified fingerprint")?;
 let own=local["fingerprint"]==fp;let status=open(&app)?.peer_key_status(fp).map_err(|e|e.to_string())?;
 v["own_key"]=own.into();v["peer_status"]=status.into();Ok(v)
}
#[tauri::command] fn identity_contact_pin(app:AppHandle,window:tauri::WebviewWindow,card:String,expected_card_sha:String,fingerprint:String,label:String)->Result<serde_json::Value,String>{
 let v=identity_contact_preview(app.clone(),window,card)?;
 if v["card_sha256"]!=expected_card_sha||v["own_key"]!=false||v["peer_status"]!="unknown"{return Err("Contact changed, is local, or is already registered".into())}
 open(&app)?.pin_peer(&v,&fingerprint,&label).map_err(|e|e.to_string())?;identity_status(app)
}
#[tauri::command] fn identity_revoke(app:AppHandle,fingerprint:String)->Result<serde_json::Value,String>{
 open(&app)?.revoke_peer(&fingerprint).map_err(|e|e.to_string())?;identity_status(app.clone())
}


struct SignedSnapshot{package:tempfile::NamedTempFile,signature:tempfile::NamedTempFile,expected:serde_json::Value}
#[derive(Default)] struct PendingSignedReceive(std::sync::Mutex<Option<SignedSnapshot>>);
fn signed_snapshot(path:&std::path::Path,suffix:&str,limit:u64)->Result<tempfile::NamedTempFile,String>{
 use std::io::Read;let mut src=std::fs::File::open(path).map_err(|e|e.to_string())?.take(limit+1);
 let mut tmp=tempfile::Builder::new().suffix(suffix).tempfile().map_err(|e|e.to_string())?;
 if std::io::copy(&mut src,tmp.as_file_mut()).map_err(|e|e.to_string())?>limit{return Err("Signed package exceeds pilot limit".into());}
 tmp.as_file().sync_all().map_err(|e|e.to_string())?;Ok(tmp)
}
#[tauri::command] async fn signed_receive_preview(app:AppHandle)->Result<Option<serde_json::Value>,String>{
 tauri::async_runtime::spawn_blocking(move||{
 let pending=app.state::<PendingSignedReceive>();pending.0.lock().map_err(|_|"Preview unavailable")?.take();
 let Some(f)=app.dialog().file().add_filter("ARK signed exchange",&["arkdelta","arkbits","arkcapsule"]).blocking_pick_file() else{return Ok(None)};
 let Some(s)=app.dialog().file().add_filter("ARK signature",&["arksig"]).blocking_pick_file() else{return Ok(None)};
 let path=f.into_path().map_err(|e|e.to_string())?;let ext=path.extension().and_then(|x|x.to_str()).unwrap_or_default().to_ascii_lowercase();
 let limit=match ext.as_str(){"arkdelta"=>4*1024*1024,"arkbits"=>128*1024*1024,"arkcapsule"=>9*1024*1024,_=>return Err("Unsupported signed package".into())};
 let package=signed_snapshot(&path,&format!(".{ext}"),limit)?;let signature=signed_snapshot(&s.into_path().map_err(|e|e.to_string())?,".arksig",8192)?;
 let expected=open(&app)?.signed_preview(package.path(),signature.path()).map_err(|e|e.to_string())?;
 *pending.0.lock().map_err(|_|"Preview unavailable")?=Some(SignedSnapshot{package,signature,expected:expected.clone()});Ok(Some(expected))
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn signed_receive_confirm(app:AppHandle)->Result<serde_json::Value,String>{
 tauri::async_runtime::spawn_blocking(move||{let snap=app.state::<PendingSignedReceive>().0.lock().map_err(|_|"Preview unavailable")?.take().ok_or("No signed package preview")?;
 open(&app)?.signed_confirm(snap.package.path(),snap.signature.path(),&snap.expected).map_err(|e|e.to_string())
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] fn signed_receive_cancel(app:AppHandle)->Result<(),String>{app.state::<PendingSignedReceive>().0.lock().map_err(|_|"Preview unavailable")?.take();Ok(())}

#[derive(Default)] struct NodeLabLock(std::sync::Mutex<()>);
#[tauri::command] async fn node_lab_run(app:AppHandle)->Result<serde_json::Value,String>{
 tauri::async_runtime::spawn_blocking(move||{let state=app.state::<NodeLabLock>();let _guard=state.0.try_lock().map_err(|_|"Node lab already running")?;node_lab::run().map_err(|e|e.to_string())}).await.map_err(|e|e.to_string())?
}

#[tauri::command] async fn model_import(app:AppHandle)->Result<Option<Entry>,String>{
 tauri::async_runtime::spawn_blocking(move||{let Some(p)=app.dialog().file().add_filter("GLB 2.0",&["glb"]).blocking_pick_file() else{return Ok(None)};
 let path=p.into_path().map_err(|e|e.to_string())?;
 if path.extension().and_then(|e|e.to_str()).map(|e|e.to_ascii_lowercase()).as_deref()!=Some("glb")||std::fs::metadata(&path).map_err(|e|e.to_string())?.len()>8*1024*1024{return Err("Select a GLB model up to 8 MiB".into());}
 open(&app)?.import(&path).map(Some).map_err(|e|e.to_string())}).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn model_bytes(app:AppHandle,id:i64)->Result<String,String>{
 tauri::async_runtime::spawn_blocking(move||{use base64::Engine;let bytes=open(&app)?.read_glb(id).map_err(|e|e.to_string())?;Ok(base64::engine::general_purpose::STANDARD.encode(bytes))}).await.map_err(|e|e.to_string())?
}
#[tauri::command] fn model_qa_fixture(app:AppHandle)->Result<Entry,String>{
 let temp=app.try_state::<SmokeState>().ok_or("Only available in isolated QA")?;
 let p=temp.temp.path().join("civil-qa.glb");std::fs::write(&p,include_bytes!("../../frontend/assets/edu-001.glb")).map_err(|e|e.to_string())?;
 open(&app)?.import(&p).map_err(|e|e.to_string())
}


#[tauri::command] fn holostation_plan(profile:holostation::Profile)->Result<serde_json::Value,String>{let (plan,stl)=holostation::rail(&profile)?;let mut result=serde_json::to_value(plan).map_err(|e|e.to_string())?;result["preview_stl"]=serde_json::json!(stl);Ok(result)}
#[tauri::command] fn holostation_guide()->String{include_str!("../../frontend/assets/holostation-guide.md").into()}
const AIRR_LAB:&[u8]=include_bytes!("../../frontend/assets/ark-airr-optics-lab.html");
const PHONE_DISPLAY:&[u8]=include_bytes!("../../frontend/assets/ark-holostation-phone-test.html");
const AIRR_SIZING:&[u8]=include_bytes!("../../frontend/assets/ark-airr-p1-sizing.html");
const LIGHTFIELD_LAB:&[u8]=include_bytes!("../../frontend/assets/ark-lightfield-lab.html");
const AIRR_P1_SOURCE:&[u8]=include_bytes!("../../frontend/assets/ark-airr-p1-phone-source.html");
const AIRR_P1_EVIDENCE:&[u8]=include_bytes!("../../frontend/assets/ark-airr-p1-trial-evidence.html");
const AIRR_HOME_TRIAL:&[u8]=include_bytes!("../../frontend/assets/ark-airr-home-trial.html");
const AIRR_ALIGNMENT:&[u8]=include_bytes!("../../frontend/assets/ark-airr-p1-alignment.html");
const LIGHT_CONTROL:&[u8]=include_bytes!("../../frontend/assets/ark-light-control-lab.html");
const AIRR_SIDE_BY_SIDE:&[u8]=include_bytes!("../../frontend/assets/ark-airr-side-by-side.html");
const AIRR_MOVABLE_MARKER:&[u8]=include_bytes!("../../frontend/assets/ark-p1-movable-marker.html");
fn holo_aux_save(target:&std::path::Path,kind:&str)->Result<serde_json::Value,String>{
 use sha2::{Sha256,Digest};
 let data=match kind{"airr"=>AIRR_LAB,"phone"=>PHONE_DISPLAY,"sizing"=>AIRR_SIZING,"lightfield"=>LIGHTFIELD_LAB,"p1source"=>AIRR_P1_SOURCE,"p1evidence"=>AIRR_P1_EVIDENCE,"home"=>AIRR_HOME_TRIAL,"alignment"=>AIRR_ALIGNMENT,"lightcontrol"=>LIGHT_CONTROL,"sidebyside"=>AIRR_SIDE_BY_SIDE,"marker"=>AIRR_MOVABLE_MARKER,_=>return Err("Unsupported auxiliary optical mode".into())};
 let sha=format!("{:x}",Sha256::digest(data));holostation::save_exact(target,data)?;
 if std::fs::read(target).map_err(|e|e.to_string())?!=data{return Err("Optical mode export changed".into())}
 Ok(serde_json::json!({"kind":kind,"bytes":data.len(),"sha256":sha,"physical_validation":"NOT_ESTABLISHED","offline":true}))
}
#[cfg(test)]
#[test] fn optical_aux_exact_offline_exports(){
 let tmp=tempfile::tempdir().unwrap();let a=tmp.path().join("airr.html");let p=tmp.path().join("phone.html");
 let ar=holo_aux_save(&a,"airr").unwrap();let pr=holo_aux_save(&p,"phone").unwrap();
 let sz=tmp.path().join("sizing.html");let lf=tmp.path().join("lightfield.html");let sr=holo_aux_save(&sz,"sizing").unwrap();let lr=holo_aux_save(&lf,"lightfield").unwrap();assert_eq!(sr["sha256"],"a146bbcbcc65954015d673b41e1c9f3e3807f054e2498b27ad332835d17d56ee");assert_eq!(sr["bytes"],12323);assert_eq!(lr["sha256"],"e5b6f5560e75ab32dbb6d298cfa1a8f5528e9315a3a9d84bc99e4a44ff25627d");assert_eq!(lr["bytes"],92364);assert_eq!(sr["physical_validation"],"NOT_ESTABLISHED");assert_eq!(lr["physical_validation"],"NOT_ESTABLISHED");assert_eq!(std::fs::read(&sz).unwrap(),AIRR_SIZING);assert_eq!(std::fs::read(&lf).unwrap(),LIGHTFIELD_LAB);assert!(holo_aux_save(&sz,"sizing").is_err());assert!(holo_aux_save(&lf,"lightfield").is_err());
 let ps=tmp.path().join("p1source.html");let pe=tmp.path().join("p1evidence.html");let psr=holo_aux_save(&ps,"p1source").unwrap();let per=holo_aux_save(&pe,"p1evidence").unwrap();assert_eq!(psr["sha256"],"75f24ee3943fe972dca50532d2de59a0a5ce90b54452679e507f31c11c5ee438");assert_eq!(psr["bytes"],92847);assert_eq!(per["sha256"],"6d9e1e5988d6e77be63ffde06dfd0defe23836d0f28d7b3fd09d91fac210c16e");assert_eq!(per["bytes"],9263);assert_eq!(psr["physical_validation"],"NOT_ESTABLISHED");assert_eq!(per["physical_validation"],"NOT_ESTABLISHED");assert_eq!(std::fs::read(&ps).unwrap(),AIRR_P1_SOURCE);assert_eq!(std::fs::read(&pe).unwrap(),AIRR_P1_EVIDENCE);assert!(holo_aux_save(&ps,"p1source").is_err());assert!(holo_aux_save(&pe,"p1evidence").is_err());
 let ht=tmp.path().join("home.html");let hr=holo_aux_save(&ht,"home").unwrap();assert_eq!(hr["sha256"],"8bc201d9f63b49462f9ccadaf331357d93d94a945747e76a129d5c342adcf8ac");assert_eq!(hr["bytes"],14742);assert_eq!(hr["physical_validation"],"NOT_ESTABLISHED");assert!(holo_aux_save(&ht,"home").is_err());let at=tmp.path().join("alignment.html");let atr=holo_aux_save(&at,"alignment").unwrap();assert_eq!(atr["sha256"],"bb55c56f81be1038e0ee3db64d23489dd34d1adbbdb9509998f9f1c5b116f6c0");assert_eq!(atr["bytes"],15502);assert_eq!(atr["physical_validation"],"NOT_ESTABLISHED");assert!(holo_aux_save(&at,"alignment").is_err());let ct=tmp.path().join("lightcontrol.html");let cr=holo_aux_save(&ct,"lightcontrol").unwrap();assert_eq!(cr["sha256"],"df58d7d5924c16c74c43851de3b0a99b57c93093aa39dd83c0501f16671375cb");assert_eq!(cr["bytes"],9707);assert_eq!(cr["physical_validation"],"NOT_ESTABLISHED");assert!(holo_aux_save(&ct,"lightcontrol").is_err());let bt=tmp.path().join("sidebyside.html");let br=holo_aux_save(&bt,"sidebyside").unwrap();assert_eq!(br["sha256"],"4272f5d29e04621874bf66f11d85127940e98294946130adf18ad985a8bd3bf0");assert_eq!(br["bytes"],10641);assert_eq!(br["physical_validation"],"NOT_ESTABLISHED");assert!(holo_aux_save(&bt,"sidebyside").is_err());let mt=tmp.path().join("marker.html");let mr=holo_aux_save(&mt,"marker").unwrap();assert_eq!(mr["sha256"],"4c7e0838b4d368cdcd65a8e5e848e340fd56230a783fb91b6502ebf822325f0c");assert_eq!(mr["bytes"],7052);assert_eq!(mr["physical_validation"],"NOT_ESTABLISHED");assert!(holo_aux_save(&mt,"marker").is_err());assert_eq!(ar["sha256"],"2b29d97acb13436dfec7fe25824323526d526a738382aaa5c4142e56c1b5f27b");assert_eq!(ar["bytes"],23551);assert_eq!(ar["physical_validation"],"NOT_ESTABLISHED");
 assert_eq!(pr["sha256"],"84ec92dfad70bcd83e52b7e8b3540942fd50a4e0e76f12e7e020330e2a174e10");assert_eq!(pr["bytes"],90665);
 assert_eq!(std::fs::read(&a).unwrap(),AIRR_LAB);assert_eq!(std::fs::read(&p).unwrap(),PHONE_DISPLAY);
 assert!(holo_aux_save(&a,"airr").is_err());assert!(holo_aux_save(&p,"phone").is_err());assert!(holo_aux_save(&tmp.path().join("unknown.html"),"unknown").is_err());
}
#[tauri::command] async fn holostation_export_aux(app:AppHandle,kind:String)->Result<Option<serde_json::Value>,String>{
 tauri::async_runtime::spawn_blocking(move||{
 let name=match kind.as_str(){"airr"=>"ARK-AIRR-Optics-Lab.html","phone"=>"ARK-HoloStation-Phone-Test.html","sizing"=>"ARK-AIRR-P1-Sizing.html","lightfield"=>"ARK-Lightfield-Lab.html","p1source"=>"ARK-AIRR-P1-Phone-Source.html","p1evidence"=>"ARK-AIRR-P1-Trial-Evidence.html","home"=>"ARK-AIRR-Home-Trial.html","alignment"=>"ARK-AIRR-P1-Alignment.html","lightcontrol"=>"ARK-Light-Control-Lab.html","sidebyside"=>"ARK-AIRR-Side-by-Side.html","marker"=>"ARK-P1-Movable-Marker.html",_=>return Err("Unsupported auxiliary optical mode".into())};
 let Some(path)=app.dialog().file().add_filter("ARK offline optical mode",&["html"]).set_file_name(name).blocking_save_file() else{return Ok(None)};
 holo_aux_save(&path.into_path().map_err(|e|e.to_string())?,&kind).map(Some)
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] fn holostation_qa_aux_displays(app:AppHandle)->Result<serde_json::Value,String>{
 let temp=app.try_state::<SmokeState>().ok_or("Only available in isolated QA")?;
 let airr=temp.temp.path().join("qa-airr.html");let phone=temp.temp.path().join("qa-phone.html");
 let a=holo_aux_save(&airr,"airr")?;let p=holo_aux_save(&phone,"phone")?;let sz=temp.temp.path().join("qa-sizing.html");let lf=temp.temp.path().join("qa-lightfield.html");let s=holo_aux_save(&sz,"sizing")?;let l=holo_aux_save(&lf,"lightfield")?;let ps=temp.temp.path().join("qa-p1source.html");let pe=temp.temp.path().join("qa-p1evidence.html");let sr=holo_aux_save(&ps,"p1source")?;let er=holo_aux_save(&pe,"p1evidence")?;let ht=temp.temp.path().join("qa-home.html");let hr=holo_aux_save(&ht,"home")?;let at=temp.temp.path().join("qa-alignment.html");let atr=holo_aux_save(&at,"alignment")?;let ct=temp.temp.path().join("qa-lightcontrol.html");let cr=holo_aux_save(&ct,"lightcontrol")?;let bt=temp.temp.path().join("qa-sidebyside.html");let br=holo_aux_save(&bt,"sidebyside")?;let mt=temp.temp.path().join("qa-marker.html");let mr=holo_aux_save(&mt,"marker")?;
 Ok(serde_json::json!({"airr":a,"phone":p,"sizing":s,"lightfield":l,"p1source":sr,"p1evidence":er,"home":hr,"alignment":atr,"lightcontrol":cr,"sidebyside":br,"marker":mr,"no_overwrite":holo_aux_save(&mt,"marker").is_err()&&holo_aux_save(&bt,"sidebyside").is_err()&&holo_aux_save(&ct,"lightcontrol").is_err()&&holo_aux_save(&at,"alignment").is_err()&&holo_aux_save(&ht,"home").is_err()&&holo_aux_save(&airr,"airr").is_err()&&holo_aux_save(&phone,"phone").is_err()&&holo_aux_save(&sz,"sizing").is_err()&&holo_aux_save(&lf,"lightfield").is_err()&&holo_aux_save(&ps,"p1source").is_err()&&holo_aux_save(&pe,"p1evidence").is_err(),"unknown_refused":holo_aux_save(&temp.temp.path().join("unknown.html"),"unknown").is_err()}))
}
#[tauri::command] async fn holostation_export_kit(app:AppHandle)->Result<bool,String>{
 tauri::async_runtime::spawn_blocking(move||{let bytes=holostation::kit()?;let Some(target)=app.dialog().file().add_filter("ARK HoloStation", &["zip"]).set_file_name("ARK-HoloStation-P0-model-kit.zip").blocking_save_file() else{return Ok(false)};
 holostation::save_exact(&target.into_path().map_err(|e|e.to_string())?,bytes)?;Ok(true)}).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn holostation_export_rail(app:AppHandle,profile:holostation::Profile,expected_sha:String)->Result<bool,String>{
 tauri::async_runtime::spawn_blocking(move||{let (plan,bytes)=holostation::rail(&profile)?;if plan.stl_sha256!=expected_sha{return Err("Geometry changed; calculate again".into())}
 let Some(target)=app.dialog().file().add_filter("STL", &["stl"]).set_file_name("ARK-HoloStation-rail-print-twice.stl").blocking_save_file() else{return Ok(false)};
 holostation::save_exact(&target.into_path().map_err(|e|e.to_string())?,&bytes)?;Ok(true)}).await.map_err(|e|e.to_string())?
}

#[tauri::command] async fn holostation_export_3mf(app:AppHandle,profile:holostation::Profile,expected_sha:String)->Result<Option<serde_json::Value>,String>{
 tauri::async_runtime::spawn_blocking(move||{let (receipt,bytes)=holostation::rail_3mf(&profile,&expected_sha)?;
 let Some(target)=app.dialog().file().add_filter("3MF",&["3mf"]).set_file_name("ARK-HoloStation-rail-print-twice.3mf").blocking_save_file() else{return Ok(None)};
 let path=target.into_path().map_err(|e|e.to_string())?;
 if !path.extension().and_then(|v|v.to_str()).is_some_and(|x|x.eq_ignore_ascii_case("3mf")){return Err("Expected .3mf destination".into())}
 holostation::save_exact(&path,&bytes)?;Ok(Some(receipt))}).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn holostation_project_export(app:AppHandle,profile:holostation::Profile,layout:holostation::LayoutSpec,expected_sha:String)->Result<bool,String>{
 tauri::async_runtime::spawn_blocking(move||{let bytes=holostation::encode_project(profile,layout,&expected_sha)?;let Some(target)=app.dialog().file().add_filter("ARK station project",&["arkholo"]).set_file_name("ARK-HoloStation.arkholo").blocking_save_file() else{return Ok(false)};holostation::save_exact(&target.into_path().map_err(|e|e.to_string())?,&bytes)?;Ok(true)}).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn holostation_project_preview(app:AppHandle)->Result<Option<serde_json::Value>,String>{
 tauri::async_runtime::spawn_blocking(move||{let Some(target)=app.dialog().file().add_filter("ARK station project",&["arkholo"]).blocking_pick_file() else{return Ok(None)};Ok(Some(holostation::read_project(&target.into_path().map_err(|e|e.to_string())?)?))}).await.map_err(|e|e.to_string())?
}
#[tauri::command] fn holostation_project_qa(app:AppHandle,profile:holostation::Profile,layout:holostation::LayoutSpec)->Result<serde_json::Value,String>{
 let s=app.try_state::<SmokeState>().ok_or("Only available in isolated UI tests")?;let (plan,_)=holostation::rail(&profile)?;let before=holostation::encode_project(profile.clone(),layout.clone(),&plan.stl_sha256)?;
 let mut variant=profile;variant.screen_body_height_mm=if variant.screen_body_height_mm<34.{variant.screen_body_height_mm+1.}else{variant.screen_body_height_mm-1.};
 let (p,_)=holostation::rail(&variant)?;let mut new_layout=layout;new_layout.count=2;new_layout.radius=1000.;let changed=holostation::encode_project(variant,new_layout,&p.stl_sha256)?;
 let target=s.temp.path().join("station-qa.arkholo");holostation::save_exact(&target,&changed)?;
 let preview=holostation::read_project(&target)?;let overwrite_refused=holostation::save_exact(&target,&before).is_err();let mut bad:serde_json::Value=serde_json::from_slice(&changed).map_err(|e|e.to_string())?;bad["rail_sha256"]=serde_json::json!("wrong");
 Ok(serde_json::json!({"original":holostation::preview_project(&before)?,"changed":preview,"overwrite_refused":overwrite_refused,"tamper_refused":holostation::preview_project(&serde_json::to_vec(&bad).map_err(|e|e.to_string())?).is_err(),"exact":std::fs::read(target).map_err(|e|e.to_string())?==changed}))
}

#[tauri::command] fn holostation_qa_export(app:AppHandle,profile:holostation::Profile)->Result<serde_json::Value,String>{
 let s=app.try_state::<SmokeState>().ok_or("Only available in isolated UI tests")?;
 let (plan,stl)=holostation::rail(&profile)?;let kit=holostation::kit()?;
 let rail_path=s.temp.path().join("holo-qa.stl");let kit_path=s.temp.path().join("holo-qa.zip");let model_path=s.temp.path().join("holo-qa.3mf");let (receipt,model)=holostation::rail_3mf(&profile,&plan.stl_sha256)?;holostation::save_exact(&model_path,&model)?;
 holostation::save_exact(&rail_path,&stl)?;holostation::save_exact(&kit_path,kit)?;
 let exact=std::fs::read(&rail_path).map_err(|e|e.to_string())?==stl&&std::fs::read(&kit_path).map_err(|e|e.to_string())?==kit;
 let refused=holostation::save_exact(&rail_path,b"wrong").is_err();
 Ok(serde_json::json!({"plan":plan,"stl_bytes":stl.len(),"kit":holostation::kit_info()?,"exact":exact,"overwrite_refused":refused,"fabricator":receipt,"fabricator_exact":std::fs::read(&model_path).map_err(|e|e.to_string())?==model,"fabricator_overwrite_refused":holostation::save_exact(&model_path,b"wrong").is_err(),"fabricator_stale_refused":holostation::rail_3mf(&profile,&"0".repeat(64)).is_err()}))
}

#[tauri::command] fn knowledge_qa_text_import(app:AppHandle)->Result<String,String>{
 let s=app.try_state::<SmokeState>().ok_or("Only available in isolated UI tests")?;
 let p=s.temp.path().join("educational-evidence.txt");std::fs::write(&p,b"Educational civil geometry fixture: original evidence.").map_err(|e|e.to_string())?;
 open(&app)?.import_text_document(&p).map_err(|e|e.to_string())
}
#[tauri::command] fn knowledge_source_links(app:AppHandle)->Result<serde_json::Value,String>{open(&app)?.knowledge_source_links().map_err(|e|e.to_string())}
#[tauri::command] async fn knowledge_link_source(app:AppHandle,expected:serde_json::Value,file_id:i64,expected_sha:String)->Result<serde_json::Value,String>{tauri::async_runtime::spawn_blocking(move||open(&app)?.knowledge_link_source(&expected,file_id,&expected_sha).map_err(|e|e.to_string())).await.map_err(|e|e.to_string())?}
#[tauri::command] fn knowledge_unlink_source(app:AppHandle,id:String,expected_sha:String,expected_doc_hash:String)->Result<serde_json::Value,String>{open(&app)?.knowledge_unlink_source(&id,&expected_sha,&expected_doc_hash).map_err(|e|e.to_string())}
#[tauri::command] async fn knowledge_restore_source(app:AppHandle,expected:serde_json::Value)->Result<bool,String>{
 tauri::async_runtime::spawn_blocking(move||{
  let id=expected["id"].as_str().ok_or("Invalid source link")?;let links=open(&app)?.knowledge_source_links().map_err(|e|e.to_string())?;
  let link=links.as_array().ok_or("Invalid links")?.iter().find(|r|r["id"]==id&&r["status"]=="available"&&r["sha256"]==expected["sha256"]&&r["doc_hash"]==expected["doc_hash"]).ok_or("Source changed; refresh")?;
  let name=link["name"].as_str().ok_or("Invalid filename")?;let Some(target)=app.dialog().file().set_file_name(name).blocking_save_file() else{return Ok(false)};
  open(&app)?.knowledge_restore_source(&expected,&target.into_path().map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;Ok(true)
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] fn registry_model_links(app:AppHandle)->Result<serde_json::Value,String>{open(&app)?.registry_model_links().map_err(|e|e.to_string())}
#[tauri::command] fn registry_link_model(app:AppHandle,record_id:String,file_id:i64,expected_model:String,expected_revision:String)->Result<serde_json::Value,String>{open(&app)?.registry_link_model(&record_id,file_id,&expected_model,&expected_revision).map_err(|e|e.to_string())}
#[tauri::command] fn registry_unlink_model(app:AppHandle,record_id:String,expected_sha:String)->Result<serde_json::Value,String>{open(&app)?.registry_unlink_model(&record_id,&expected_sha).map_err(|e|e.to_string())}
#[tauri::command] async fn registry_open_model(app:AppHandle,record_id:String)->Result<serde_json::Value,String>{tauri::async_runtime::spawn_blocking(move||open(&app)?.registry_open_model(&record_id).map_err(|e|e.to_string())).await.map_err(|e|e.to_string())?}


struct CapsuleSnapshot{file:tempfile::NamedTempFile,expected:serde_json::Value,allow_import:bool}
#[derive(Default)] struct PendingCapsule(std::sync::Mutex<Option<CapsuleSnapshot>>);
struct PocketNoteSnapshot{bytes:Vec<u8>,preview:serde_json::Value,capsule_sha:String}
#[derive(Default)] struct PendingPocketNote(std::sync::Mutex<Option<PocketNoteSnapshot>>);
#[derive(Default)] struct PendingPocketReview(std::sync::Mutex<Option<serde_json::Value>>);
#[derive(Default)] struct PendingPocketDraft(std::sync::Mutex<Option<serde_json::Value>>);
fn clear_pocket_note(app:&AppHandle)->Result<(),String>{app.state::<PendingPocketNote>().0.lock().map_err(|_|"Observation preview unavailable")?.take();Ok(())}
fn pocket_note_select(app:&AppHandle,expected_capsule_sha:&str,bytes:Vec<u8>)->Result<serde_json::Value,String>{
 let p=app.state::<PendingCapsule>();let snap=p.0.lock().map_err(|_|"Capsule preview unavailable")?;
 let c=snap.as_ref().ok_or("Open a verified capsule first")?;if !c.allow_import||c.expected["sha256"]!=expected_capsule_sha{return Err("Select the exact normal capsule preview first".into())}
 let preview=open(app)?.pocket_note_preview(c.file.path(),expected_capsule_sha,&bytes).map_err(|e|e.to_string())?;
 *app.state::<PendingPocketNote>().0.lock().map_err(|_|"Observation preview unavailable")?=Some(PocketNoteSnapshot{bytes,preview:preview.clone(),capsule_sha:expected_capsule_sha.to_owned()});
 Ok(preview)
}
#[tauri::command] async fn pocket_note_preview(app:AppHandle,expected_capsule_sha:String)->Result<Option<serde_json::Value>,String>{
 tauri::async_runtime::spawn_blocking(move||{
 clear_pocket_note(&app)?;
 let Some(path)=app.dialog().file().add_filter("ARK Pocket observation",&["json"]).blocking_pick_file() else{return Ok(None)};
 let file=signed_snapshot(&path.into_path().map_err(|e|e.to_string())?,".json",crate::pocket_notes::MAX_INPUT as u64)?;
 let bytes=std::fs::read(file.path()).map_err(|e|e.to_string())?;
 pocket_note_select(&app,&expected_capsule_sha,bytes).map(Some)
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] fn pocket_note_confirm(app:AppHandle,expected_capsule_sha:String,expected_note_sha:String,confirmed:bool)->Result<serde_json::Value,String>{
 if !confirmed{return Err("Explicit observation confirmation required".into())}
 let p=app.state::<PendingPocketNote>();let note=p.0.lock().map_err(|_|"Observation preview unavailable")?.take().ok_or("Preview the observation first")?;
 if note.capsule_sha!=expected_capsule_sha||note.preview["id"]!=expected_note_sha{return Err("Observation preview changed".into())}
 let c=app.state::<PendingCapsule>();let snap=c.0.lock().map_err(|_|"Capsule preview unavailable")?;
 let s=snap.as_ref().ok_or("Capsule preview unavailable")?;if !s.allow_import||s.expected["sha256"]!=expected_capsule_sha{return Err("Capsule preview changed".into())}
 open(&app)?.pocket_note_confirm(s.file.path(),&expected_capsule_sha,&note.bytes,&note.preview).map_err(|e|e.to_string())
}
#[tauri::command] fn pocket_note_cancel(app:AppHandle)->Result<(),String>{clear_pocket_note(&app)}
#[tauri::command] fn pocket_review_preview(app:AppHandle,id:String,decision:String,reason:String)->Result<serde_json::Value,String>{
 let p=app.state::<PendingPocketReview>();let mut guard=p.0.lock().map_err(|_|"Review preview unavailable")?;guard.take();
 let result=open(&app)?.pocket_review_preview(&id,&decision,&reason).map_err(|e|e.to_string())?;
 *guard=Some(result.clone());Ok(result)
}
#[tauri::command] fn pocket_review_confirm(app:AppHandle,expected:serde_json::Value,confirmed:bool)->Result<serde_json::Value,String>{
 if !confirmed{return Err("Explicit review confirmation required".into())}
 let p=app.state::<PendingPocketReview>();let saved=p.0.lock().map_err(|_|"Review preview unavailable")?.take().ok_or("Preview review first")?;
 if saved!=expected{return Err("Review preview changed".into())}
 open(&app)?.pocket_review_confirm(&expected).map_err(|e|e.to_string())
}
#[tauri::command] fn pocket_review_cancel(app:AppHandle)->Result<(),String>{app.state::<PendingPocketReview>().0.lock().map_err(|_|"Review preview unavailable")?.take();Ok(())}
fn pocket_draft_check(app:&AppHandle,id:&str,expected_capsule_sha:&str,text:&str)->Result<serde_json::Value,String>{
 let p=app.state::<PendingCapsule>();let snap=p.0.lock().map_err(|_|"Capsule preview unavailable")?;
 let c=snap.as_ref().ok_or("Open the exact original capsule first")?;if !c.allow_import||c.expected["sha256"]!=expected_capsule_sha{return Err("Exact normal capsule preview required".into())}
 open(app)?.pocket_draft_preview(c.file.path(),expected_capsule_sha,id,text).map_err(|e|e.to_string())
}
#[tauri::command] fn pocket_draft_preview(app:AppHandle,id:String,expected_capsule_sha:String,text:String)->Result<serde_json::Value,String>{
 let p=app.state::<PendingPocketDraft>();p.0.lock().map_err(|_|"Draft preview unavailable")?.take();
 let result=pocket_draft_check(&app,&id,&expected_capsule_sha,&text)?;
 *p.0.lock().map_err(|_|"Draft preview unavailable")?=Some(result.clone());Ok(result)
}
#[tauri::command] fn pocket_draft_cancel(app:AppHandle)->Result<(),String>{app.state::<PendingPocketDraft>().0.lock().map_err(|_|"Draft preview unavailable")?.take();Ok(())}
#[tauri::command] async fn pocket_draft_export(app:AppHandle,expected:serde_json::Value,confirmed:bool)->Result<Option<serde_json::Value>,String>{
 if !confirmed{return Err("Explicit draft export confirmation required".into())}
 tauri::async_runtime::spawn_blocking(move||{
 let p=app.state::<PendingPocketDraft>();let saved=p.0.lock().map_err(|_|"Draft preview unavailable")?.take().ok_or("Preview the draft first")?;
 if saved!=expected{return Err("Draft preview changed".into())}
 let v=&expected["payload"];let id=v["observation_sha256"].as_str().ok_or("Missing observation")?;let sha=v["capsule_manifest_sha256"].as_str().ok_or("Missing capsule")?;let text=v["draft"].as_str().ok_or("Missing draft")?;
 if pocket_draft_check(&app,id,sha,text)?!=expected{return Err("Draft or review changed, preview again".into())}
 let Some(target)=app.dialog().file().add_filter("Private unverified ARK draft",&["json"]).set_file_name("ARK-private-draft.json").blocking_save_file() else{return Ok(None)};
 if pocket_draft_check(&app,id,sha,text)?!=expected{return Err("Draft or review changed, preview again".into())}
 let bytes=serde_json::to_vec_pretty(&expected).map_err(|e|e.to_string())?;
 holostation::save_exact(&target.into_path().map_err(|e|e.to_string())?,&bytes)?;
 Ok(Some(serde_json::json!({"bytes":bytes.len(),"sha256":crate::pocket_notes::digest(&bytes),"trust":"PRIVATE_UNVERIFIED_DRAFT","knowledge_approved":false})))
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn core_index_preview(app:AppHandle)->Result<Option<serde_json::Value>,String>{
 tauri::async_runtime::spawn_blocking(move||{
 let Some(p)=app.dialog().file().add_filter("ARK Core catalogue index",&["arkcoreindex"]).blocking_pick_file() else{return Ok(None)};
 core_index::read(&p.into_path().map_err(|e|e.to_string())?).map(Some).map_err(|e|e.to_string())
 }).await.map_err(|e|e.to_string())?
}

fn supplied_core_receipt(app:&AppHandle,expected:Option<&serde_json::Value>)->Result<Option<serde_json::Value>,String>{
 let Some(expected)=expected else{return Ok(None)};
 let proven=app.state::<PendingCoreReceipt>().0.lock().map_err(|_|"Core receipt unavailable")?.clone().ok_or("Verify the signed catalogue first")?;
 if &proven!=expected||proven["schema"]!="ARK-CORE-INDEX-RECEIPT-1"||proven["signature_valid"]!=true||proven["content_trust"]!="UNVERIFIED_CONTENT"{return Err("Verified catalogue receipt changed; verify again".into())}
 Ok(Some(proven))
}
#[tauri::command] async fn core_local_preview(app:AppHandle,port:u16,token:String,expected_receipt:Option<serde_json::Value>)->Result<serde_json::Value,String>{
 let token=zeroize::Zeroizing::new(token);
 tauri::async_runtime::spawn_blocking(move||{
 let prior=supplied_core_receipt(&app,expected_receipt.as_ref())?;
 let mut v=core_client::index(port,token.as_str()).map_err(|e|e.to_string())?;
 if let Some(prior)=prior{if supplied_core_receipt(&app,Some(&prior))?!=Some(prior.clone()){return Err("Verified receipt changed".into())}core_client::bind_verified_catalogue(&mut v,&prior).map_err(|e|e.to_string())?;}
 Ok(v)
 }).await.map_err(|e|e.to_string())?
}

#[tauri::command] async fn core_local_download(app:AppHandle,port:u16,token:String,index_sha:String,id:String,expected_receipt:Option<serde_json::Value>)->Result<Option<serde_json::Value>,String>{
 let token=zeroize::Zeroizing::new(token);
 tauri::async_runtime::spawn_blocking(move||{
 let prior=supplied_core_receipt(&app,expected_receipt.as_ref())?;if let Some(ref r)=prior{if r["index_sha256"]!=index_sha{return Err("Selected live index differs from signed receipt".into())}}let mut verified=core_client::download(port,token.as_str(),&index_sha,&id).map_err(|e|e.to_string())?;
 drop(token);
 if let Some(ref r)=prior{supplied_core_receipt(&app,Some(r))?;verified.receipt["catalogue_authentication"]="SIGNATURE_MATCHES_EXPECTED_FINGERPRINT".into();verified.receipt["catalogue_signer_fingerprint"]=r["signer_fingerprint"].clone();}
 let Some(parent)=app.dialog().file().set_title("Save verified Core capsule and signature into a NEW folder").blocking_pick_folder() else{return Ok(None)};
 if let Some(ref r)=prior{supplied_core_receipt(&app,Some(r))?;}
 let parent=parent.into_path().map_err(|e|e.to_string())?;
 let target=tempfile::Builder::new().prefix("ARK-Core-").tempdir_in(&parent).map_err(|e|e.to_string())?;
 for name in ["package.arkcapsule","package.arksig"]{
  let b=std::fs::read(verified.directory.path().join(name)).map_err(|e|e.to_string())?;
  holostation::save_exact(&target.path().join(name),&b)?;
 }
 let b=serde_json::to_vec_pretty(&verified.receipt).map_err(|e|e.to_string())?;
 holostation::save_exact(&target.path().join("verification.json"),&b)?;
 let mut receipt=verified.receipt;
 receipt["folder"]=target.keep().to_string_lossy().to_string().into();
 Ok(Some(receipt))
 }).await.map_err(|e|e.to_string())?
}

#[derive(Default)] struct PendingCoreReceipt(std::sync::Mutex<Option<serde_json::Value>>);
#[tauri::command] async fn core_index_signed_preview(app:AppHandle,expected_fingerprint:String,compare_previous:bool)->Result<Option<serde_json::Value>,String>{
 tauri::async_runtime::spawn_blocking(move||{
 app.state::<PendingCoreReceipt>().0.lock().map_err(|_|"Core receipt unavailable")?.take();
 let Some(i)=app.dialog().file().add_filter("ARK Core catalogue index",&["arkcoreindex"]).blocking_pick_file() else{return Ok(None)};
 let Some(s)=app.dialog().file().add_filter("ARK Core catalogue signature",&["arkcoreindexsig"]).blocking_pick_file() else{return Ok(None)};
 let previous=if compare_previous{let Some(p)=app.dialog().file().add_filter("Previously verified Core receipt",&["json"]).blocking_pick_file() else{return Ok(None)};Some(p.into_path().map_err(|e|e.to_string())?)}else{None};
 let v=core_index::verify_paths(&i.into_path().map_err(|e|e.to_string())?,&s.into_path().map_err(|e|e.to_string())?,&expected_fingerprint,previous.as_deref()).map_err(|e|e.to_string())?;
 *app.state::<PendingCoreReceipt>().0.lock().map_err(|_|"Core receipt unavailable")?=Some(v["signature_receipt"].clone());Ok(Some(v))
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn core_index_save_receipt(app:AppHandle,receipt:serde_json::Value)->Result<Option<serde_json::Value>,String>{
 // Receipt is a comparison record, not a credential and not proof of technical knowledge.
 tauri::async_runtime::spawn_blocking(move||{
 let saved=app.state::<PendingCoreReceipt>().0.lock().map_err(|_|"Core receipt unavailable")?.clone().ok_or("Verify the index first")?;if saved!=receipt{return Err("Verified receipt changed".into())}
 if receipt["schema"]!="ARK-CORE-INDEX-RECEIPT-1"||receipt["signature_valid"]!=true||receipt["content_trust"]!="UNVERIFIED_CONTENT"{return Err("Invalid local receipt".into())}
 let Some(p)=app.dialog().file().add_filter("Core comparison receipt",&["json"]).set_file_name("ARK-Core-index-receipt.json").blocking_save_file() else{return Ok(None)};
 let b=serde_json::to_vec_pretty(&receipt).map_err(|e|e.to_string())?;if b.len()>8192{return Err("Receipt size invalid".into())}
 holostation::save_exact(&p.into_path().map_err(|e|e.to_string())?,&b)?;
 Ok(Some(serde_json::json!({"bytes":b.len(),"sha256":crate::pocket_notes::digest(&b)})))
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] fn core_index_signed_qa_demo(app:AppHandle)->Result<serde_json::Value,String>{
 app.try_state::<SmokeState>().ok_or("Only available in isolated QA")?;
 let v=core_index::verify_signed(include_bytes!("../../ARK-Core-P0/fixtures/ARK-Core-Civil-Demo.arkcoreindex"),include_bytes!("../../ARK-Core-P0/fixtures/ARK-Core-Civil-Demo-test.arkcoreindexsig"),include_str!("../../ARK-Core-P0/fixtures/TEST-CORE-FINGERPRINT.txt").trim(),None).map_err(|e|e.to_string())?;
 *app.state::<PendingCoreReceipt>().0.lock().map_err(|_|"Core receipt unavailable")?=Some(v["signature_receipt"].clone());Ok(v)
}
#[tauri::command] fn core_index_qa_demo(app:AppHandle)->Result<serde_json::Value,String>{
 app.try_state::<SmokeState>().ok_or("Only available in isolated QA")?;
 core_index::parse(include_bytes!("../../ARK-Core-P0/fixtures/ARK-Core-Civil-Demo.arkcoreindex")).map_err(|e|e.to_string())
}
#[tauri::command] fn pocket_note_list(app:AppHandle)->Result<serde_json::Value,String>{open(&app)?.pocket_note_list().map_err(|e|e.to_string())}
#[tauri::command] async fn pocket_note_export(app:AppHandle,id:String)->Result<Option<serde_json::Value>,String>{
 tauri::async_runtime::spawn_blocking(move||{
 let bytes=open(&app)?.pocket_note_original(&id).map_err(|e|e.to_string())?;
 let Some(target)=app.dialog().file().add_filter("Exact ARK observation",&["json"]).set_file_name("ARK-Pocket-observation.json").blocking_save_file() else{return Ok(None)};
 holostation::save_exact(&target.into_path().map_err(|e|e.to_string())?,&bytes)?;
 Ok(Some(serde_json::json!({"bytes":bytes.len(),"sha256":id})))
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] fn pocket_note_qa_preview(app:AppHandle,expected_capsule_sha:String)->Result<serde_json::Value,String>{
 app.try_state::<SmokeState>().ok_or("Only available in isolated QA")?;
 let bytes={let p=app.state::<PendingCapsule>();let snap=p.0.lock().map_err(|_|"Capsule preview unavailable")?;let s=snap.as_ref().ok_or("No capsule")?;
 let receipt=Vault::capsule_recovery_receipt(s.file.path()).map_err(|e|e.to_string())?;let r:serde_json::Value=serde_json::from_slice(&receipt).map_err(|e|e.to_string())?;
 serde_json::to_vec_pretty(&serde_json::json!({"schema":"ARK-POCKET-NOTE-1","capsule_manifest_sha256":r["capsule_manifest_sha256"],"object_sha256":r["object_sha256"],"created_at":"2026-12-25T06:00:00.001Z","note":"Civil education: inspect only, no technical approval.","trust":"UNVERIFIED_OBSERVATION","archive_imported":false})).map_err(|e|e.to_string())?};
 pocket_note_select(&app,&expected_capsule_sha,bytes)
}
#[tauri::command] async fn capsule_export(app:AppHandle,id:String,include_source:bool,include_private:bool)->Result<Option<serde_json::Value>,String>{
 tauri::async_runtime::spawn_blocking(move||{let Some(p)=app.dialog().file().add_filter("ARK knowledge capsule",&["arkcapsule"]).set_file_name("ARK-civil.arkcapsule").blocking_save_file() else{return Ok(None)};
 open(&app)?.capsule_export(&id,&p.into_path().map_err(|e|e.to_string())?,include_source,include_private).map(Some).map_err(|e|e.to_string())}).await.map_err(|e|e.to_string())?
}
const POCKET_READER:&[u8]=include_bytes!("../../frontend/assets/ark-pocket-p1.html");
fn pocket_reader_save(target:&std::path::Path)->Result<serde_json::Value,String>{
 use sha2::{Sha256,Digest};
 let sha=format!("{:x}",Sha256::digest(POCKET_READER));
 holostation::save_exact(target,POCKET_READER)?;
 let bytes=std::fs::read(target).map_err(|e|e.to_string())?;
 if bytes!=POCKET_READER{return Err("Pocket reader export changed".into())}
 Ok(serde_json::json!({"bytes":bytes.len(),"sha256":sha,"profile":"ARK-POCKET-P1"}))
}
#[tauri::command] async fn pocket_reader_export(app:AppHandle)->Result<Option<serde_json::Value>,String>{
 tauri::async_runtime::spawn_blocking(move||{
 let Some(p)=app.dialog().file().add_filter("ARK Pocket offline reader",&["html"]).set_file_name("ARK-Pocket-P1.html").blocking_save_file() else{return Ok(None)};
 pocket_reader_save(&p.into_path().map_err(|e|e.to_string())?).map(Some)
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn capsule_export_pocket(app:AppHandle,id:String,include_source:bool)->Result<Option<serde_json::Value>,String>{
 tauri::async_runtime::spawn_blocking(move||{
 let Some(p)=app.dialog().file().add_filter("ARK Pocket raw capsule",&["arkcapsule"]).set_file_name("ARK-Pocket.arkcapsule").blocking_save_file() else{return Ok(None)};
 open(&app)?.capsule_export_pocket(&id,&p.into_path().map_err(|e|e.to_string())?,include_source).map(Some).map_err(|e|e.to_string())
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] fn pocket_export_qa(app:AppHandle,id:String)->Result<serde_json::Value,String>{
 let temp=app.try_state::<SmokeState>().ok_or("Only available in isolated QA")?;
 let reader=temp.temp.path().join("qa-pocket-reader.html");let cap=temp.temp.path().join("qa-pocket-raw.arkcapsule");
 let reader_result=pocket_reader_save(&reader)?;
 let v=open(&app)?;let raw=v.capsule_export_pocket(&id,&cap,true).map_err(|e|e.to_string())?;
 let no_overwrite=pocket_reader_save(&reader).is_err()&&v.capsule_export_pocket(&id,&cap,true).is_err();
 let receipt=Vault::capsule_recovery_receipt(&cap).map_err(|e|e.to_string())?;
 let receipt:serde_json::Value=serde_json::from_slice(&receipt).map_err(|e|e.to_string())?;
 Ok(serde_json::json!({"reader":reader_result,"capsule":raw,"receipt":receipt,"no_overwrite":no_overwrite}))
}
fn capsule_select_path(app:&AppHandle,path:&std::path::Path)->Result<serde_json::Value,String>{capsule_select_mode(app,path,true)}
fn capsule_select_mode(app:&AppHandle,path:&std::path::Path,allow_import:bool)->Result<serde_json::Value,String>{clear_pocket_note(app)?;
 let file=signed_snapshot(path,".arkcapsule",9*1024*1024)?;
 let expected=open(app)?.capsule_preview(file.path()).map_err(|e|e.to_string())?;
 *app.state::<PendingCapsule>().0.lock().map_err(|_|"Capsule preview unavailable")?=Some(CapsuleSnapshot{file,expected:expected.clone(),allow_import});holo_panels::clear_capsule_projections(app)?;let mut view=expected;if !allow_import{view["reader_only"]=true.into();}Ok(view)
}
#[tauri::command] async fn capsule_preview(app:AppHandle)->Result<Option<serde_json::Value>,String>{
 tauri::async_runtime::spawn_blocking(move||{clear_pocket_note(&app)?;app.state::<PendingCapsule>().0.lock().map_err(|_|"Preview unavailable")?.take();holo_panels::clear_capsule_projections(&app)?;
 let Some(p)=app.dialog().file().add_filter("ARK knowledge capsule",&["arkcapsule"]).blocking_pick_file() else{return Ok(None)};
 capsule_select_path(&app,&p.into_path().map_err(|e|e.to_string())?).map(Some)}).await.map_err(|e|e.to_string())?
}
fn capsule_extract_snapshot(app:&AppHandle,expected_sha:&str,kind:&str)->Result<(Vec<u8>,String),String>{
 let state=app.state::<PendingCapsule>();let snap=state.0.lock().map_err(|_|"Preview unavailable")?;let s=snap.as_ref().ok_or("No capsule preview")?;
 if s.expected["sha256"]!=expected_sha{return Err("Capsule preview changed".into())}
 if kind=="package"{
  if s.expected["passport"]["private_included"]!=false{return Err("Exact capsule copy is restricted to packages without private passport fields".into())}
  let receipt=Vault::capsule_recovery_receipt(s.file.path()).map_err(|e|e.to_string())?;
  let r:serde_json::Value=serde_json::from_slice(&receipt).map_err(|e|e.to_string())?;
  if r["capsule_manifest_sha256"]!=expected_sha||r["integrity"]!="VERIFIED_BYTES_ONLY"{return Err("Capsule snapshot changed".into())}
  let bytes=std::fs::read(s.file.path()).map_err(|e|e.to_string())?;
  if bytes.len()>9*1024*1024||s.expected["package_bytes"].as_u64()!=Some(bytes.len() as u64){return Err("Capsule size changed".into())}
  let digest=crate::pocket_notes::digest(&bytes);return Ok((bytes,digest))
 }
 Vault::capsule_extract_content(s.file.path(),expected_sha,kind).map_err(|e|e.to_string())
}
#[tauri::command] async fn capsule_extract(app:AppHandle,expected_sha:String,kind:String)->Result<Option<serde_json::Value>,String>{
 tauri::async_runtime::spawn_blocking(move||{
 let (name,extension)=match kind.as_str(){"model"=>("ARK-capsule-original.glb","glb"),"source"=>("ARK-capsule-embedded-text.txt","txt"),"receipt"=>("ARK-capsule-integrity-receipt.json","json"),"package"=>("ARK-original.arkcapsule","arkcapsule"),_=>return Err("Unsupported extraction kind".into())};
 let (bytes,digest)=capsule_extract_snapshot(&app,&expected_sha,&kind)?;let Some(target)=app.dialog().file().add_filter("ARK capsule content",&[extension]).set_file_name(name).blocking_save_file() else{return Ok(None)};
 let state=app.state::<PendingCapsule>();let snap=state.0.lock().map_err(|_|"Preview unavailable")?;if snap.as_ref().is_none_or(|s|s.expected["sha256"]!=expected_sha){return Err("Capsule preview changed; choose again".into())}
 if kind=="package"{let current=snap.as_ref().ok_or("No capsule preview")?;let check=std::fs::read(current.file.path()).map_err(|e|e.to_string())?;if current.expected["passport"]["private_included"]!=false||crate::pocket_notes::digest(&check)!=digest{return Err("Exact capsule changed; choose again".into())}}
 holostation::save_exact(&target.into_path().map_err(|e|e.to_string())?,&bytes)?;Ok(Some(serde_json::json!({"kind":kind,"bytes":bytes.len(),"sha256":digest})))
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] fn capsule_package_qa(app:AppHandle,expected_sha:String)->Result<serde_json::Value,String>{
 let temp=app.try_state::<SmokeState>().ok_or("Only available in isolated QA")?;
 let (bytes,digest)=capsule_extract_snapshot(&app,&expected_sha,"package")?;
 let p=temp.temp.path().join("qa-cal-original.arkcapsule");holostation::save_exact(&p,&bytes)?;
 let saved=std::fs::read(&p).map_err(|e|e.to_string())?;
 let receipt=Vault::capsule_recovery_receipt(&p).map_err(|e|e.to_string())?;
 let r:serde_json::Value=serde_json::from_slice(&receipt).map_err(|e|e.to_string())?;
 Ok(serde_json::json!({"exact":saved==bytes,"sha256":digest,"receipt":r,"changed_preview_refused":capsule_extract_snapshot(&app,"incorrect","package").is_err(),"no_overwrite":holostation::save_exact(&p,&bytes).is_err(),"archive_imported":false}))
}
#[tauri::command] fn capsule_extract_qa(app:AppHandle,expected_sha:String)->Result<serde_json::Value,String>{
 let temp=app.try_state::<SmokeState>().ok_or("Only available in isolated QA")?;
 let (model,model_sha)=capsule_extract_snapshot(&app,&expected_sha,"model")?;let (source,source_sha)=capsule_extract_snapshot(&app,&expected_sha,"source")?;let (receipt,receipt_sha)=capsule_extract_snapshot(&app,&expected_sha,"receipt")?;
 for (name,bytes) in [("qa-extract.glb",model.as_slice()),("qa-embedded.txt",source.as_slice()),("qa-receipt.json",receipt.as_slice())]{let p=temp.temp.path().join(name);holostation::save_exact(&p,bytes)?;if std::fs::read(&p).map_err(|e|e.to_string())?!=bytes||holostation::save_exact(&p,bytes).is_ok(){return Err("Extraction exactness or no-overwrite check failed".into())}}
 let r:serde_json::Value=serde_json::from_slice(&receipt).map_err(|e|e.to_string())?;
 Ok(serde_json::json!({"exact_original":model==include_bytes!("../../frontend/assets/edu-001.glb"),"model_sha256":model_sha,"source_sha256":source_sha,"source_text":String::from_utf8(source).map_err(|e|e.to_string())?,"receipt_sha256":receipt_sha,"receipt":r,"changed_preview_refused":capsule_extract_snapshot(&app,"incorrect","receipt").is_err(),"no_overwrite":true}))
}
#[tauri::command] async fn capsule_read_content(app:AppHandle,expected_sha:String)->Result<serde_json::Value,String>{
 tauri::async_runtime::spawn_blocking(move||{let state=app.state::<PendingCapsule>();let snap=state.0.lock().map_err(|_|"Preview unavailable")?;let s=snap.as_ref().ok_or("No capsule preview")?;
 if s.expected["sha256"]!=expected_sha{return Err("Capsule preview changed".into())}Vault::capsule_read_content(s.file.path(),&expected_sha).map_err(|e|e.to_string())}).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn capsule_confirm(app:AppHandle)->Result<serde_json::Value,String>{
 tauri::async_runtime::spawn_blocking(move||{clear_pocket_note(&app)?;let state=app.state::<PendingCapsule>();let mut guard=state.0.lock().map_err(|_|"Preview unavailable")?;if guard.as_ref().is_some_and(|s|!s.allow_import){return Err("Shelf is read-only; open a separate import preview".into())}let snap=guard.take().ok_or("No capsule preview")?;drop(guard);holo_panels::clear_capsule_projections(&app)?;
 open(&app)?.capsule_import(snap.file.path(),Some(&snap.expected)).map_err(|e|e.to_string())}).await.map_err(|e|e.to_string())?
}
#[tauri::command] fn capsule_cancel(app:AppHandle)->Result<(),String>{clear_pocket_note(&app)?;app.state::<PendingCapsule>().0.lock().map_err(|_|"Preview unavailable")?.take();holo_panels::clear_capsule_projections(&app)?;Ok(())}
#[tauri::command] fn capsule_qa_preview(app:AppHandle,id:String)->Result<serde_json::Value,String>{
 let temp=app.try_state::<SmokeState>().ok_or("Only available in isolated QA")?;
 let p=temp.temp.path().join("qa-test.arkcapsule");open(&app)?.capsule_export_pocket(&id,&p,true).map_err(|e|e.to_string())?;capsule_select_path(&app,&p)
}


#[tauri::command] fn signed_capsule_qa_preview(app:AppHandle,id:String)->Result<serde_json::Value,String>{
 let temp=app.try_state::<SmokeState>().ok_or("Only available in isolated QA")?;
 let p=temp.temp.path().join("qa-signed.arkcapsule");let sig=temp.temp.path().join("qa-signed.arksig");
 open(&app)?.capsule_export(&id,&p,true,false).map_err(|e|e.to_string())?;
 identity::sign(&identity_path(&app)?,&p,&sig).map_err(|e|e.to_string())?;
 let v=identity::verify(&p,&sig).map_err(|e|e.to_string())?;let fp=v["fingerprint"].as_str().ok_or("Invalid verified key")?;
 open(&app)?.pin_peer(&v,fp,"Isolated QA sender").map_err(|e|e.to_string())?;
 let package=signed_snapshot(&p,".arkcapsule",9*1024*1024)?;let signature=signed_snapshot(&sig,".arksig",8192)?;
 let expected=open(&app)?.signed_preview(package.path(),signature.path()).map_err(|e|e.to_string())?;
 *app.state::<PendingSignedReceive>().0.lock().map_err(|_|"Preview unavailable")?=Some(SignedSnapshot{package,signature,expected:expected.clone()});Ok(expected)
}



fn calibration_kit_save(parent:&std::path::Path)->Result<serde_json::Value,String>{
 use sha2::{Digest,Sha256};
 let target=tempfile::Builder::new().prefix("ARK-CAL-001-").tempdir_in(parent).map_err(|e|e.to_string())?;
 let files:[(&str,&[u8],[u32;3]);3]=[
 ("cal-001-base.stl",include_bytes!("../../frontend/assets/cal-001-base.stl"),[60,40,5]),
 ("cal-001-step-a.stl",include_bytes!("../../frontend/assets/cal-001-step-a.stl"),[20,20,10]),
 ("cal-001-step-b.stl",include_bytes!("../../frontend/assets/cal-001-step-b.stl"),[20,20,20])];
 let mut records=Vec::new();
 for (name,bytes,dimensions) in files{let path=target.path().join(name);holostation::save_exact(&path,bytes)?;let saved=std::fs::read(path).map_err(|e|e.to_string())?;if saved!=bytes{return Err("CAL-001 export differs from source".into())}
 records.push(serde_json::json!({"file":name,"nominal_xyz_mm":dimensions,"bytes":bytes.len(),"sha256":format!("{:x}",Sha256::digest(bytes))}));}
 let source=include_bytes!("../../frontend/assets/cal-001-reference.txt");holostation::save_exact(&target.path().join("CAL-001-reference.txt"),source)?;
 let receipt=serde_json::json!({"schema":"ARK-CAL-001-KIT-1","revision":"R1","files":records,"units":"STL_NUMERIC_MM_Z_UP","source_sha256":format!("{:x}",Sha256::digest(source)),"physical_validation":"NOT_ESTABLISHED","manufacturing_approval":false,"note":"Three separate educational boxes. STL files have no intrinsic units; import as millimetres, inspect scale and material in the slicer, no automatic printing. Not a certified calibration gauge."});
 holostation::save_exact(&target.path().join("verification.json"),&serde_json::to_vec_pretty(&receipt).map_err(|e|e.to_string())?)?;
 let mut result=receipt;result["folder"]=target.keep().to_string_lossy().to_string().into();Ok(result)
}
#[tauri::command] async fn calibration_kit_export(app:AppHandle)->Result<Option<serde_json::Value>,String>{
 tauri::async_runtime::spawn_blocking(move||{let Some(p)=app.dialog().file().set_title("Select parent for NEW CAL-001 educational STL folder").blocking_pick_folder() else{return Ok(None)};calibration_kit_save(&p.into_path().map_err(|e|e.to_string())?).map(Some)}).await.map_err(|e|e.to_string())?
}
#[tauri::command] fn calibration_kit_qa(app:AppHandle)->Result<serde_json::Value,String>{let t=app.try_state::<SmokeState>().ok_or("Only available in isolated QA")?;calibration_kit_save(t.temp.path())}
#[tauri::command] async fn capsule_calibration_demo_preview(app:AppHandle)->Result<serde_json::Value,String>{
 tauri::async_runtime::spawn_blocking(move||{
 let temp=tempfile::tempdir().map_err(|e|e.to_string())?;let p=temp.path().join("cal-001.arkcapsule");
 Vault::demo_calibration_capsule(&p).map_err(|e|e.to_string())?;capsule_select_path(&app,&p)
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn capsule_mech_demo_preview(app:AppHandle)->Result<serde_json::Value,String>{
 tauri::async_runtime::spawn_blocking(move||{
 let temp=tempfile::tempdir().map_err(|e|e.to_string())?;let p=temp.path().join("mech-001.arkcapsule");
 Vault::demo_mech_capsule(&p).map_err(|e|e.to_string())?;capsule_select_path(&app,&p)
 }).await.map_err(|e|e.to_string())?
}

#[tauri::command] async fn capsule_demo_preview(app:AppHandle)->Result<serde_json::Value,String>{
 tauri::async_runtime::spawn_blocking(move||{
 let temp=tempfile::tempdir().map_err(|e|e.to_string())?;let p=temp.path().join("civil-demo.arkcapsule");
 Vault::demo_capsule(&p).map_err(|e|e.to_string())?;capsule_select_path(&app,&p)
 }).await.map_err(|e|e.to_string())?
}


struct ShelfEntry{file:tempfile::NamedTempFile,summary:serde_json::Value}
#[derive(Default)] struct ShelfBook(std::sync::Mutex<Vec<ShelfEntry>>);
fn shelf_load(app:&AppHandle,paths:Vec<std::path::PathBuf>)->Result<serde_json::Value,String>{
 if paths.is_empty()||paths.len()>16{return Err("Select 1–16 capsule files".into())}
 let state=app.state::<ShelfBook>();let mut guard=state.0.try_lock().map_err(|_|"Shelf busy")?;
 let mut entries:Vec<ShelfEntry>=Vec::new();let mut rejected=Vec::new();let mut duplicates=0;let mut total=0u64;
 for p in paths{
  let label=p.file_name().and_then(|v|v.to_str()).unwrap_or("capsule").to_string();
  let r=(||->Result<ShelfEntry,String>{
   if !p.extension().and_then(|v|v.to_str()).is_some_and(|v|v.eq_ignore_ascii_case("arkcapsule")){return Err("Unsupported file".into())}
   let m=std::fs::metadata(&p).map_err(|_|"File unavailable")?;if !m.is_file()||m.len()>9*1024*1024||total.saturating_add(m.len())>64*1024*1024{return Err("Shelf size limit".into())}
   let file=signed_snapshot(&p,".arkcapsule",9*1024*1024).map_err(|_|"Cannot snapshot capsule")?;
   let summary=Vault::capsule_shelf_summary(file.path()).map_err(|_|"Capsule integrity failed")?;
   Ok(ShelfEntry{file,summary})
  })();
  match r{Ok(e)=>{if entries.iter().any(|a|a.summary["file_sha256"]==e.summary["file_sha256"]){duplicates+=1;continue}
    let bytes=e.summary["package_bytes"].as_u64().ok_or("Invalid package size")?;
    if total.saturating_add(bytes)>64*1024*1024{rejected.push(serde_json::json!({"name":label,"reason":"Shelf size limit"}));continue}total+=bytes;entries.push(e);
   },Err(reason)=>rejected.push(serde_json::json!({"name":label,"reason":reason}))}
 }
 let result=serde_json::json!({"entries":entries.iter().map(|e|e.summary.clone()).collect::<Vec<_>>(),"rejected":rejected,"duplicates":duplicates,"total_bytes":total,"archive_imported":false});
 *guard=entries;Ok(result)
}
#[tauri::command] async fn capsule_shelf_select(app:AppHandle)->Result<Option<serde_json::Value>,String>{
 tauri::async_runtime::spawn_blocking(move||{let Some(files)=app.dialog().file().add_filter("ARK knowledge capsules",&["arkcapsule"]).blocking_pick_files() else{return Ok(None)};
 let paths=files.into_iter().map(|f|f.into_path().map_err(|e|e.to_string())).collect::<Result<Vec<_>,_>>()?;shelf_load(&app,paths).map(Some)}).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn capsule_shelf_open(app:AppHandle,file_sha:String)->Result<serde_json::Value,String>{
 tauri::async_runtime::spawn_blocking(move||{let state=app.state::<ShelfBook>();let guard=state.0.lock().map_err(|_|"Shelf unavailable")?;
 let e=guard.iter().find(|e|e.summary["file_sha256"]==file_sha).ok_or("Capsule not on shelf")?;
 let check=Vault::capsule_shelf_summary(e.file.path()).map_err(|e|e.to_string())?;if check!=e.summary{return Err("Shelf snapshot changed".into())}
 capsule_select_mode(&app,e.file.path(),false)}).await.map_err(|e|e.to_string())?
}
#[tauri::command] fn capsule_shelf_clear(app:AppHandle)->Result<(),String>{app.state::<ShelfBook>().0.lock().map_err(|_|"Shelf unavailable")?.clear();Ok(())}
#[tauri::command] fn capsule_shelf_qa(app:AppHandle,id:String)->Result<serde_json::Value,String>{
 let temp=app.try_state::<SmokeState>().ok_or("Only available in isolated QA")?;
 let a=temp.temp.path().join("shelf-one.arkcapsule");let b=temp.temp.path().join("shelf-two.arkcapsule");let bad=temp.temp.path().join("shelf-bad.arkcapsule");
 Vault::demo_capsule(&a).map_err(|e|e.to_string())?;open(&app)?.capsule_export(&id,&b,false,false).map_err(|e|e.to_string())?;
 std::fs::write(&bad,b"invalid educational fixture").map_err(|e|e.to_string())?;shelf_load(&app,vec![a.clone(),b,a,bad])
}
#[derive(Default)] struct AuditLock(std::sync::Mutex<()>);
#[tauri::command] async fn vault_audit_files(app:AppHandle,ids:Option<Vec<i64>>)->Result<serde_json::Value,String>{
 tauri::async_runtime::spawn_blocking(move||{let state=app.state::<AuditLock>();let _guard=state.0.try_lock().map_err(|_|"Integrity scan already running")?;open(&app)?.audit_files(ids.as_deref()).map_err(|e|e.to_string())}).await.map_err(|e|e.to_string())?
}


struct RepairSnapshot{file:tempfile::NamedTempFile,id:i64,expected:serde_json::Value}
#[derive(Default)] struct PendingRepair(std::sync::Mutex<Option<RepairSnapshot>>);
fn repair_path_preview(app:&AppHandle,id:i64,path:&std::path::Path)->Result<serde_json::Value,String>{
 let file=signed_snapshot(path,".source",128*1024*1024)?;
 let expected=open(app)?.repair_preview(id,file.path()).map_err(|e|e.to_string())?;
 *app.state::<PendingRepair>().0.lock().map_err(|_|"Repair preview unavailable")?=Some(RepairSnapshot{file,id,expected:expected.clone()});Ok(expected)
}
#[tauri::command] async fn vault_repair_preview(app:AppHandle,id:i64)->Result<Option<serde_json::Value>,String>{
 tauri::async_runtime::spawn_blocking(move||{app.state::<PendingRepair>().0.lock().map_err(|_|"Preview unavailable")?.take();
 let Some(p)=app.dialog().file().blocking_pick_file() else{return Ok(None)};repair_path_preview(&app,id,&p.into_path().map_err(|e|e.to_string())?).map(Some)}).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn vault_repair_confirm(app:AppHandle)->Result<serde_json::Value,String>{
 tauri::async_runtime::spawn_blocking(move||{let snap=app.state::<PendingRepair>().0.lock().map_err(|_|"Repair preview unavailable")?.take().ok_or("No repair preview")?;
 open(&app)?.repair_confirm(snap.id,snap.file.path(),&snap.expected).map_err(|e|e.to_string())}).await.map_err(|e|e.to_string())?
}
#[tauri::command] fn vault_repair_cancel(app:AppHandle)->Result<(),String>{app.state::<PendingRepair>().0.lock().map_err(|_|"Preview unavailable")?.take();Ok(())}
#[tauri::command] fn vault_repair_qa_preview(app:AppHandle)->Result<serde_json::Value,String>{
 let temp=app.try_state::<SmokeState>().ok_or("Only available in isolated QA")?;
 let p=temp.temp.path().join("qa-repair-original.bin");let q=temp.temp.path().join("qa-repair-duplicate.bin");let data=b"ARK isolated exact recovery fixture";std::fs::write(&p,data).map_err(|e|e.to_string())?;std::fs::write(&q,data).map_err(|e|e.to_string())?;
 let mut v=Vault::open(&temp.temp.path().join("ark-vault.sqlite")).map_err(|e|e.to_string())?;let entry=v.import(&p).map_err(|e|e.to_string())?;v.import(&q).map_err(|e|e.to_string())?;v.qa_corrupt_repair_fixture(entry.id).map_err(|e|e.to_string())?;
 repair_path_preview(&app,entry.id,&p)
}

#[tauri::command] fn knowledge_history_list(app:AppHandle,id:String)->Result<serde_json::Value,String>{open(&app)?.knowledge_history_list(&id).map_err(|e|e.to_string())}
#[tauri::command] async fn knowledge_history_restore_source(app:AppHandle,event_sha:String,expected_file_hash:String,confirmed:bool)->Result<bool,String>{
 if !confirmed{return Err("Explicit historical original restoration confirmation required".into())}
 tauri::async_runtime::spawn_blocking(move||{
 let l=open(&app)?.historical_source_preview(&event_sha,&expected_file_hash).map_err(|e|e.to_string())?;
 let name=l["name"].as_str().ok_or("Missing source filename")?;let Some(target)=app.dialog().file().set_file_name(name).blocking_save_file() else{return Ok(false)};
 open(&app)?.historical_source_restore(&event_sha,&expected_file_hash,&target.into_path().map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;Ok(true)
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn knowledge_history_export(app:AppHandle,confirmed:bool)->Result<Option<serde_json::Value>,String>{
 if !confirmed{return Err("Explicit private history export confirmation required".into())}
 tauri::async_runtime::spawn_blocking(move||{
 let Some(p)=app.dialog().file().add_filter("ARK private knowledge history",&["json"]).set_file_name("ARK-private-knowledge-history.json").blocking_save_file() else{return Ok(None)};
 open(&app)?.knowledge_history_export(&p.into_path().map_err(|e|e.to_string())?).map(Some).map_err(|e|e.to_string())
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] fn workspace_setting(app:AppHandle,id:String)->Result<Option<serde_json::Value>,String>{open(&app)?.setting(&id).map_err(|e|e.to_string())}
#[tauri::command] fn workspace_save(app:AppHandle,id:String,value:serde_json::Value)->Result<(),String>{open(&app)?.save_setting(&id,&value).map_err(|e|e.to_string())}
#[tauri::command] fn journal_add(app:AppHandle,date:String,message:String)->Result<(),String>{open(&app)?.journal_add(&date,&message).map_err(|e|e.to_string())}
#[tauri::command] fn journal_list(app:AppHandle)->Result<Vec<JournalEntry>,String>{open(&app)?.journal_list().map_err(|e|e.to_string())}
fn self_check()->Result<(),String>{
 let dir=tempfile::tempdir().map_err(|e|e.to_string())?;
 let sample=dir.path().join("sample.bin");let restored=dir.path().join("restored.bin");let package=dir.path().join("fixture.arkpack");
 let mut bytes=vec![0u8;8*1024*1024];for (i,b) in bytes.iter_mut().take(128*1024).enumerate(){*b=(i%251) as u8;}
 std::fs::write(&sample,&bytes).map_err(|e|e.to_string())?;
 let mut v=Vault::open(&dir.path().join("native.sqlite")).map_err(|e|e.to_string())?;
 v.import(&sample).map_err(|e|e.to_string())?;v.import(&sample).map_err(|e|e.to_string())?;
 v.export_package(&package).map_err(|e|e.to_string())?;
 let mut clean=Vault::open(&dir.path().join("clean.sqlite")).map_err(|e|e.to_string())?;
 clean.import_package(&package).map_err(|e|e.to_string())?;
 let id=clean.list().map_err(|e|e.to_string())?[0].id;clean.restore(id,&restored).map_err(|e|e.to_string())?;
 if std::fs::read(restored).map_err(|e|e.to_string())?!=bytes{return Err("Restored bytes differ".into());}
 let stats=v.stats().map_err(|e|e.to_string())?;let package_bytes=std::fs::metadata(package).map_err(|e|e.to_string())?.len();
 println!("{}",serde_json::json!({"status":"PASS","logical_bytes":stats.total,"unique_bytes":stats.unique,"compressed_payload_bytes":stats.stored,"package_bytes":package_bytes,"note":"synthetic compressible data, not a universal ratio"}));Ok(())
}
#[tauri::command] async fn workspace_backup(app:AppHandle)->Result<bool,String>{
 tauri::async_runtime::spawn_blocking(move||{
  let Some(target)=app.dialog().file().add_filter("ARK workspace backup",&["arkbackup"]).set_file_name("ARK-private.arkbackup").blocking_save_file() else {return Ok(false)};
  open(&app)?.export_workspace_backup(&target.into_path().map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;Ok(true)
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn workspace_restore(app:AppHandle)->Result<Option<usize>,String>{
 tauri::async_runtime::spawn_blocking(move||{
  let Some(source)=app.dialog().file().add_filter("ARK workspace backup",&["arkbackup"]).blocking_pick_file() else {return Ok(None)};
  open(&app)?.restore_workspace_backup(&source.into_path().map_err(|e|e.to_string())?).map(Some).map_err(|e|e.to_string())
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] fn ui_smoke_report(app:AppHandle,report:serde_json::Value)->Result<(),String>{
 if app.try_state::<SmokeState>().is_none(){return Err("UI test mode is not active".into());}
 let ok=report.get("status").and_then(serde_json::Value::as_str)==Some("PASS");
 println!("ARK_UI_SMOKE {}",report);app.exit(if ok{0}else{3});Ok(())
}
fn demo_knowledge_history(target:&std::path::Path)->Result<serde_json::Value,String>{
 let d=tempfile::tempdir().map_err(|e|e.to_string())?;let src=d.path().join("civil-observation.txt");std::fs::write(&src,b"Synthetic civil educational observation, first draft.").map_err(|e|e.to_string())?;
 let mut v=Vault::open(&d.path().join("history.sqlite")).map_err(|e|e.to_string())?;v.import_text_document(&src).map_err(|e|e.to_string())?;
 let mut docs=v.setting("knowledge").map_err(|e|e.to_string())?.ok_or("Missing demo knowledge")?;docs[0]["version"]="2.0".into();docs[0]["text"]="Second unverified civil observation.".into();v.save_setting("knowledge",&docs).map_err(|e|e.to_string())?;
 v.knowledge_history_export(target).map_err(|e|e.to_string())
}
fn main(){let args:Vec<String>=std::env::args().collect();
 if args.get(1).map(String::as_str)==Some("--release-channel-info"){if args.len()!=2{std::process::exit(1)}println!("ARK_RELEASE_CHANNEL {}",release_update::channel_receipt());return;}
 if args.get(1).map(String::as_str)==Some("--demo-knowledge-history"){if args.len()!=3{eprintln!("Provide one new output path");std::process::exit(1)}match demo_knowledge_history(std::path::Path::new(&args[2])){Ok(r)=>println!("ARK_DEMO_KNOWLEDGE_HISTORY {r}"),Err(e)=>{eprintln!("ARK DEMO HISTORY: {e}");std::process::exit(1)}}return;}

 if args.get(1).map(String::as_str)==Some("--fabricator-demo"){
   if args.len()!=3{eprintln!("Usage: --fabricator-demo NEW_DIRECTORY");std::process::exit(1)}
   match holostation::fabricator_demo(std::path::Path::new(&args[2])){Ok(x)=>println!("ARK_FABRICATOR_DEMO {x}"),Err(e)=>{eprintln!("ARK FABRICATOR: {e}");std::process::exit(1)}}return;
 }
 if args.get(1).map(String::as_str)==Some("--node-lab-child"){
  let result=(||->Result<(),String>{if args.len()!=6{return Err("Invalid isolated lab arguments".into())}let port=args[3].parse::<u16>().map_err(|e|e.to_string())?;node_lab::child(std::path::Path::new(&args[2]),port,&args[4],&args[5]).map_err(|e|e.to_string())})();
  if let Err(e)=result{eprintln!("ARK NODE CHILD: {e}");std::process::exit(1)}return;
 }
 if args.get(1).map(String::as_str)==Some("--verify-capsule-signature"){
  let result=(||->Result<serde_json::Value,String>{
   if args.len()!=4&&args.len()!=5{return Err("Usage: --verify-capsule-signature INPUT.arkcapsule SIGNATURE.arksig [EXPECTED_FINGERPRINT]".into())}
   let p=std::path::Path::new(&args[2]);let s=std::path::Path::new(&args[3]);
   if !p.extension().and_then(|x|x.to_str()).is_some_and(|x|x.eq_ignore_ascii_case("arkcapsule"))||!s.extension().and_then(|x|x.to_str()).is_some_and(|x|x.eq_ignore_ascii_case("arksig")){return Err("Expected capsule and detached signature".into())}
   let pack=signed_snapshot(p,".arkcapsule",9*1024*1024)?;let sig=signed_snapshot(s,".arksig",8192)?;
   Vault::capsule_recovery_receipt(pack.path()).map_err(|e|e.to_string())?;
   let v=identity::verify(pack.path(),sig.path()).map_err(|e|e.to_string())?;
   if let Some(fp)=args.get(4){if v["fingerprint"]!=*fp{return Err("Expected fingerprint mismatch".into())}}
   Ok(serde_json::json!({"schema":"ARK-CAPSULE-SIGNATURE-RECEIPT-1","signature_valid":true,"fingerprint":v["fingerprint"],"full_package_sha256":v["sha256"],"package_bytes":v["bytes"],"expected_fingerprint_match":args.get(4).map(|_|true),"capsule_integrity":"VERIFIED_BYTES_ONLY","content_trust":"UNVERIFIED_CONTENT","sender_identity":"NOT_ESTABLISHED_BY_SIGNATURE_ALONE","physical_validation":"NOT_ESTABLISHED"}))
  })();
  match result{Ok(r)=>println!("ARK_CAPSULE_SIGNATURE {r}"),Err(e)=>{eprintln!("ARK CAPSULE SIGNATURE: {e}");std::process::exit(1)}}return;
 }
 if args.get(1).map(String::as_str)==Some("--demo-signature"){
  let result=(||->Result<serde_json::Value,String>{
   if args.len()!=3{return Err("Usage: --demo-signature OUTPUT.arksig (ephemeral educational identity only)".into())}
   let out=std::path::Path::new(&args[2]);if !out.extension().and_then(|x|x.to_str()).is_some_and(|x|x.eq_ignore_ascii_case("arksig")){return Err("Expected .arksig destination".into())}
   let d=tempfile::tempdir().map_err(|e|e.to_string())?;let p=d.path().join("civil-demo.arkcapsule");let k=d.path().join("ephemeral.pk8");
   Vault::demo_capsule(&p).map_err(|e|e.to_string())?;identity::create(&k).map_err(|e|e.to_string())?;identity::sign(&k,&p,out).map_err(|e|e.to_string())
  })();
  match result{Ok(r)=>println!("ARK_DEMO_SIGNATURE {r}"),Err(e)=>{eprintln!("ARK DEMO SIGNATURE: {e}");std::process::exit(1)}}return;
 }
 if args.get(1).map(String::as_str)==Some("--inspect-core-index"){
  if args.len()!=3{eprintln!("Usage: --inspect-core-index INPUT.arkcoreindex");std::process::exit(1)}
  match core_index::read(std::path::Path::new(&args[2])){Ok(v)=>println!("ARK_CORE_INDEX_INSPECT {v}"),Err(e)=>{eprintln!("ARK CORE INDEX: {e}");std::process::exit(1)}}return;
 }
 if args.get(1).map(String::as_str)==Some("--inspect-pocket-note"){
  if args.len()!=5{eprintln!("Usage: --inspect-pocket-note NOTE.json CAPSULE.arkcapsule EXPECTED_MANIFEST_SHA256");std::process::exit(1)}
  let result=(||->Result<serde_json::Value,String>{use std::io::Read;let mut data=Vec::new();std::fs::File::open(&args[2]).map_err(|e|e.to_string())?.take((crate::pocket_notes::MAX_INPUT+1) as u64).read_to_end(&mut data).map_err(|e|e.to_string())?;Vault::pocket_note_validate(std::path::Path::new(&args[3]),&args[4],&data).map_err(|e|e.to_string())})();
  match result{Ok(p)=>println!("ARK_POCKET_NOTE_INSPECT {p}"),Err(e)=>{eprintln!("ARK POCKET NOTE: {e}");std::process::exit(1)}}return;
 }
 if args.get(1).map(String::as_str)==Some("--inspect-capsule"){
  if args.len()!=3{eprintln!("Usage: --inspect-capsule INPUT.arkcapsule");std::process::exit(1)}
  match Vault::capsule_recovery_receipt(std::path::Path::new(&args[2])){Ok(bytes)=>{let r:serde_json::Value=serde_json::from_slice(&bytes).expect("Receipt JSON");println!("ARK_CAPSULE_INSPECT {r}")},Err(e)=>{eprintln!("ARK CAPSULE INSPECT: {e}");std::process::exit(1)}}return;
 }
 if args.get(1).map(String::as_str)==Some("--extract-capsule"){
  if args.len()!=6{eprintln!("Usage: --extract-capsule INPUT.arkcapsule EXPECTED_MANIFEST_SHA256 model|source|receipt OUTPUT");std::process::exit(1)}
  let result=(||->Result<serde_json::Value,String>{let(bytes,digest)=Vault::capsule_extract_content(std::path::Path::new(&args[2]),&args[3],&args[4]).map_err(|e|e.to_string())?;holostation::save_exact(std::path::Path::new(&args[5]),&bytes)?;Ok(serde_json::json!({"status":"PASS","kind":args[4],"bytes":bytes.len(),"sha256":digest,"archive_opened":false,"network_used":false}))})();
  match result{Ok(r)=>println!("ARK_CAPSULE_EXTRACT {r}"),Err(e)=>{eprintln!("ARK CAPSULE EXTRACT: {e}");std::process::exit(1)}}return;
 }
 if args.get(1).map(String::as_str)==Some("--demo-mech-capsule"){if args.len()!=3{eprintln!("Provide one output path");std::process::exit(1)}match Vault::demo_mech_capsule(std::path::Path::new(&args[2])){Ok(r)=>println!("ARK_MECH_DEMO {r}"),Err(e)=>{eprintln!("ARK MECH DEMO: {e}");std::process::exit(1)}}return;}
 if args.get(1).map(String::as_str)==Some("--demo-pocket-capsule"){if args.len()!=3{eprintln!("Provide one output path");std::process::exit(1)}match Vault::demo_pocket_capsule(std::path::Path::new(&args[2])){Ok(r)=>println!("ARK_POCKET_DEMO {r}"),Err(e)=>{eprintln!("ARK POCKET DEMO: {e}");std::process::exit(1)}}return;}
 if args.get(1).map(String::as_str)==Some("--export-pocket-reader"){if args.len()!=3{eprintln!("Provide one output path");std::process::exit(1)}match pocket_reader_save(std::path::Path::new(&args[2])){Ok(r)=>println!("ARK_POCKET_READER {r}"),Err(e)=>{eprintln!("ARK POCKET READER: {e}");std::process::exit(1)}}return;}
 if args.get(1).map(String::as_str)==Some("--demo-capsule"){if args.len()!=3{eprintln!("Provide one output path");std::process::exit(1)}match Vault::demo_capsule(std::path::Path::new(&args[2])){Ok(r)=>println!("ARK_DEMO_CAPSULE {r}"),Err(e)=>{eprintln!("ARK DEMO CAPSULE: {e}");std::process::exit(1)}}return;}
 if args.get(1).map(String::as_str)==Some("--peer-tls-child"){if args.len()!=3{eprintln!("Invalid isolated TLS child arguments");std::process::exit(1)}if let Err(e)=peer_exchange::child(std::path::Path::new(&args[2])){eprintln!("ARK TLS CHILD: {e}");std::process::exit(1)}return;}
 if args.get(1).map(String::as_str)==Some("--peer-tls-self-check"){match peer_exchange::self_check(){Ok(r)=>println!("ARK_PEER_TLS_LAB {r}"),Err(e)=>{eprintln!("ARK TLS LAB: {e}");std::process::exit(1)}}return;}
 if args.get(1).map(String::as_str)==Some("--node-self-check"){match node_lab::run(){Ok(r)=>println!("ARK_NODE_LAB {r}"),Err(e)=>{eprintln!("ARK NODE LAB: {e}");std::process::exit(1)}}return;}
if std::env::args().any(|a|a=="--self-check"){if let Err(err)=self_check(){eprintln!("ARK QA: {err}");std::process::exit(1)}return;}let lifecycle=args.iter().any(|a|a=="--holo-lifecycle-check");let qa=lifecycle||args.iter().any(|a|a=="--ui-self-check");
 let mut ctx=tauri::generate_context!();ctx.config_mut().app.windows[0].title=format!("ARK Workstation {}",env!("CARGO_PKG_VERSION"));let mut builder=tauri::Builder::default().manage(PendingPack::default()).manage(PendingObject::default()).manage(PendingSync::default()).manage(PendingBits::default()).manage(PendingSignature::default()).manage(PendingSignedReceive::default()).manage(NodeLabLock::default()).manage(PeerBook::default()).manage(PendingCapsule::default()).manage(PendingPocketNote::default()).manage(PendingPocketReview::default()).manage(PendingPocketDraft::default()).manage(PendingCoreReceipt::default()).manage(ShelfBook::default()).manage(AuditLock::default()).manage(PendingRepair::default()).manage(holo_panels::PanelBook::default());
 if lifecycle{builder=builder.manage(holo_panels::LifecycleQa::default());}
 if qa{
  let tmp=tempfile::tempdir().expect("QA temp");let data=tmp.path().join("webview");std::fs::create_dir_all(&data).expect("QA profile");
  let window=&mut ctx.config_mut().app.windows[0];window.visible=false;window.url=tauri::WebviewUrl::App(if lifecycle{"qa-holo-lifecycle.html".into()}else{"qa.html".into()});window.data_directory=Some(data);
  builder=builder.manage(SmokeState{temp:tmp}).setup(|app|{let h=app.handle().clone();std::thread::spawn(move||{std::thread::sleep(std::time::Duration::from_secs(90));eprintln!("ARK_UI_SMOKE timeout");h.exit(4);});Ok(())});
 }
 builder=release_update::register(builder);let dispatch:fn(tauri::ipc::Invoke<tauri::Wry>)->bool=tauri::generate_handler![release_update::release_update_status,release_update::release_update_check,release_update::release_update_install,holostation_panel_open,holostation_panel_update,holostation_panel_get,holostation_panel_status,holostation_panel_edu_open,holostation_panel_edu_update,holostation_panel_capsule_open,holostation_panel_evidence_open,holostation_panel_capsule_update,holostation_panel_capsule_model,holostation_panel_capsule_clear,holostation_panel_monitors,holostation_panel_place,holostation_panel_windowed,holostation_panel_escape,holostation_panel_trial_export,holostation_panel_trial_qa,holostation_panel_mode,holostation_panel_close,holostation_panel_qa_report,holostation_lifecycle_qa_close,vault_list,vault_stats,vault_import,vault_restore,vault_export,vault_import_package,vault_preview_package,vault_confirm_package,vault_cancel_package,knowledge_search,knowledge_import_text,holostation_plan,holostation_guide,holostation_export_aux,holostation_qa_aux_displays,holostation_export_kit,holostation_export_rail,holostation_export_3mf,holostation_project_export,holostation_project_preview,holostation_project_qa,holostation_qa_export,knowledge_qa_text_import,knowledge_source_links,knowledge_link_source,knowledge_unlink_source,knowledge_restore_source,registry_list,registry_upsert,registry_export_object,registry_preview_object,registry_confirm_object,registry_cancel_object,sync_status,sync_export_index,sync_select_index,sync_export_delta,sync_preview_delta,sync_confirm_delta,sync_cancel_delta,chunk_export_index,chunk_select_index,chunk_export_delta,chunk_preview_delta,chunk_confirm_delta,chunk_cancel_delta,sync_review_details,sync_record_review,identity_status,identity_create,identity_sign,identity_verify,identity_pin,identity_contact_create,identity_contact_preview,identity_contact_pin,identity_revoke,signed_receive_preview,signed_receive_confirm,signed_receive_cancel,node_lab_run,peer_exchange_status,peer_exchange_receive,peer_exchange_select,peer_exchange_invite_preview,peer_exchange_send,peer_exchange_clear,peer_exchange_save,peer_exchange_qa_prepare,peer_exchange_qa_delta,peer_exchange_qa_save,model_import,model_bytes,model_qa_fixture,registry_model_links,registry_link_model,registry_unlink_model,registry_open_model,capsule_export,capsule_export_pocket,pocket_reader_export,pocket_export_qa,pocket_note_preview,pocket_note_confirm,pocket_note_cancel,pocket_note_list,pocket_review_preview,pocket_review_confirm,pocket_review_cancel,pocket_draft_preview,pocket_draft_export,pocket_draft_cancel,core_local_preview,core_local_download,core_index_preview,core_index_signed_preview,core_index_save_receipt,core_index_signed_qa_demo,core_index_qa_demo,pocket_note_export,pocket_note_qa_preview,capsule_preview,capsule_read_content,capsule_extract,capsule_extract_qa,capsule_package_qa,capsule_confirm,capsule_cancel,capsule_qa_preview,signed_capsule_qa_preview,capsule_demo_preview,capsule_calibration_demo_preview,capsule_mech_demo_preview,calibration_kit_export,calibration_kit_qa,capsule_shelf_select,capsule_shelf_open,capsule_shelf_clear,capsule_shelf_qa,vault_audit_files,vault_repair_preview,vault_repair_confirm,vault_repair_cancel,vault_repair_qa_preview,knowledge_history_list,knowledge_history_restore_source,knowledge_history_export,workspace_setting,workspace_save,journal_add,journal_list,workspace_backup,workspace_restore,ui_smoke_report];builder.on_window_event(holo_panels::on_window_event).plugin(tauri_plugin_dialog::init()).invoke_handler(move|invoke:tauri::ipc::Invoke<tauri::Wry>|{if holo_panels::restricted(invoke.message.webview_ref().label(),invoke.message.command()){invoke.resolver.reject("Display is read-only");true}else{dispatch(invoke)}}).run(ctx).expect("ARK startup failed");}
