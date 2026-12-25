const fs=require('node:fs'),vm=require('node:vm'),assert=require('node:assert/strict'),{webcrypto}=require('node:crypto');
const p={mesh:{},digest:'example',angle:{yaw:0,pitch:0,zoom:1}};
const buttons=['open','pinch','left','right','up','down','lost'].map(k=>({dataset:{gestureTraining:k}}));
const elements=Object.fromEntries(['probe','start','stop','mode','mirror','status','preview','training-state'].map(k=>['#gesture-'+k,{}]));
let cameraCalls=0,draws=0,requests=0;
const ctx={state:{lang:'en',page:'registry'},capsuleReadView:p,capsulePending:{sha256:p.digest},document:{addEventListener(){},querySelectorAll:()=>buttons},window:{addEventListener(){}},$:k=>elements[k],safe:String,holoDelta:(x,y)=>[x,y],drawCapsuleRead:()=>draws++,navigator:{mediaDevices:{getUserMedia(){cameraCalls++;throw Error('Camera called during rehearsal')}}},crypto:webcrypto,Uint8Array,fetch:async(url)=>{requests++;if(url.endsWith('manifest.json'))return{ok:true,json:async()=>({schema:'ARK-GESTURE-PROVIDER-1',version:'0.10.21',model_sha256:'fbc2a30080c3c557093b5ddfc334698132eb341044ccee322ccf8bcf3607cde1'})};return{ok:true,arrayBuffer:async()=>new ArrayBuffer(137735)}}};
vm.createContext(ctx);
vm.runInContext(fs.readFileSync('frontend/gesture-core.js','utf8'),ctx);
vm.runInContext(fs.readFileSync('frontend/gesture.js','utf8'),ctx);
const run=s=>vm.runInContext(s,ctx);
const click=k=>buttons.find(b=>b.dataset.gestureTraining===k).onclick();
(async()=>{
 run('bindGestureUI(capsuleReadView)');assert.equal(elements['#gesture-start'].disabled,true);
 click('right');assert.equal(p.angle.yaw,0);
 click('open');click('pinch');click('right');assert(p.angle.yaw>0);const yaw=p.angle.yaw;
 click('lost');click('right');assert.equal(p.angle.yaw,yaw);
 elements['#gesture-mode'].onchange({target:{value:'zoom'}});click('down');assert.equal(p.angle.zoom,1);
 click('open');click('pinch');click('up');assert(p.angle.zoom>1);const zoom=p.angle.zoom;
 ctx.state.page='overview';click('up');assert.equal(p.angle.zoom,zoom);
 run('gestureContextGuard()');ctx.state.page='registry';click('up');assert.equal(p.angle.zoom,zoom);
 assert.equal(cameraCalls,0);assert.equal(requests,0);assert.equal(draws,2);
 for(const lang of ['ru','en','sv']){ctx.state.lang=lang;assert(run('gestureUI()').includes('data-gesture-training="lost"'))}
 await assert.rejects(run("gestureLoad('IMAGE')"),/Provider integrity mismatch: vision_bundle.mjs/);assert.equal(requests,2);assert.equal(cameraCalls,0);
 console.log('GESTURE_UI_PASS: actual UI handlers, open/pinch/loss, zoom, context exit, RU/EN/SV, zero camera or fetch during rehearsal, tampered SDK refused before import');
})().catch(err=>{console.error(err);process.exit(1)});