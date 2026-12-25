'use strict';
// Local evidence lineage: actual persisted links, never inferred content trust.
let lineageDocId='',lineagePassportId='';
const lineageWords={
ru:{title:'Карта происхождения знаний',sub:'От оригинала к записи, паспорту и 3D-модели',doc:'Запись знания',source:'Первоисточник',passport:'Паспорт объекта',model:'3D-оригинал',choose:'Выберите запись',choosePassport:'Связанные паспорта',noDoc:'В архиве пока нет записей',none:'Нет связи',match:'Совпадает редакция',stale:'Редакция изменилась',missing:'Отсутствует',linked:'Связь сохранена',exact:'Точная связь',note:'Связи основаны на локальном реестре и SHA-256. Совпадение редакции не доказывает достоверность содержания. Байты проверяются при открытии или аудите.'},
en:{title:'Evidence lineage',sub:'From original file to knowledge, passport and 3D model',doc:'Knowledge record',source:'Original evidence',passport:'Object passport',model:'3D original',choose:'Select knowledge',choosePassport:'Related passports',noDoc:'No knowledge records in the archive',none:'No link',match:'Revision matches',stale:'Revision changed',missing:'Missing',linked:'Link stored',exact:'Exact reference',note:'Links reflect the local registry and SHA-256 fingerprints. Matching revisions does not certify contents. Bytes are checked on open or audit.'},
sv:{title:'Källornas samband',sub:'Från originalfil till kunskap, pass och 3D-modell',doc:'Kunskapspost',source:'Originalkälla',passport:'Objektpass',model:'3D-original',choose:'Välj kunskap',choosePassport:'Relaterade pass',noDoc:'Inga kunskapsposter i arkivet',none:'Ingen länk',match:'Versionen stämmer',stale:'Versionen har ändrats',missing:'Saknas',linked:'Länk sparad',exact:'Exakt referens',note:'Länkarna bygger på lokalt register och SHA-256. Samma version garanterar inte innehållets riktighet. Byte kontrolleras vid öppning eller granskning.'}};
function lineageData(){
 const docs=state.knowledge||[],regs=state.registry||[];
 if(!docs.some(d=>d.id===lineageDocId))lineageDocId=docs.find(d=>regs.some(r=>r.resolved_source_id===d.id))?.id||docs[0]?.id||'';
 const doc=docs.find(d=>d.id===lineageDocId),related=doc?regs.filter(r=>r.resolved_source_id===doc.id||r.source_id===doc.id):[];
 if(!related.some(r=>r.id===lineagePassportId))lineagePassportId=related.find(r=>r.resolved_source_id===doc?.id)?.id||related[0]?.id||'';
 const rec=related.find(r=>r.id===lineagePassportId);
 return {docs,doc,related,rec,source:knowledgeSources.find(x=>x.id===doc?.id),model:registryModels.find(x=>x.id===rec?.id)};
}
function lineageClip(v,max=23){let s=String(v??'');return s.length>max?s.slice(0,max-1)+'…':s}
function lineageNode(x,key,label,value,status,kind,action,detail){
 const icons={source:'M-16 -23H6L18 -11V24H-16Z M6 -23V-11H18 M-8 0H10 M-8 9H10',doc:'M-18 -22H18V22H-18Z M-10 -12H10 M-10 -2H10 M-10 8H5',passport:'M-20 -17L0 -26 20 -17V18L0 27 -20 18Z M-9 -6H9 M-9 4H9 M-9 14H4',model:'M0 -25L23 -13V13L0 25 -23 13V-13Z M0 -25V0L23 13 M-23 13L0 0 23 -13 M0 0V25'};
 return '<g class="lineage-node '+kind+'" data-lineage-node="'+key+'" data-lineage-state="'+kind+'" '+(action?'tabindex="0" role="button" aria-label="'+safe(label+': '+value)+'"':'aria-disabled="true"')+' transform="translate('+x+' 107)"><title>'+safe(detail||value)+'</title><rect class="lineage-frame" x="-105" y="-75" width="210" height="150" rx="8"/><path class="lineage-bracket" d="M-104 -55V-74H-84 M84 74H104V55" fill="none"/><circle class="lineage-icon-ring" cy="-23" r="36"/><g transform="translate(0 -23) scale(.8)"><path class="lineage-icon" d="'+icons[key]+'" fill="none" stroke-linejoin="round" stroke-linecap="round"/></g><text class="lineage-node-label" y="24" text-anchor="middle">'+safe(label)+'</text><text class="lineage-node-value" y="43" text-anchor="middle">'+safe(lineageClip(value))+'</text><text class="lineage-node-status" y="61" text-anchor="middle">'+safe(lineageClip(status,27))+'</text></g>';
}
function lineageUI(){
 if(!invoke)return '';
 const w=lineageWords[state.lang]||lineageWords.ru,d=lineageData(),{doc,rec,source,model}=d;
 const srcKind=source?(source.status==='available'?'linked':source.status==='stale-revision'?'stale':'missing'):'empty';
 const recKind=rec?(rec.resolved_source_id===doc?.id?'linked':'stale'):'empty';
 const modelKind=model?(model.status==='available'?'linked':model.status==='stale-revision'?'stale':'missing'):'empty';
 const status=(k,matched)=>({linked:matched,stale:w.stale,missing:w.missing,empty:w.none}[k]);
 const path=(x,k)=>'<path class="lineage-edge '+k+'" d="M'+x+' 107H'+(x+36)+'" marker-end="url(#lineage-arrow)"/>';
 const svg=doc?'<svg class="lineage-svg" viewBox="0 0 1000 214" aria-label="'+safe(w.title)+'"><defs><pattern id="lineage-grid" width="20" height="20" patternUnits="userSpaceOnUse"><path d="M20 0H0V20" fill="none" stroke="#386764" stroke-opacity=".22" stroke-width=".6"/></pattern><marker id="lineage-arrow" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="5" markerHeight="5" orient="auto-start-reverse"><path d="M0 0L10 5 0 10Z" fill="#73928c"/></marker><linearGradient id="lineage-fill" x2="0" y2="1"><stop stop-color="#1b3439"/><stop offset="1" stop-color="#0e171c"/></linearGradient></defs><rect width="1000" height="214" rx="8" fill="url(#lineage-grid)"/><path d="M8 107H992" stroke="#2d4847" stroke-width=".7" stroke-dasharray="2 7"/>'+path(228,srcKind)+path(476,recKind)+path(724,modelKind)+lineageNode(123,'source',w.source,source?.name||'—',status(srcKind,w.match),srcKind,true,source?.sha256)+lineageNode(371,'doc',w.doc,displayDoc(doc)?.title||doc.title,doc.version+' · '+(ArkLocale.translate(doc.type,state.lang)||doc.type),'current',true,doc.title)+lineageNode(619,'passport',w.passport,rec?.title||'—',status(recKind,w.exact),recKind,!!rec,rec?.title)+lineageNode(867,'model',w.model,model?.name||'—',status(modelKind,w.linked),modelKind,!!rec,model?.sha256)+'</svg>':'<p class="note">'+safe(w.noDoc)+'</p>';
 return '<section class="panel lineage-panel" id="lineage-panel"><div class="dash-section-title"><div><div class="eyebrow">ARK / LOCAL EVIDENCE NETWORK</div><h2>'+safe(w.title)+'</h2><p class="note">'+safe(w.sub)+'</p></div><div class="lineage-legend"><span class="lineage-dot linked"></span>'+safe(w.match)+'<span class="lineage-dot stale"></span>'+safe(w.stale)+'</div></div>'+(doc?'<div class="lineage-controls"><label>'+safe(w.choose)+'<select class="input" id="lineage-doc-select">'+d.docs.map(x=>'<option value="'+safe(x.id)+'" '+(x.id===doc.id?'selected':'')+'>'+safe(displayDoc(x)?.title||x.title)+'</option>').join('')+'</select></label><label>'+safe(w.choosePassport)+' · '+d.related.length+'<select class="input" id="lineage-passport-select" '+(!d.related.length?'disabled':'')+'>'+(!d.related.length?'<option>'+safe(w.none)+'</option>':d.related.map(r=>'<option value="'+safe(r.id)+'" '+(r.id===rec?.id?'selected':'')+'>'+safe(r.title)+' · '+safe(r.revision)+'</option>').join(''))+'</select></label></div>':'')+svg+'<div class="lineage-foot"><p class="note">'+safe(w.note)+'</p><p class="note" role="status" id="lineage-status"></p></div></section>';
}
function bindLineage(){
 if(state.page!=='overview'||!invoke)return;
 const ds=$('#lineage-doc-select'),ps=$('#lineage-passport-select');
 if(ds)ds.onchange=()=>{lineageDocId=ds.value;lineagePassportId='';render()};
 if(ps)ps.onchange=()=>{lineagePassportId=ps.value;render()};
 for(const n of document.querySelectorAll('[data-lineage-node][role="button"]')){
  const act=async()=>{const {doc,rec,model}=lineageData();const kind=n.dataset.lineageNode;
   try{
    if(kind==='source'||kind==='doc'){if(doc){openSource(doc.id);if(kind==='source')$('#knowledge-source-status')?.scrollIntoView({block:'center',behavior:'smooth'})}}
    else if(kind==='passport'||(kind==='model'&&model?.status!=='available')){if(rec){registrySelected=rec.id;registryEditing=false;registryQuery='';go('registry')}}
    else if(kind==='model'&&rec&&model?.status==='available'){const confirmed=await invoke('registry_open_model',{recordId:rec.id});go('atlas');atlasMode='custom';render();await loadCustomModel(confirmed.file_id)}
   }catch(e){if($('#lineage-status'))$('#lineage-status').textContent=String(e)}
  };
  n.onclick=act;n.onkeydown=e=>{if(e.key==='Enter'||e.key===' '){e.preventDefault();act()}};
 }
}
