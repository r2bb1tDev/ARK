'use strict';
const panelInvoke=window.__TAURI__?.core?.invoke;
let panelRevision=0,panelBusy=false,panelDenied=null;
const panelWords={ru:{title:'СИНХРОНИЗИРОВАННЫЙ ЭКРАН',ready:'ЛОКАЛЬНО / ТОЛЬКО ПРОСМОТР / ЭТАЛОННАЯ ГЕОМЕТРИЯ',empty:'Ожидание нового проверенного расчёта.'},en:{title:'SYNCHRONIZED DISPLAY',ready:'LOCAL / READ ONLY / REFERENCE GEOMETRY',empty:'Waiting for valid geometry.'},sv:{title:'SYNKRONISERAD SKÄRM',ready:'LOKALT / ENDAST VISNING / REFERENSGEOMETRI',empty:'Väntar på giltig geometri.'}};
const calWords={ru:'КАЛИБРОВКА / Проверьте ориентацию, четыре угла, контраст и текст. Метки не задают физический размер.',en:'CALIBRATION / Check orientation, four corners, contrast and text. Markers do not represent physical dimensions.',sv:'KALIBRERING / Kontrollera riktning, fyra hörn, kontrast och text. Markeringar anger inte fysiska mått.'};
const eduNotes={ru:"EDU-001 / Учебный макет, не рабочее изделие.",en:"EDU-001 / Educational reference, not a functional device.",sv:"EDU-001 / Utbildningsmodell, inte en fungerande produkt."};
let panelEduState=null;
let panelCapsuleState=null,panelCapsuleWrongDigestDenied=false;
function drawCapsuleOutput(){const c=panelCapsuleState;if(c?.mesh)c.faces=drawLocalMesh($('#panel-capsule-canvas'),c.mesh,c.orbit,c.orbit.selected,false,true)}
async function renderCapsuleOutput(meta,qa){
 if(!meta?.model_sha256||meta.model_bytes>8*1024*1024)throw Error('Invalid projection metadata');
 if(!panelCapsuleState||panelCapsuleState.sha!==meta.model_sha256){
  const payload=await panelInvoke('holostation_panel_capsule_model',{modelSha:meta.model_sha256});
  if(payload.model_sha256!==meta.model_sha256||payload.model_bytes!==meta.model_bytes)throw Error('Projection digest mismatch');
  const str=atob(payload.model_base64),bytes=new Uint8Array(str.length);for(let i=0;i<str.length;i++)bytes[i]=str.charCodeAt(i);
  if(bytes.length!==meta.model_bytes)throw Error('Projection size mismatch');
  const digest=Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',bytes))).map(v=>v.toString(16).padStart(2,'0')).join('');
  if(digest!==meta.model_sha256)throw Error('Projection bytes mismatch');
  panelCapsuleState={sha:digest,mesh:parseLocalGlb(bytes.buffer),orbit:meta.orbit,faces:0};
  panelCapsuleWrongDigestDenied=false;if(qa){try{await panelInvoke('holostation_panel_capsule_model',{modelSha:'0'.repeat(64)})}catch(e){panelCapsuleWrongDigestDenied=String(e).includes('No matching projected model')}}
 }else panelCapsuleState.orbit=meta.orbit;
 drawCapsuleOutput();
 $('#holo-view-detail').textContent='GLB 2.0 / '+meta.model_sha256.slice(0,16)+' / '+panelCapsuleState.faces+' TRIANGLES / UNVERIFIED CONTENT';
}

let panelEvidenceState=null;
const panelEvidenceWords={ru:{title:'ПАСПОРТ / ИСТОЧНИК',model:'Модель',revision:'Редакция',manifest:'Капсула SHA-256',modelSha:'Модель SHA-256',sourceSha:'Текст SHA-256',source:'Вложенный текст',omitted:'Показ только метаданных. Текст не передан.',trust:'ТОЧНЫЕ БАЙТЫ / СОДЕРЖАНИЕ НЕ ПОДТВЕРЖДЕНО'},en:{title:'PASSPORT / SOURCE',model:'Model',revision:'Revision',manifest:'Capsule SHA-256',modelSha:'Model SHA-256',sourceSha:'Text SHA-256',source:'Embedded text',omitted:'Metadata only. No source text transmitted.',trust:'VERIFIED BYTES / UNVERIFIED CONTENT'},sv:{title:'PASS / KÄLLA',model:'Modell',revision:'Version',manifest:'Kapsel SHA-256',modelSha:'Modell SHA-256',sourceSha:'Text SHA-256',source:'Inbäddad text',omitted:'Endast metadata. Ingen källtext överförd.',trust:'KONTROLLERADE BYTE / EJ VERIFIERAT INNEHÅLL'}};
function clearEvidenceOutput(){panelEvidenceState=null;$('#panel-evidence-body').replaceChildren();$('#panel-evidence-head').textContent='';$('#panel-evidence-trust').textContent='';$('#panel-evidence-source').textContent='';$('#panel-evidence-source-label').textContent=''}
async function renderEvidenceOutput(e){
 clearEvidenceOutput();
 const digest=s=>typeof s==='string'&&/^[0-9a-f]{64}$/.test(s);
 if(!digest(e.manifest_sha256)||!digest(e.model_sha256)||!(e.source_sha256===null||digest(e.source_sha256))||e.integrity!=='VERIFIED_BYTES_ONLY'||e.trust!=='UNVERIFIED_CONTENT')throw Error('Evidence metadata mismatch');
 if(!['title','model','revision'].every(k=>typeof e[k]==='string'&&new TextEncoder().encode(e[k]).length<=512))throw Error('Evidence field bound');
 let sourceSha='',sourceBytes=0;
 if(e.source_text!==null){
  if(typeof e.source_text!=='string')throw Error('Invalid source text');const bytes=new TextEncoder().encode(e.source_text);
  if(!bytes.length||bytes.length>8192||bytes.length!==e.source_bytes)throw Error('Evidence source size mismatch');
  sourceSha=Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',bytes))).map(v=>v.toString(16).padStart(2,'0')).join('');if(sourceSha!==e.source_sha256)throw Error('Evidence source bytes mismatch');sourceBytes=bytes.length;
 }else if(e.source_bytes!==0)throw Error('Evidence source metadata mismatch');
 const w=panelEvidenceWords[e.language]||panelEvidenceWords.en;
 $('#panel-evidence-head').textContent=e.title;$('#panel-evidence-trust').textContent=w.trust;
 const box=$('#panel-evidence-body');for(const [label,value] of [[w.model,e.model],[w.revision,e.revision],[w.manifest,e.manifest_sha256],[w.modelSha,e.model_sha256],[w.sourceSha,e.source_sha256||'—']]){
  const row=document.createElement('div'),lab=document.createElement('span'),val=document.createElement('strong');lab.textContent=label;val.textContent=value;row.append(lab,val);box.append(row)
 }
 $('#panel-evidence-source-label').textContent=w.source;$('#panel-evidence-source').textContent=e.source_text===null?w.omitted:e.source_text;
 const expectedFields=[e.model,e.revision,e.manifest_sha256,e.model_sha256,e.source_sha256||'—'];
 const metadataReady=$('#panel-evidence-head').textContent===e.title&&box.children.length===5&&expectedFields.every((v,i)=>box.children[i].lastChild.textContent===v);
 if(e.source_text!==null){const displayed=new TextEncoder().encode($('#panel-evidence-source').textContent);const renderedSha=Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',displayed))).map(v=>v.toString(16).padStart(2,'0')).join('');if(renderedSha!==sourceSha||displayed.length!==sourceBytes)throw Error('Displayed source differs from verified text')}
 panelEvidenceState={manifest:e.manifest_sha256,metadataReady,sourceSha,sourceBytes};
 $('#holo-view-detail').textContent=w.title+' / '+w.trust;
}

async function panelSetMode(mode,edu=null,capsule=null,qa=false,evidence=null){
 const cal=mode==='calibration',isEdu=mode==='edu'&&edu,isCapsule=mode==='capsule'&&capsule,isEvidence=mode==='evidence'&&evidence;
 document.body.dataset.panelMode=isEvidence?'evidence':isCapsule?'capsule':isEdu?'edu':cal?'calibration':'geometry';
 $('#panel-calibration').hidden=!cal;$('#holo-assembly-canvas').hidden=cal||!!isEdu||!!isCapsule||!!isEvidence;$('#panel-edu-canvas').hidden=!isEdu;$('#panel-capsule-canvas').hidden=!isCapsule;if(!isCapsule){panelCapsuleState=null;panelCapsuleWrongDigestDenied=false;const c=$('#panel-capsule-canvas');c.width=1;c.height=1;}
 panelEduState=null;
 $('#panel-evidence').hidden=!isEvidence;if(!isEvidence)clearEvidenceOutput();
 if(isEvidence){await renderEvidenceOutput(evidence)}
 else if(cal)$('#holo-view-detail').textContent=calWords[state.lang]||calWords.en;
 else if(isCapsule){await renderCapsuleOutput(capsule,qa)}
 else if(isEdu){panelEduState=await ArkAtlas.attachReadOnly($('#panel-edu-canvas'),edu);$('#holo-view-detail').textContent=(eduNotes[state.lang]||eduNotes.en)+' / '+edu.part.toUpperCase()+(panelEduState.ready?' / GLB 2.0':' / WAITING')}
 else holoViewDraw();
}
async function pollPanel(){
 if(panelBusy||!panelInvoke)return;panelBusy=true;
 try{
  const snapshot=await panelInvoke('holostation_panel_get',{since:panelRevision});
  if(!snapshot)return;
  const p=snapshot.payload;panelRevision=snapshot.revision;
  document.body.dataset.panelMirror=snapshot.mirror;document.body.dataset.panelFullscreen=String(snapshot.fullscreen===true);
  if(p.valid){state.lang=p.language;holoProfile=p.profile;holoPlan=p.plan;holoOrbit=p.orbit;}else{holoPlan=null;holoProfile=null;}
  if(snapshot.mode==='edu'&&snapshot.edu)state.lang=snapshot.edu.language;if(snapshot.mode==='capsule'&&snapshot.capsule)state.lang=snapshot.capsule.orbit.language;if(snapshot.mode==='evidence'&&snapshot.evidence)state.lang=snapshot.evidence.language;
  const w=panelWords[state.lang]||panelWords.en;document.documentElement.lang=state.lang;
  $('#panel-title').textContent=w.title+' / '+String(snapshot.slot).padStart(2,'0');
  $('#panel-rev').textContent='REV '+panelRevision+' / '+snapshot.mirror.toUpperCase();
  $('#panel-status').textContent=w.ready;
  if(!holoPlan)$('#holo-view-detail').textContent=w.empty;
  await panelSetMode(snapshot.mode,snapshot.edu,snapshot.capsule,p.qa,snapshot.evidence);
  if(p.qa){
   if(panelDenied===null){try{await panelInvoke('vault_stats');panelDenied=false}catch(e){panelDenied=String(e).includes('Display is read-only')}}
   await panelInvoke('holostation_panel_qa_report',{revision:panelRevision,faces:snapshot.mode==="geometry"?holoRenderedFaces:0,denied:panelDenied,mode:document.body.dataset.panelMode,markers:!$("#panel-calibration").hidden&&getComputedStyle($("#panel-calibration")).display!=="none"?document.querySelectorAll("[data-cal-marker]").length:0,swatches:!$("#panel-calibration").hidden&&getComputedStyle($("#panel-calibration")).display!=="none"?document.querySelectorAll("[data-cal-swatch]").length:0,mirrorMode:document.body.dataset.panelMirror,eduReady:!!panelEduState?.ready,eduPart:panelEduState?.part||"",eduAngle:panelEduState?.angle||0,eduExploded:!!panelEduState?.exploded,eduFaces:panelEduState?.faces||0,capsuleSha:panelCapsuleState?.sha||'',capsuleFaces:panelCapsuleState?.faces||0,capsuleSelected:panelCapsuleState?.orbit.selected||'',capsuleYaw:panelCapsuleState?.orbit.yaw||0,capsuleZoom:panelCapsuleState?.orbit.zoom||0,capsuleWrongDigestDenied:panelCapsuleWrongDigestDenied,evidenceManifest:panelEvidenceState?.manifest||'',evidenceMetadataReady:!!panelEvidenceState?.metadataReady,evidenceSourceSha:panelEvidenceState?.sourceSha||'',evidenceSourceBytes:panelEvidenceState?.sourceBytes||0});
  }
 }catch(e){holoPlan=null;await panelSetMode('geometry');$('#panel-status').textContent='DISPLAY DISCONNECTED';$('#holo-view-detail').textContent='No current synchronized geometry.';panelRevision=0;}
 finally{panelBusy=false}
}
new ResizeObserver(scheduleHoloView).observe($('#holo-assembly-canvas'));new ResizeObserver(()=>{if(document.body.dataset.panelMode==='capsule')drawCapsuleOutput()}).observe($('#panel-capsule-canvas'));
document.addEventListener('keydown',e=>{if(e.key==='Escape'){e.preventDefault();panelInvoke?.('holostation_panel_escape').catch(()=>{})}});setInterval(pollPanel,250);pollPanel();