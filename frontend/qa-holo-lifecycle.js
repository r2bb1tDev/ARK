'use strict';
(async()=>{
 const invoke=window.__TAURI__?.core?.invoke;if(!invoke)return;
 try{
  const profile={screenWidthMm:230,screenDepthMm:150,screenBodyHeightMm:12,plateWidthMm:310,plateLengthMm:220,plateThicknessMm:3,railWidthMm:30,sideClearanceMm:10,screenClearanceMm:7,frontFootMm:18,rearFootMm:18,frontStopMm:9,printerBedXmm:220,printerBedYmm:220,printerHeightMm:220};
  await invoke('holostation_panel_open',{slot:1,mirrorMode:'direct',input:{profile,yaw:-.55,pitch:.43,zoom:1,explode:0,selected:'',language:'en'}});
  await invoke('holostation_panel_edu_open',{slot:2,mirrorMode:'x',input:{part:'base',angle:0,elevation:.48,zoom:1,exploded:false,language:'en'}});
  const end=Date.now()+20000;let ready=false;
  while(Date.now()<end){const s=await invoke('holostation_panel_status');if(s.some(e=>e.slot===1&&e.qa?.faces===104&&e.qa?.denied===true)&&s.some(e=>e.slot===2&&e.qa?.edu_ready&&e.qa?.denied===true)){ready=true;break}await new Promise(r=>setTimeout(r,150))}
  if(!ready)throw Error('Two display WebViews not ready');
  await invoke('holostation_lifecycle_qa_close');
 }catch(e){try{await invoke('ui_smoke_report',{report:{status:'FAIL',checks:[],error:String(e)}})}catch(_){}}
})();