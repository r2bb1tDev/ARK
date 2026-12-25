const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('frontend/release-update.js','utf8');
function fixture(enabled=true, result={status:'available',version:'0.5.1'}) {
  const elements=Object.fromEntries(['#ark-update-check','#ark-update-install','#ark-update-status'].map(x=>[x,{disabled:x.endsWith('check'),hidden:x.endsWith('install'),textContent:''}]));
  const calls=[];let consent=false;
  const context={document:{getElementById:()=>({querySelector:k=>elements[k]})},window:{confirm:()=>consent}};
  vm.createContext(context);vm.runInContext(source+'\nglobalThis.module=ArkReleaseUpdate;',context);
  const invoke=async(command,args)=>{calls.push([command,args]);if(command==='release_update_status')return{enabled};if(command==='release_update_check'){if(result instanceof Error)throw result;return result}if(command==='release_update_install')return{status:'installer_started'};throw Error(command)};
  return {api:context.module,elements,calls,invoke,consent:()=>{consent=true}};
}
(async()=>{
  for(const lang of ['ru','en','sv']){
    const f=fixture(false);const html=f.api.render(lang);assert.ok(html.includes('ark-update-check'));
    await f.api.bind(f.invoke,lang);assert.equal(f.calls.length,1);assert.equal(f.calls[0][0],'release_update_status');assert.ok(f.elements['#ark-update-check'].disabled);assert.ok(f.elements['#ark-update-install'].hidden);
  }
  const f=fixture();await f.api.bind(f.invoke,'en');assert.equal(f.calls.length,1);
  await f.elements['#ark-update-check'].onclick();assert.equal(f.calls[1][0],'release_update_check');
  assert.equal(f.elements['#ark-update-install'].hidden,false);
  await f.elements['#ark-update-install'].onclick();assert.equal(f.calls.length,2);
  f.consent();await f.elements['#ark-update-install'].onclick();assert.equal(f.calls.length,3);assert.equal(f.calls[2][0],'release_update_install');assert.equal(f.calls[2][1].version,'0.5.1');assert.equal(f.calls[2][1].confirmed,true);
  const no=fixture(true,{status:'current'});await no.api.bind(no.invoke,'sv');await no.elements['#ark-update-check'].onclick();assert.ok(no.elements['#ark-update-install'].hidden);
  const err=fixture(true,new Error('offline'));await err.api.bind(err.invoke,'ru');await err.elements['#ark-update-check'].onclick();assert.ok(err.elements['#ark-update-install'].hidden);assert.equal(err.elements['#ark-update-check'].disabled,false);
  console.log('UPDATE_UI_TESTS_PASS: RU/EN/SV, disabled, manual check, cancel, explicit install, current, offline failure');
})().catch(err=>{console.error(err);process.exit(1)});
