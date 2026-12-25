//! HoloStation local read-only display windows. No archive data, network or camera.
use crate::{holostation,SmokeState};
use serde::{Deserialize,Serialize};
use serde_json::{Value,json};
use std::{collections::BTreeMap,sync::{Mutex,atomic::{AtomicBool,Ordering}}};
use tauri::{AppHandle,Manager,WebviewWindow,WebviewWindowBuilder,WebviewUrl};
#[derive(Deserialize,Clone)]
#[serde(deny_unknown_fields)]
pub struct PanelInput{
 pub profile:holostation::Profile,pub yaw:f64,pub pitch:f64,pub zoom:f64,pub explode:f64,pub selected:String,pub language:String,
}
struct Entry{revision:u64,mirror:String,mode:String,payload:Value,edu:Option<EduInput>,capsule:Option<CapsuleProjection>,evidence:Option<Value>,qa:Option<Value>,opening:bool}
#[derive(Default)] pub struct PanelBook(Mutex<BTreeMap<u8,Entry>>,AtomicBool);
fn slot_label(slot:u8)->Result<String,String>{if !(1..=3).contains(&slot){return Err("Display slot must be 1..3".into())}Ok(format!("holo-display-{slot}"))}
fn label_slot(label:&str)->Result<u8,String>{let n=label.strip_prefix("holo-display-").ok_or("Not a HoloStation display")?.parse::<u8>().map_err(|_|"Invalid display")?;if slot_label(n)?!=label{return Err("Invalid display label".into())}Ok(n)}
fn check_control(w:&WebviewWindow)->Result<(),String>{if w.label()!="main"{return Err("Only the main control window may change displays".into())}Ok(())}
fn mirror(m:&str)->Result<(),String>{if !["direct","x","y","xy"].contains(&m){return Err("Invalid mirror".into())}Ok(())}
fn display_mode(m:&str)->Result<(),String>{if !["geometry","calibration"].contains(&m){return Err("Invalid display mode".into())}Ok(())}
fn payload(p:&PanelInput,qa:bool)->Result<Value,String>{
 if !p.yaw.is_finite()||p.yaw.abs()>1e6||!p.pitch.is_finite()||!(-1.3..=1.3).contains(&p.pitch)||!p.zoom.is_finite()||!(0.4..=2.5).contains(&p.zoom)||!p.explode.is_finite()||!(0.0..=1.0).contains(&p.explode){return Err("Invalid display orbit".into())}
 if !["","left","right","display","acrylic"].contains(&p.selected.as_str())||!["ru","en","sv"].contains(&p.language.as_str()){return Err("Invalid selection or language".into())}
 let (plan,stl)=holostation::rail(&p.profile)?;let mut result=serde_json::to_value(plan).map_err(|e|e.to_string())?;result["preview_stl"]=json!(stl);
 Ok(json!({"valid":true,"profile":p.profile,"plan":result,"orbit":{"yaw":p.yaw,"pitch":p.pitch,"zoom":p.zoom,"explode":p.explode,"selected":p.selected},"language":p.language,"qa":qa}))
}
#[tauri::command] pub async fn holostation_panel_open(app:AppHandle,window:WebviewWindow,slot:u8,mirror_mode:String,input:PanelInput)->Result<Value,String>{
 check_control(&window)?;let label=slot_label(slot)?;mirror(&mirror_mode)?;let qa=app.try_state::<SmokeState>().is_some();let p=payload(&input,qa)?;
 tauri::async_runtime::spawn_blocking(move||{
  let book=app.state::<PanelBook>();if book.1.load(Ordering::SeqCst){return Err("Control window is closing".into())}{
   let mut b=book.0.lock().map_err(|_|"Display state locked")?;
   if b.get(&slot).is_some_and(|e|e.opening){return Err("Display is opening".into())}let rev=b.get(&slot).map_or(1,|e|e.revision.saturating_add(1));
   let mode=b.get(&slot).filter(|e|e.mode=="calibration").map_or_else(||"geometry".to_string(),|e|e.mode.clone());b.insert(slot,Entry{revision:rev,mirror:mirror_mode,mode,payload:p,edu:None,capsule:None,evidence:None,qa:None,opening:true});
  }
  if let Some(w)=app.get_webview_window(&label){if let Some(e)=book.0.lock().map_err(|_|"Display state locked")?.get_mut(&slot){e.opening=false;}if !qa{w.show().map_err(|e|e.to_string())?;w.set_focus().map_err(|e|e.to_string())?;}return Ok(json!({"slot":slot,"label":label,"reused":true}))}
  let mut builder=WebviewWindowBuilder::new(&app,&label,WebviewUrl::App("holo-panel.html".into())).title(format!("ARK HoloStation / Display {slot}")).inner_size(900.,620.).min_inner_size(350.,260.).visible(!qa);
  if let Some(s)=app.try_state::<SmokeState>(){builder=builder.data_directory(s.temp.path().join("webview"));}
  if let Err(e)=builder.build(){if qa{eprintln!("Holo display build failure: {e}")}book.0.lock().map_err(|_|"Display state locked")?.remove(&slot);return Err(e.to_string())}
  if book.1.load(Ordering::SeqCst){if let Some(w)=app.get_webview_window(&label){let _=w.close();}return Err("Control window closed".into())}if let Some(e)=book.0.lock().map_err(|_|"Display state locked")?.get_mut(&slot){e.opening=false;}if qa{eprintln!("Holo display created: {label}")}Ok(json!({"slot":slot,"label":label,"reused":false}))
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] pub fn holostation_panel_update(app:AppHandle,window:WebviewWindow,input:Option<PanelInput>)->Result<usize,String>{
 check_control(&window)?;let qa=app.try_state::<SmokeState>().is_some();let p=match input{Some(p)=>payload(&p,qa)?,None=>json!({"valid":false,"qa":qa})};let book=app.state::<PanelBook>();let mut b=book.0.lock().map_err(|_|"Display state locked")?;
 b.retain(|slot,e|e.opening||slot_label(*slot).ok().is_some_and(|label|app.get_webview_window(&label).is_some()));
 for e in b.values_mut(){if e.payload!=p{e.payload=p.clone();e.revision=e.revision.saturating_add(1);e.qa=None;}}
 Ok(b.len())
}
#[tauri::command] pub fn holostation_panel_get(app:AppHandle,window:WebviewWindow,since:u64)->Result<Option<Value>,String>{
 if app.get_webview_window("main").is_none()||app.state::<PanelBook>().1.load(Ordering::SeqCst){return Err("Control window closed".into())}let fullscreen=window.is_fullscreen().unwrap_or(false);let slot=label_slot(window.label())?;let book=app.state::<PanelBook>();let b=book.0.lock().map_err(|_|"Display state locked")?;let e=b.get(&slot).ok_or("Display closed")?;
 if since==e.revision{return Ok(None)}if app.try_state::<SmokeState>().is_some(){eprintln!("Holo display {slot} reads revision {}",e.revision)}Ok(Some(json!({"slot":slot,"revision":e.revision,"mirror":e.mirror,"mode":e.mode,"fullscreen":fullscreen,"payload":e.payload,"edu":e.edu,"capsule":e.capsule.as_ref().map(|c|json!({"model_sha256":c.model_sha256,"manifest_sha256":c.manifest_sha256,"model_bytes":c.model_bytes,"orbit":c.orbit})),"evidence":e.evidence})))
}
#[tauri::command] pub fn holostation_panel_status(app:AppHandle,window:WebviewWindow)->Result<Value,String>{
 check_control(&window)?;let book=app.state::<PanelBook>();let mut b=book.0.lock().map_err(|_|"Display state locked")?;
 b.retain(|slot,e|e.opening||slot_label(*slot).ok().is_some_and(|label|app.get_webview_window(&label).is_some()));
 Ok(Value::Array(b.iter().map(|(slot,e)|json!({"slot":slot,"revision":e.revision,"mirror":e.mirror,"mode":e.mode,"opening":e.opening,"qa":e.qa})).collect()))
}

#[derive(Deserialize,Serialize,Clone,PartialEq)]
#[serde(deny_unknown_fields)]
pub struct EduInput{pub part:String,pub angle:f64,pub elevation:f64,pub zoom:f64,pub exploded:bool,pub language:String}
fn edu_valid(p:&EduInput)->Result<(),String>{
 if !["base","deckbase","fasteners","feet","collar","pole","sleeve","extension","coupling","plate","platefast","knob"].contains(&p.part.as_str())||!p.angle.is_finite()||p.angle.abs()>std::f64::consts::PI+0.001||!p.elevation.is_finite()||!(0.12..=1.25).contains(&p.elevation)||!p.zoom.is_finite()||!(0.65..=1.65).contains(&p.zoom)||!["ru","en","sv"].contains(&p.language.as_str()){return Err("Invalid educational atlas state".into())}Ok(())
}
#[tauri::command] pub async fn holostation_panel_edu_open(app:AppHandle,window:WebviewWindow,slot:u8,mirror_mode:String,input:EduInput)->Result<Value,String>{
 check_control(&window)?;let label=slot_label(slot)?;mirror(&mirror_mode)?;edu_valid(&input)?;let qa=app.try_state::<SmokeState>().is_some();
 tauri::async_runtime::spawn_blocking(move||{
  let book=app.state::<PanelBook>();if book.1.load(Ordering::SeqCst){return Err("Control window is closing".into())}{
   let mut b=book.0.lock().map_err(|_|"Display state locked")?;
   if b.get(&slot).is_some_and(|e|e.opening){return Err("Display is opening".into())}
   let rev=b.get(&slot).map_or(1,|e|e.revision.saturating_add(1));let payload=b.get(&slot).map_or_else(||json!({"valid":false,"qa":qa}),|e|e.payload.clone());
   b.insert(slot,Entry{revision:rev,mirror:mirror_mode,mode:"edu".into(),payload,edu:Some(input),capsule:None,evidence:None,qa:None,opening:true});
  }
  if let Some(w)=app.get_webview_window(&label){if let Some(e)=book.0.lock().map_err(|_|"Display state locked")?.get_mut(&slot){e.opening=false;}if !qa{w.show().map_err(|e|e.to_string())?;w.set_focus().map_err(|e|e.to_string())?;}return Ok(json!({"slot":slot,"label":label,"reused":true}))}
  let mut builder=WebviewWindowBuilder::new(&app,&label,WebviewUrl::App("holo-panel.html".into())).title(format!("ARK HoloStation / Display {slot}")).inner_size(900.,620.).min_inner_size(350.,260.).visible(!qa);
  if let Some(s)=app.try_state::<SmokeState>(){builder=builder.data_directory(s.temp.path().join("webview"));}
  if let Err(e)=builder.build(){book.0.lock().map_err(|_|"Display state locked")?.remove(&slot);return Err(e.to_string())}
  if book.1.load(Ordering::SeqCst){if let Some(w)=app.get_webview_window(&label){let _=w.close();}return Err("Control window closed".into())}if let Some(e)=book.0.lock().map_err(|_|"Display state locked")?.get_mut(&slot){e.opening=false;}Ok(json!({"slot":slot,"label":label,"reused":false}))
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] pub fn holostation_panel_edu_update(app:AppHandle,window:WebviewWindow,input:EduInput)->Result<usize,String>{
 check_control(&window)?;edu_valid(&input)?;let book=app.state::<PanelBook>();let mut b=book.0.lock().map_err(|_|"Display state locked")?;
 b.retain(|slot,e|e.opening||slot_label(*slot).ok().is_some_and(|label|app.get_webview_window(&label).is_some()));
 let mut n=0;for e in b.values_mut().filter(|e|e.mode=="edu"){if e.edu.as_ref()!=Some(&input){e.edu=Some(input.clone());e.revision=e.revision.saturating_add(1);e.qa=None;}n+=1;}
 Ok(n)
}

#[derive(Deserialize,Serialize,Clone,PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CapsuleOrbit{pub yaw:f64,pub pitch:f64,pub zoom:f64,pub selected:String,pub language:String}
struct CapsuleProjection{manifest_sha256:String,model_sha256:String,model_bytes:usize,base64:String,orbit:CapsuleOrbit}
fn capsule_orbit_valid(p:&CapsuleOrbit)->Result<(),String>{
 if !p.yaw.is_finite()||p.yaw.abs()>1e6||!p.pitch.is_finite()||!(-1.3..=1.3).contains(&p.pitch)||!p.zoom.is_finite()||!(0.4..=2.5).contains(&p.zoom)||p.selected.len()>160||p.selected.chars().any(|c|c.is_control())||!["ru","en","sv"].contains(&p.language.as_str()){return Err("Invalid capsule projection orbit".into())}Ok(())
}
pub fn clear_capsule_projections(app:&AppHandle)->Result<(),String>{
 let book=app.state::<PanelBook>();let mut b=book.0.lock().map_err(|_|"Display state locked")?;
 for e in b.values_mut().filter(|e|e.capsule.is_some()||e.evidence.is_some()){e.capsule=None;e.evidence=None;e.mode="geometry".into();e.revision=e.revision.saturating_add(1);e.qa=None;}Ok(())
}
#[tauri::command] pub fn holostation_panel_capsule_clear(app:AppHandle,window:WebviewWindow)->Result<(),String>{check_control(&window)?;clear_capsule_projections(&app)}
// Read-only evidence payload from the exact selected capsule; no archive or user keys.
const EVIDENCE_SOURCE_MAX:usize=8192;
fn evidence_text_valid(s:&str,limit:usize,lines:bool)->bool{
 !s.is_empty()&&s.len()<=limit&&!s.chars().any(|c|(c.is_control()&&!(lines&&matches!(c,'\n'|'\r'|'\t')))||matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'|'\u{200e}'|'\u{200f}'))
}
fn evidence_metadata(summary:&Value,receipt:&Value,expected:&str,language:&str)->Result<Value,String>{
 if !["ru","en","sv"].contains(&language)||summary["sha256"]!=expected||receipt["capsule_manifest_sha256"]!=expected||summary["model_sha256"]!=receipt["model_sha256"]||receipt["integrity"]!="VERIFIED_BYTES_ONLY"||summary["passport"]["private_included"]!=false{return Err("Evidence snapshot changed or private fields present".into())}
 let passport=&summary["passport"];let mut result=json!({"manifest_sha256":expected,"model_sha256":receipt["model_sha256"],"source_sha256":receipt["embedded_source_text_sha256"],"language":language,"source_text":null,"source_bytes":0,"integrity":"VERIFIED_BYTES_ONLY","trust":"UNVERIFIED_CONTENT"});
 for k in ["title","model","revision"]{let t=passport[k].as_str().ok_or("Missing passport field")?;if !evidence_text_valid(t,512,false){return Err("Evidence field not suitable for local display".into())}result[k]=json!(t);}
 Ok(result)
}
fn evidence_snapshot(path:&std::path::Path,expected:&str,language:&str,confirmed:bool,include_source:bool)->Result<Value,String>{
 if !confirmed{return Err("Explicit local evidence display confirmation required".into())}
 let summary=crate::Vault::capsule_shelf_summary(path).map_err(|e|e.to_string())?;
 if summary["sha256"]!=expected||summary["passport"]["private_included"]!=false{return Err("Evidence snapshot changed or private fields present".into())}
 let (bytes,_)=crate::Vault::capsule_extract_content(path,expected,"receipt").map_err(|e|e.to_string())?;
 let receipt:Value=serde_json::from_slice(&bytes).map_err(|e|e.to_string())?;
 let mut data=evidence_metadata(&summary,&receipt,expected,language)?;
 if include_source{
  let (text,sha)=crate::Vault::capsule_extract_content(path,expected,"source").map_err(|e|e.to_string())?;
  if data["source_sha256"]!=sha{return Err("Evidence source digest mismatch".into())}
  let source=std::str::from_utf8(&text).map_err(|_|"Invalid UTF-8 evidence")?;
  if !evidence_text_valid(source,EVIDENCE_SOURCE_MAX,true){return Err("Source is too large or contains unsupported controls; use metadata only".into())}
  data["source_text"]=json!(source);data["source_bytes"]=json!(text.len());
 }Ok(data)
}
#[tauri::command] pub async fn holostation_panel_evidence_open(app:AppHandle,window:WebviewWindow,slot:u8,mirror_mode:String,expected_sha:String,language:String,confirmed:bool,include_source:bool)->Result<Value,String>{
 check_control(&window)?;let label=slot_label(slot)?;mirror(&mirror_mode)?;let qa=app.try_state::<SmokeState>().is_some();
 if !confirmed{return Err("Explicit local evidence display confirmation required".into())}
 tauri::async_runtime::spawn_blocking(move||{
  let book=app.state::<PanelBook>();if book.1.load(Ordering::SeqCst){return Err("Control window is closing".into())}
  {
   let pending=app.state::<crate::PendingCapsule>();let guard=pending.0.lock().map_err(|_|"Preview unavailable")?;
   let snap=guard.as_ref().ok_or("No capsule preview")?;if snap.expected["sha256"]!=expected_sha{return Err("Capsule preview changed".into())}
   let evidence=evidence_snapshot(snap.file.path(),&expected_sha,&language,confirmed,include_source)?;
   let mut b=book.0.lock().map_err(|_|"Display state locked")?;
   if b.get(&slot).is_some_and(|e|e.opening){return Err("Display is opening".into())}
   let rev=b.get(&slot).map_or(1,|e|e.revision.saturating_add(1));let payload=b.get(&slot).map_or_else(||json!({"valid":false,"qa":qa}),|e|e.payload.clone());
   b.insert(slot,Entry{revision:rev,mirror:mirror_mode,mode:"evidence".into(),payload,edu:None,capsule:None,evidence:Some(evidence),qa:None,opening:true});
  }
  if let Some(w)=app.get_webview_window(&label){if let Some(e)=book.0.lock().map_err(|_|"Display state locked")?.get_mut(&slot){e.opening=false;}if !qa{w.show().map_err(|e|e.to_string())?;}return Ok(json!({"slot":slot,"label":label,"reused":true}))}
  let mut builder=WebviewWindowBuilder::new(&app,&label,WebviewUrl::App("holo-panel.html".into())).title(format!("ARK HoloStation / Display {slot}")).inner_size(900.,620.).min_inner_size(350.,260.).visible(!qa);
  if let Some(s)=app.try_state::<SmokeState>(){builder=builder.data_directory(s.temp.path().join("webview"));}
  if let Err(e)=builder.build(){book.0.lock().map_err(|_|"Display state locked")?.remove(&slot);return Err(e.to_string())}
  if book.1.load(Ordering::SeqCst){if let Some(w)=app.get_webview_window(&label){let _=w.close();}return Err("Control window closed".into())}
  if let Some(e)=book.0.lock().map_err(|_|"Display state locked")?.get_mut(&slot){e.opening=false;}
  Ok(json!({"slot":slot,"label":label,"reused":false}))
 }).await.map_err(|e|e.to_string())?
}

#[tauri::command] pub async fn holostation_panel_capsule_open(app:AppHandle,window:WebviewWindow,slot:u8,mirror_mode:String,expected_sha:String,input:CapsuleOrbit)->Result<Value,String>{
 check_control(&window)?;let label=slot_label(slot)?;mirror(&mirror_mode)?;capsule_orbit_valid(&input)?;let qa=app.try_state::<SmokeState>().is_some();
 tauri::async_runtime::spawn_blocking(move||{
  use base64::Engine;
  let book=app.state::<PanelBook>();if book.1.load(Ordering::SeqCst){return Err("Control window is closing".into())}
  {
   let pending=app.state::<crate::PendingCapsule>();let guard=pending.0.lock().map_err(|_|"Preview unavailable")?;
   let snap=guard.as_ref().ok_or("No capsule preview")?;
   if snap.expected["sha256"]!=expected_sha{return Err("Capsule preview changed".into())}
   let (raw,model_sha)=crate::Vault::capsule_extract_content(snap.file.path(),&expected_sha,"model").map_err(|e|e.to_string())?;
   if raw.len()>8*1024*1024||snap.expected["model_sha256"]!=model_sha{return Err("Invalid model snapshot".into())}
   let model_bytes=raw.len();let base64=base64::engine::general_purpose::STANDARD.encode(raw);
   let mut b=book.0.lock().map_err(|_|"Display state locked")?;
   if b.get(&slot).is_some_and(|e|e.opening){return Err("Display is opening".into())}
   let rev=b.get(&slot).map_or(1,|e|e.revision.saturating_add(1));let payload=b.get(&slot).map_or_else(||json!({"valid":false,"qa":qa}),|e|e.payload.clone());
   b.insert(slot,Entry{revision:rev,mirror:mirror_mode,mode:"capsule".into(),payload,edu:None,capsule:Some(CapsuleProjection{manifest_sha256:expected_sha,model_sha256:model_sha,model_bytes,base64,orbit:input}),evidence:None,qa:None,opening:true});
  }
  if let Some(w)=app.get_webview_window(&label){if let Some(e)=book.0.lock().map_err(|_|"Display state locked")?.get_mut(&slot){e.opening=false;}if !qa{w.show().map_err(|e|e.to_string())?;}return Ok(json!({"slot":slot,"label":label,"reused":true}))}
  let mut builder=WebviewWindowBuilder::new(&app,&label,WebviewUrl::App("holo-panel.html".into())).title(format!("ARK HoloStation / Display {slot}")).inner_size(900.,620.).min_inner_size(350.,260.).visible(!qa);
  if let Some(s)=app.try_state::<SmokeState>(){builder=builder.data_directory(s.temp.path().join("webview"));}
  if let Err(e)=builder.build(){book.0.lock().map_err(|_|"Display state locked")?.remove(&slot);return Err(e.to_string())}
  if book.1.load(Ordering::SeqCst){if let Some(w)=app.get_webview_window(&label){let _=w.close();}return Err("Control window closed".into())}
  if let Some(e)=book.0.lock().map_err(|_|"Display state locked")?.get_mut(&slot){e.opening=false;}
  Ok(json!({"slot":slot,"label":label,"reused":false}))
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] pub fn holostation_panel_capsule_update(app:AppHandle,window:WebviewWindow,expected_sha:String,input:CapsuleOrbit)->Result<usize,String>{
 check_control(&window)?;capsule_orbit_valid(&input)?;
 let pending=app.state::<crate::PendingCapsule>();let guard=pending.0.lock().map_err(|_|"Preview unavailable")?;
 if guard.as_ref().is_none_or(|s|s.expected["sha256"]!=expected_sha){return Err("Capsule preview changed".into())}
 let book=app.state::<PanelBook>();let mut b=book.0.lock().map_err(|_|"Display state locked")?;let mut n=0;
 for e in b.values_mut().filter(|e|e.mode=="capsule"){if let Some(c)=e.capsule.as_mut().filter(|c|c.manifest_sha256==expected_sha){if c.orbit!=input{c.orbit=input.clone();e.revision=e.revision.saturating_add(1);e.qa=None;}n+=1;}}
 Ok(n)
}
#[tauri::command] pub fn holostation_panel_capsule_model(app:AppHandle,window:WebviewWindow,model_sha:String)->Result<Value,String>{
 if app.get_webview_window("main").is_none()||app.state::<PanelBook>().1.load(Ordering::SeqCst){return Err("Control window closed".into())}
 let slot=label_slot(window.label())?;let book=app.state::<PanelBook>();let b=book.0.lock().map_err(|_|"Display state locked")?;
 let c=b.get(&slot).filter(|e|e.mode=="capsule").and_then(|e|e.capsule.as_ref()).filter(|c|c.model_sha256==model_sha).ok_or("No matching projected model on this display")?;
 Ok(json!({"model_sha256":c.model_sha256,"model_bytes":c.model_bytes,"model_base64":c.base64}))
}
fn monitor_descriptor(m:&tauri::Monitor)->Value{
 use sha2::{Digest,Sha256};
 let d=json!({"name":m.name().map(String::as_str).unwrap_or("Display"),"x":m.position().x,"y":m.position().y,"width":m.size().width,"height":m.size().height,"scale":m.scale_factor()});
 let id=format!("{:x}",Sha256::digest(serde_json::to_string(&d).unwrap_or_default().as_bytes()));let mut d=d;d["id"]=id.into();d
}
fn display_window(app:&AppHandle,slot:u8)->Result<WebviewWindow,String>{
 let label=slot_label(slot)?;let book=app.state::<PanelBook>();let b=book.0.lock().map_err(|_|"Display state locked")?;
 if b.get(&slot).is_none_or(|e|e.opening){return Err("Display not ready".into())}
 app.get_webview_window(&label).ok_or("Display closed".into())
}
fn bump_display(app:&AppHandle,slot:u8){if let Ok(mut b)=app.state::<PanelBook>().0.lock(){if let Some(e)=b.get_mut(&slot){e.revision=e.revision.saturating_add(1);e.qa=None;}}}
#[tauri::command] pub async fn holostation_panel_monitors(app:AppHandle,window:WebviewWindow)->Result<Value,String>{
 check_control(&window)?;
 tauri::async_runtime::spawn_blocking(move||{
  let monitors=window.available_monitors().map_err(|e|e.to_string())?.iter().map(monitor_descriptor).collect::<Vec<_>>();
  let mut outputs=Vec::new();for slot in 1..=3{if let Ok(w)=display_window(&app,slot){let current=w.current_monitor().map_err(|e|e.to_string())?.as_ref().map(monitor_descriptor);outputs.push(json!({"slot":slot,"monitor_id":current.as_ref().map(|m|m["id"].clone()),"fullscreen":w.is_fullscreen().map_err(|e|e.to_string())?}));}}
  Ok(json!({"monitors":monitors,"outputs":outputs}))
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] pub async fn holostation_panel_place(app:AppHandle,window:WebviewWindow,slot:u8,monitor_id:String,fullscreen:bool)->Result<Value,String>{
 check_control(&window)?;slot_label(slot)?;
 tauri::async_runtime::spawn_blocking(move||{
  let w=display_window(&app,slot)?;
  let ms=w.available_monitors().map_err(|e|e.to_string())?;
  let m=ms.iter().find(|m|monitor_descriptor(m)["id"]==monitor_id).ok_or("Monitor list changed; refresh and choose again")?;
  if ms.iter().filter(|m|monitor_descriptor(m)["id"]==monitor_id).count()!=1{return Err("Ambiguous monitor identity".into())}
  let size=m.size();let pos=m.position();
  // Hidden native QA must never take over a real monitor fullscreen.
  if fullscreen&&app.try_state::<SmokeState>().is_some(){return Err("Physical fullscreen awaits user testing".into())}
  if fullscreen{
   let center=tauri::PhysicalPosition::new(pos.x as f64+size.width as f64/2.,pos.y as f64+size.height as f64/2.);
   w.set_fullscreen_on_monitor(center).map_err(|e|e.to_string())?;
  }else{
   w.set_fullscreen(false).map_err(|e|e.to_string())?;
   let outer=w.outer_size().map_err(|e|e.to_string())?;
   let x=pos.x.saturating_add(size.width.saturating_sub(outer.width).saturating_div(2) as i32);
   let y=pos.y.saturating_add(size.height.saturating_sub(outer.height).saturating_div(2) as i32);
   w.set_position(tauri::PhysicalPosition::new(x,y)).map_err(|e|e.to_string())?;
  }
  for _ in 0..15{
   let actual=w.current_monitor().map_err(|e|e.to_string())?.as_ref().map(monitor_descriptor);
   let is_full=w.is_fullscreen().map_err(|e|e.to_string())?;
   if actual.as_ref().is_some_and(|d|d["id"]==monitor_id)&&is_full==fullscreen{
    bump_display(&app,slot);return Ok(json!({"slot":slot,"monitor":actual,"fullscreen":is_full}))
   }std::thread::sleep(std::time::Duration::from_millis(80));
  }
  if fullscreen{let _=w.set_fullscreen(false);}
  bump_display(&app,slot);Err("Display placement could not be verified; refresh monitor list".into())
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] pub fn holostation_panel_windowed(app:AppHandle,window:WebviewWindow,slot:u8)->Result<(),String>{check_control(&window)?;let w=display_window(&app,slot)?;w.set_fullscreen(false).map_err(|e|e.to_string())?;bump_display(&app,slot);Ok(())}
#[tauri::command] pub fn holostation_panel_escape(app:AppHandle,window:WebviewWindow)->Result<(),String>{let slot=label_slot(window.label())?;window.set_fullscreen(false).map_err(|e|e.to_string())?;bump_display(&app,slot);Ok(())}
#[derive(Deserialize,Clone)]
#[serde(deny_unknown_fields)]
pub struct TrialObservation{pub checked:[bool;7],pub active_width_mm:Option<f64>,pub active_height_mm:Option<f64>}
fn trial_receipt(app:&AppHandle,slot:u8,monitor_id:&str,ob:TrialObservation)->Result<Value,String>{
 for v in [ob.active_width_mm,ob.active_height_mm].into_iter().flatten(){if !v.is_finite()||!(20.0..=2000.0).contains(&v){return Err("Measured active display size must be 20–2000 mm".into())}}
 if ob.active_width_mm.is_some()!=ob.active_height_mm.is_some(){return Err("Enter both measured active dimensions or neither".into())}
 let w=display_window(app,slot)?;let m=w.current_monitor().map_err(|e|e.to_string())?.ok_or("Current monitor unavailable")?;let monitor=monitor_descriptor(&m);
 if monitor["id"]!=monitor_id{return Err("Output monitor changed; refresh monitor list".into())}
 let fullscreen=w.is_fullscreen().map_err(|e|e.to_string())?;
 let book=app.state::<PanelBook>();let b=book.0.lock().map_err(|_|"Display state locked")?;let e=b.get(&slot).ok_or("Display closed")?;
 let keys=["stable_unloaded_support","ventilation_and_standard_cables","orientation_readable","all_four_markers_visible","gray_steps_readable","selected_model_interaction","exit_restores_window"];
 let checks=keys.into_iter().zip(ob.checked).map(|(k,v)|(k.to_string(),json!(v))).collect::<serde_json::Map<String,Value>>();
 Ok(json!({"schema":"ARK-HOLO-TRIAL-1","software_observed":{"slot":slot,"monitor":monitor,"fullscreen":fullscreen,"mirror":e.mirror,"mode":e.mode},"operator_observations":checks,"operator_measured_active_width_mm":ob.active_width_mm,"operator_measured_active_height_mm":ob.active_height_mm,"operator_checklist_complete":ob.checked.iter().all(|v|*v),"physical_validation":"OPERATOR_OBSERVATIONS_ONLY","engineering_approval":false,"scope":"Visual reflection pilot; no certified optical, structural or electrical verification"}))
}
#[tauri::command] pub async fn holostation_panel_trial_export(app:AppHandle,window:WebviewWindow,slot:u8,monitor_id:String,observation:TrialObservation)->Result<bool,String>{
 use tauri_plugin_dialog::DialogExt;
 check_control(&window)?;
 tauri::async_runtime::spawn_blocking(move||{let report=trial_receipt(&app,slot,&monitor_id,observation)?;let bytes=serde_json::to_vec_pretty(&report).map_err(|e|e.to_string())?;
 let Some(target)=app.dialog().file().add_filter("ARK HoloStation trial report",&["json"]).set_file_name("ARK-HoloStation-trial.json").blocking_save_file() else{return Ok(false)};
 holostation::save_exact(&target.into_path().map_err(|e|e.to_string())?,&bytes)?;Ok(true)}).await.map_err(|e|e.to_string())?
}
#[tauri::command] pub fn holostation_panel_trial_qa(app:AppHandle,window:WebviewWindow,slot:u8,monitor_id:String)->Result<Value,String>{
 check_control(&window)?;let temp=app.try_state::<SmokeState>().ok_or("Only available in isolated QA")?;
 let observation=TrialObservation{checked:[false;7],active_width_mm:None,active_height_mm:None};
 let invalid=trial_receipt(&app,slot,&monitor_id,TrialObservation{checked:[false;7],active_width_mm:Some(-1.),active_height_mm:Some(100.)}).is_err();
 let report=trial_receipt(&app,slot,&monitor_id,observation)?;let bytes=serde_json::to_vec_pretty(&report).map_err(|e|e.to_string())?;let p=temp.temp.path().join("holo-trial-qa.json");
 holostation::save_exact(&p,&bytes)?;let exact=std::fs::read(&p).map_err(|e|e.to_string())?==bytes;
 Ok(json!({"report":report,"exact":exact,"no_overwrite":holostation::save_exact(&p,&bytes).is_err(),"invalid_refused":invalid}))
}
#[tauri::command] pub fn holostation_panel_mode(app:AppHandle,window:WebviewWindow,slot:u8,mode:String)->Result<(),String>{
 check_control(&window)?;let label=slot_label(slot)?;display_mode(&mode)?;let book=app.state::<PanelBook>();let mut b=book.0.lock().map_err(|_|"Display state locked")?;let e=b.get_mut(&slot).ok_or("Display closed")?;
 if e.opening||app.get_webview_window(&label).is_none(){return Err("Display not ready".into())}
 if e.mode!=mode{e.mode=mode;e.edu=None;e.capsule=None;e.evidence=None;e.revision=e.revision.saturating_add(1);e.qa=None;}
 Ok(())
}
#[tauri::command] pub fn holostation_panel_qa_report(app:AppHandle,window:WebviewWindow,revision:u64,faces:usize,denied:bool,mode:String,markers:usize,swatches:usize,mirror_mode:String,edu_ready:bool,edu_part:String,edu_angle:f64,edu_exploded:bool,edu_faces:usize,capsule_sha:String,capsule_faces:usize,capsule_selected:String,capsule_yaw:f64,capsule_zoom:f64,capsule_wrong_digest_denied:bool,evidence_manifest:String,evidence_metadata_ready:bool,evidence_source_sha:String,evidence_source_bytes:usize)->Result<(),String>{
 if app.try_state::<SmokeState>().is_none(){return Err("Only available in isolated UI tests".into())}
 let slot=label_slot(window.label())?;let book=app.state::<PanelBook>();let mut b=book.0.lock().map_err(|_|"Display state locked")?;let e=b.get_mut(&slot).ok_or("Display closed")?;
 if e.revision!=revision{return Ok(())}eprintln!("Holo QA {slot}: revision={revision} faces={faces} denied={denied}");e.qa=Some(json!({"revision":revision,"faces":faces,"denied":denied,"mode":mode,"markers":markers,"swatches":swatches,"mirror":mirror_mode,"edu_ready":edu_ready,"edu_part":edu_part,"edu_angle":edu_angle,"edu_exploded":edu_exploded,"edu_faces":edu_faces,"capsule_sha":capsule_sha,"capsule_faces":capsule_faces,"capsule_selected":capsule_selected,"capsule_yaw":capsule_yaw,"capsule_zoom":capsule_zoom,"capsule_wrong_digest_denied":capsule_wrong_digest_denied,"evidence_manifest":evidence_manifest,"evidence_metadata_ready":evidence_metadata_ready,"evidence_source_sha":evidence_source_sha,"evidence_source_bytes":evidence_source_bytes}));Ok(())
}
#[tauri::command] pub fn holostation_panel_close(app:AppHandle,window:WebviewWindow,slot:u8)->Result<(),String>{
 check_control(&window)?;let label=slot_label(slot)?;if app.state::<PanelBook>().0.lock().map_err(|_|"Display state locked")?.get(&slot).is_some_and(|e|e.opening){return Err("Display is opening".into())}if let Some(w)=app.get_webview_window(&label){w.close().map_err(|e|e.to_string())?}app.state::<PanelBook>().0.lock().map_err(|_|"Display state locked")?.remove(&slot);Ok(())
}

#[derive(Default)] pub struct LifecycleQa(std::sync::atomic::AtomicU8);
pub fn on_window_event(w:&tauri::Window,event:&tauri::WindowEvent){
 if !matches!(event,tauri::WindowEvent::Destroyed){return}
 let app=w.app_handle();let label=w.label();
 if let Some(q)=app.try_state::<LifecycleQa>(){
  let bit=match label{"main"=>1,"holo-display-1"=>2,"holo-display-2"=>4,_=>0};
  if bit!=0{let mask=q.0.fetch_or(bit,Ordering::SeqCst)|bit;eprintln!("ARK_HOLO_LIFECYCLE destroyed {label} mask={mask}");if mask==7{println!("ARK_HOLO_LIFECYCLE PASS main and both local displays destroyed");}}
 }
 if label=="main"{
  if let Some(book)=app.try_state::<PanelBook>(){book.1.store(true,Ordering::SeqCst);if let Ok(mut b)=book.0.lock(){b.clear();}}
  for slot in 1..=3{if let Ok(label)=slot_label(slot){if let Some(display)=app.get_webview_window(&label){if let Err(e)=display.close(){eprintln!("Holo display close: {e}")}}}}
 }else if let Ok(slot)=label_slot(label){if let Some(book)=app.try_state::<PanelBook>(){if let Ok(mut b)=book.0.lock(){b.remove(&slot);}}}
}
#[tauri::command] pub fn holostation_lifecycle_qa_close(app:AppHandle,window:WebviewWindow)->Result<(),String>{
 check_control(&window)?;
 if app.try_state::<LifecycleQa>().is_none()||app.try_state::<SmokeState>().is_none(){return Err("Only available in isolated lifecycle QA".into())}
 let book=app.state::<PanelBook>();{
 let b=book.0.lock().map_err(|_|"Display state locked")?;
 for slot in [1,2]{let e=b.get(&slot).ok_or("Missing test output")?;if e.opening||e.qa.is_none()||app.get_webview_window(&slot_label(slot)?).is_none(){return Err("Test output not ready".into())}}
 }
 eprintln!("ARK_HOLO_LIFECYCLE requesting main close");window.close().map_err(|e|e.to_string())
}

pub fn restricted(label:&str,command:&str)->bool{label.starts_with("holo-display-")&&!matches!(command,"holostation_panel_get"|"holostation_panel_qa_report"|"holostation_panel_capsule_model"|"holostation_panel_escape")}
#[cfg(test)] mod tests{use super::*;#[test] fn panel_acl_and_bounds(){assert!(restricted("holo-display-1","workspace_save"));assert!(restricted("holo-display-2","vault_stats"));assert!(restricted("holo-display-3","holostation_panel_open"));assert!(!restricted("holo-display-2","holostation_panel_get"));assert!(!restricted("main","vault_stats"));assert!(label_slot("holo-display-4").is_err());assert!(mirror("remote").is_err());assert!(display_mode("remote").is_err());assert!(display_mode("calibration").is_ok());assert!(restricted("holo-display-2","holostation_panel_mode"));assert!(restricted("holo-display-2","holostation_panel_edu_open"));assert!(edu_valid(&EduInput{part:"base".into(),angle:0.,elevation:0.48,zoom:1.,exploded:false,language:"ru".into()}).is_ok());assert!(edu_valid(&EduInput{part:"unknown".into(),angle:0.,elevation:0.48,zoom:1.,exploded:false,language:"ru".into()}).is_err());}}

#[cfg(test)]mod projection_policy_tests{
 use super::*;
 #[test]fn evidence_is_explicit_bounded_and_private_off(){
  let temp=tempfile::tempdir().unwrap();let target=temp.path().join("demo.arkcapsule");crate::Vault::demo_capsule(&target).unwrap();
  let s=crate::Vault::capsule_shelf_summary(&target).unwrap();let sha=s["sha256"].as_str().unwrap();
  assert!(evidence_snapshot(&target,sha,"en",false,false).is_err());assert!(evidence_snapshot(&target,&"0".repeat(64),"en",true,false).is_err());
  let meta=evidence_snapshot(&target,sha,"en",true,false).unwrap();assert_eq!(meta["manifest_sha256"],sha);assert!(meta["source_text"].is_null());assert_eq!(meta["source_bytes"],0);
  let with=evidence_snapshot(&target,sha,"sv",true,true).unwrap();let (raw,sh)=crate::Vault::capsule_extract_content(&target,sha,"source").unwrap();assert_eq!(with["source_text"].as_str().unwrap().as_bytes(),raw.as_slice());assert_eq!(with["source_sha256"],sh);
  let (receipt,_)=crate::Vault::capsule_extract_content(&target,sha,"receipt").unwrap();let r:Value=serde_json::from_slice(&receipt).unwrap();let mut private=s.clone();private["passport"]["private_included"]=true.into();assert!(evidence_metadata(&private,&r,sha,"ru").is_err());
  assert!(!evidence_text_valid(&"x".repeat(EVIDENCE_SOURCE_MAX+1),EVIDENCE_SOURCE_MAX,true));assert!(!evidence_text_valid("x\u{202e}y",512,false));assert!(evidence_text_valid("rows\nnext",512,true));assert!(restricted("holo-display-2","holostation_panel_evidence_open"));
 }

 #[test]fn capsule_projection_bounds_and_output_acl(){
  let mut orbit=CapsuleOrbit{yaw:0.,pitch:0.35,zoom:1.,selected:"".into(),language:"en".into()};
  assert!(capsule_orbit_valid(&orbit).is_ok());orbit.zoom=2.6;assert!(capsule_orbit_valid(&orbit).is_err());orbit.zoom=1.;orbit.selected="x".repeat(161);assert!(capsule_orbit_valid(&orbit).is_err());orbit.selected="ok".into();orbit.yaw=f64::NAN;assert!(capsule_orbit_valid(&orbit).is_err());
  for c in ["holostation_panel_capsule_model","holostation_panel_escape"]{assert!(!restricted("holo-display-2",c));}
  for c in ["holostation_panel_capsule_open","holostation_panel_capsule_update","holostation_panel_capsule_clear","holostation_panel_monitors","holostation_panel_place","holostation_panel_windowed","holostation_panel_trial_export","holostation_panel_trial_qa","vault_stats","capsule_read_content"]{assert!(restricted("holo-display-2",c));}
 }
}
