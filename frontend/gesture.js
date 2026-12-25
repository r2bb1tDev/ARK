'use strict';
// Opt-in local MediaPipe controller. No camera until the explicit Start action; no frame storage.
const gestureWords={
 ru:{title:'Управление рукой — локальный модуль H2',note:'Опциональная камера обрабатывается локально. Только поворот или приближение этой 3D-модели. Не управляет файлами, системным курсором или подтверждениями. Сначала разожмите пальцы, затем удерживайте щепоть и перемещайте кисть. При потере руки движение прекращается.',probe:'Проверить локальный модуль без камеры',start:'Включить камеру',stop:'Остановить камеру',orbit:'Поворот',zoom:'Масштаб',mirror:'Зеркалить координаты камеры по X',off:'Камера выключена',ready:'Локальный модуль проверен; камера выключена',loading:'Загрузка локального модуля…',active:'Камера активна: ',missing:'Пакет распознавания отсутствует в компактной сборке',error:'Ошибка модуля: ',pending:'Ожидание разрешения камеры…'},
 en:{title:'Hand control — local H2 module',note:'Optional camera processing stays local. Only orbit or zoom of this 3D model; no files, OS cursor or confirmations. Open the pinch first, then hold a pinch and move your hand. Tracking loss stops movement.',probe:'Check local module without camera',start:'Start camera',stop:'Stop camera',orbit:'Orbit',zoom:'Zoom',mirror:'Mirror camera X coordinates',off:'Camera off',ready:'Local module checked; camera off',loading:'Loading local module…',active:'Camera active: ',missing:'Recognition package absent in compact build',error:'Module error: ',pending:'Waiting for camera permission…'},
 sv:{title:'Handstyrning — lokal H2-modul',note:'Valfri kamerabehandling sker lokalt. Endast rotation eller zoom av denna 3D-modell; inga filer, systemmarkörer eller bekräftelser. Öppna greppet först, håll sedan ihop fingrarna och flytta handen. Vid förlorad spårning stannar rörelsen.',probe:'Kontrollera lokal modul utan kamera',start:'Starta kamera',stop:'Stoppa kamera',orbit:'Rotera',zoom:'Zooma',mirror:'Spegla kamerans X-koordinat',off:'Kamera av',ready:'Lokal modul kontrollerad; kamera av',loading:'Laddar lokal modul…',active:'Kamera aktiv: ',missing:'Igenkänningspaket saknas i kompakt version',error:'Modulfel: ',pending:'Väntar på kameratillstånd…'}};
const GESTURE_MODEL_SHA='fbc2a30080c3c557093b5ddfc334698132eb341044ccee322ccf8bcf3607cde1';
let gestureStatus='off',gestureDetail='',gestureReady=false,gestureGeneration=0,gestureBusy=false,gestureStream=null,gestureVideo=null,gestureLandmarker=null,gestureFrame=0,gestureTarget=null,gestureMode='orbit',gestureMirror=false,gestureClutch=null;
function gw(){return gestureWords[state.lang]||gestureWords.en}
function gestureUI(){const w=gw();return '<section class="panel"><div class="eyebrow">ARK / HOLOSTATION / LOCAL H2</div><h3>'+safe(w.title)+'</h3><p class="note">'+safe(w.note)+'</p><div class="holo-actions"><button id="gesture-probe" class="secondary">'+safe(w.probe)+'</button><button id="gesture-start" class="primary">'+safe(w.start)+'</button><button id="gesture-stop" class="secondary">'+safe(w.stop)+'</button><select id="gesture-mode" class="input"><option value="orbit" '+(gestureMode==='orbit'?'selected':'')+'>'+safe(w.orbit)+'</option><option value="zoom" '+(gestureMode==='zoom'?'selected':'')+'>'+safe(w.zoom)+'</option></select><label><input id="gesture-mirror" type="checkbox" '+(gestureMirror?'checked':'')+'> '+safe(w.mirror)+'</label></div><p id="gesture-status" role="status" class="note"></p><div id="gesture-preview"></div></section>'}
function gesturePaint(){const w=gw(),s=$('#gesture-status');if(s)s.textContent=gestureStatus==='error'?w.error+gestureDetail:gestureStatus==='active'?w.active+gestureDetail:w[gestureStatus]||w.off;
 const a=$('#gesture-probe'),b=$('#gesture-start'),c=$('#gesture-stop');if(a)a.disabled=gestureBusy||!!gestureStream;if(b)b.disabled=gestureBusy||!!gestureStream||!gestureReady;if(c)c.disabled=!gestureBusy&&!gestureStream;
 const box=$('#gesture-preview');if(box&&gestureVideo&&gestureStream&&gestureVideo.parentNode!==box)box.appendChild(gestureVideo)
}
function gestureContextValid(p){return !!p?.mesh&&state.page==='registry'&&capsuleReadView===p&&capsulePending?.sha256===p.digest}
function gestureStop(){gestureGeneration++;if(gestureFrame)cancelAnimationFrame(gestureFrame);gestureFrame=0;try{gestureStream?.getTracks().forEach(t=>t.stop())}catch{};gestureStream=null;if(gestureVideo){gestureVideo.srcObject=null;gestureVideo.remove()}gestureVideo=null;try{gestureLandmarker?.close()}catch{};gestureLandmarker=null;gestureClutch?.reset();gestureTarget=null;gestureBusy=false;gestureStatus=gestureReady?'ready':'off';gestureDetail='';gesturePaint()}
function gestureContextGuard(){if((gestureBusy||gestureStream)&&!gestureContextValid(gestureTarget))gestureStop()}
async function gestureProviderManifest(){try{const r=await fetch('./gesture-provider/manifest.json',{cache:'no-store'});if(!r.ok)return null;const m=await r.json();if(m.schema!=='ARK-GESTURE-PROVIDER-1'||m.version!=='0.10.21'||m.model_sha256!==GESTURE_MODEL_SHA)return null;return m}catch{return null}}
async function gestureLoad(mode){
 if(!await gestureProviderManifest())throw Error('Local gesture provider unavailable');
 const bytes=new Uint8Array(await (await fetch('./gesture-provider/hand_landmarker.task',{cache:'no-store'})).arrayBuffer());if(bytes.length!==7819105)throw Error('Model byte length differs');const sha=Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',bytes))).map(v=>v.toString(16).padStart(2,'0')).join('');if(sha!==GESTURE_MODEL_SHA)throw Error('Model integrity mismatch');
 const sdk=await import('./gesture-provider/vision_bundle.mjs');
 const files=await sdk.FilesetResolver.forVisionTasks(new URL('./gesture-provider/wasm',location.href).href);
 return sdk.HandLandmarker.createFromOptions(files,{baseOptions:{modelAssetBuffer:bytes,delegate:'CPU'},runningMode:mode,numHands:2,minHandDetectionConfidence:.6,minHandPresenceConfidence:.6,minTrackingConfidence:.6});
}
async function gestureProviderTest(positive=false){
 const model=await gestureLoad('IMAGE');try{const blank=document.createElement('canvas');blank.width=320;blank.height=240;const ctx=blank.getContext('2d');ctx.fillStyle='#000';ctx.fillRect(0,0,320,240);const t=performance.now(),none=model.detect(blank);const blankMs=performance.now()-t;if(none.landmarks.length!==0)throw Error('Blank image falsely detected hands');
 let hands=0,keypoints=0,sampleValid=false,sampleMs=0;if(positive){const img=new Image();img.src='./gesture-provider/hand_model.png';await img.decode();const at=performance.now(),r=model.detect(img);sampleMs=performance.now()-at;hands=r.landmarks.length;keypoints=r.landmarks[0]?.length||0;sampleValid=!!ArkGestureCore.sampleFromLandmarks(r.landmarks[0],img.width/img.height);if(hands<1||keypoints!==21)throw Error('Official sample did not return 21 hand landmarks')}
 return {blankHands:none.landmarks.length,blankMs,hands,keypoints,sampleValid,sampleMs,modelSha:GESTURE_MODEL_SHA}
 }finally{model.close()}
}
async function gestureProviderVideoTest(positive=true){
 const model=await gestureLoad('VIDEO');let stream=null,video=null;
 try{
  let img=null;if(positive){img=new Image();img.src='./gesture-provider/hand_model.png';await img.decode()}
  const canvas=document.createElement('canvas');if(img){const ratio=Math.min(1,640/Math.max(img.width,img.height));canvas.width=Math.max(1,Math.round(img.width*ratio));canvas.height=Math.max(1,Math.round(img.height*ratio))}else{canvas.width=320;canvas.height=240}const ctx=canvas.getContext('2d');
  const firstFrame=()=>{if(img)ctx.drawImage(img,0,0,canvas.width,canvas.height);else{ctx.fillStyle='#080808';ctx.fillRect(0,0,canvas.width,canvas.height)}};
  if(typeof canvas.captureStream!=='function')throw Error('Local synthetic video stream unavailable');
  firstFrame();stream=canvas.captureStream(10);const track=stream.getVideoTracks()[0];if(!track||typeof track.requestFrame!=='function')throw Error('Synthetic video track unavailable');
  video=document.createElement('video');video.muted=true;video.playsInline=true;video.style.cssText='position:fixed;left:1px;top:1px;width:1px;height:1px;opacity:.01;pointer-events:none';document.body.appendChild(video);video.srcObject=stream;
  const playback=video.play();track.requestFrame();await Promise.race([playback,new Promise((_,reject)=>setTimeout(()=>reject(Error("Synthetic video play timeout")),4000))]);
  const frame=async(draw)=>{let cancel=null;await new Promise((resolve,reject)=>{let done=false;const timer=setTimeout(()=>{if(done)return;done=true;if(cancel)cancel();reject(Error('Synthetic video frame timeout'))},4000);const finish=()=>{if(done)return;done=true;clearTimeout(timer);resolve()};if(typeof video.requestVideoFrameCallback==='function'){const id=video.requestVideoFrameCallback(finish);cancel=()=>video.cancelVideoFrameCallback(id)}else setTimeout(finish,140);draw();track.requestFrame()});if(video.readyState<2)throw Error('Synthetic video not ready');return model.detectForVideo(video,performance.now())};
  const r=await frame(firstFrame);if(positive&&(!r.landmarks.length||r.landmarks[0].length!==21))throw Error('Video sample did not return 21 landmarks');if(!positive&&r.landmarks.length!==0)throw Error('Blank video falsely detected hands');
  let blank=-1;for(let i=0;i<5;i++){const b=await frame(()=>{ctx.fillStyle='#000';ctx.fillRect(0,0,canvas.width,canvas.height)});blank=b.landmarks.length;if(blank===0)break}
  if(blank!==0)throw Error('Video tracking did not release on empty frame');
  stream.getTracks().forEach(t=>t.stop());return {hands:r.landmarks.length,keypoints:r.landmarks[0]?.length||0,blankHands:blank,tracksEnded:stream.getTracks().every(t=>t.readyState==='ended')}
 }finally{stream?.getTracks().forEach(t=>t.stop());if(video){video.srcObject=null;video.remove()}model.close()}
}
async function gestureProbe(p){if(gestureBusy||gestureStream||!gestureContextValid(p))return;gestureTarget=p;const gen=++gestureGeneration;gestureBusy=true;gestureStatus='loading';gesturePaint();try{if(!await gestureProviderManifest()){if(gen===gestureGeneration){gestureReady=false;gestureStatus='missing'}return}
 await gestureProviderTest(false);if(gen===gestureGeneration&&gestureContextValid(p)){gestureReady=true;gestureStatus='ready'}
 }catch(e){if(gen===gestureGeneration){gestureReady=false;gestureStatus='error';gestureDetail=String(e)}}finally{if(gen===gestureGeneration){gestureBusy=false;gesturePaint()}}}
function gestureApply(p,action){if(!gestureContextValid(p)||!action)return;let dx=gestureMirror?-action.yaw:action.yaw;const d=holoDelta(dx,action.pitch);p.angle.yaw=(p.angle.yaw+d[0])%(2*Math.PI);p.angle.pitch=Math.max(-1.3,Math.min(1.3,p.angle.pitch+d[1]));p.angle.zoom=Math.max(.4,Math.min(2.5,p.angle.zoom*action.zoomFactor));drawCapsuleRead()}
async function gestureStart(p){
 if(!gestureReady||gestureBusy||gestureStream||!gestureContextValid(p))return;
 gestureTarget=p;const gen=++gestureGeneration;gestureBusy=true;gestureStatus='loading';gestureClutch=new ArkGestureCore.Clutch();gestureClutch.setMode(gestureMode);gesturePaint();
 try{
  const model=await gestureLoad('VIDEO');if(gen!==gestureGeneration||!gestureContextValid(p)){model.close();return}gestureLandmarker=model;gestureStatus='pending';gesturePaint();
  if(!navigator.mediaDevices?.getUserMedia)throw Error('Camera permission API unavailable on this device');
  const stream=await navigator.mediaDevices.getUserMedia({video:{width:{ideal:320},height:{ideal:240},frameRate:{ideal:15,max:20}},audio:false});
  if(gen!==gestureGeneration||!gestureContextValid(p)){stream.getTracks().forEach(t=>t.stop());return}gestureStream=stream;for(const track of stream.getTracks())track.addEventListener('ended',()=>{if(gen===gestureGeneration)gestureStop()});
  const video=document.createElement('video');video.muted=true;video.playsInline=true;video.style.maxWidth='320px';video.style.width='100%';video.srcObject=stream;gestureVideo=video;gesturePaint();await video.play();
  if(gen!==gestureGeneration||!gestureContextValid(p)){stream.getTracks().forEach(t=>t.stop());return}
  gestureBusy=false;gestureStatus='active';gestureDetail='waiting-open';gesturePaint();let lastFrame=-1,lastTime=0;
  const tick=()=>{if(gen!==gestureGeneration)return;if(!gestureContextValid(p)||!gestureStream){gestureStop();return}try{const now=performance.now();if(now-lastTime>=90&&video.readyState>=2&&video.currentTime!==lastFrame){lastTime=now;lastFrame=video.currentTime;const r=model.detectForVideo(video,now);const sample=r.landmarks.length===1?ArkGestureCore.sampleFromLandmarks(r.landmarks[0],video.videoWidth/video.videoHeight):null;gestureApply(p,gestureClutch.feed(sample,now));gestureDetail=gestureClutch.state;gesturePaint()}gestureFrame=requestAnimationFrame(tick)}catch(e){gestureStop();gestureStatus='error';gestureDetail=String(e);gesturePaint()}};
  gestureFrame=requestAnimationFrame(tick);
 }catch(e){if(gen===gestureGeneration){gestureStop();gestureStatus='error';gestureDetail=String(e);gesturePaint()}}
}
function bindGestureUI(p){const a=$('#gesture-probe');if(!a)return;gestureContextGuard();a.onclick=()=>gestureProbe(p);$('#gesture-start').onclick=()=>gestureStart(p);$('#gesture-stop').onclick=gestureStop;$('#gesture-mode').onchange=e=>{gestureMode=e.target.value;gestureClutch?.setMode(gestureMode)};$('#gesture-mirror').onchange=e=>{gestureMirror=e.target.checked;gestureClutch?.reset()};gesturePaint()}
document.addEventListener('visibilitychange',()=>{if(document.hidden&&(gestureBusy||gestureStream))gestureStop()});window.addEventListener('pagehide',gestureStop);window.addEventListener('blur',()=>{if(gestureStream)gestureStop()});
