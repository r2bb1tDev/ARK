'use strict';
let globalSearchEpoch=0,globalSearchTimer=0,globalSearchRows=[],globalSearchReturn=null,globalSearchBound=false;
const globalWords={
ru:{search:'Найти в ARK',title:'Поиск по локальной памяти',placeholder:'Знание, модель, паспорт, файл или SHA-256',prompt:'Введите запрос для поиска во всём локальном архиве.',doc:'Знания',reg:'Паспорта',file:'Оригиналы',model:'3D-модель',none:'Совпадений нет',count:'Совпадений',limited:'Показаны первые 12 в каждой категории',close:'Закрыть',error:'Полнотекстовый поиск недоступен. Показаны локальные совпадения.'},
en:{search:'Search ARK',title:'Search local memory',placeholder:'Knowledge, model, passport, file or SHA-256',prompt:'Enter a query to search your local archive.',doc:'Knowledge',reg:'Passports',file:'Originals',model:'3D model',none:'No results',count:'Matches',limited:'First 12 results per category',close:'Close',error:'Full-text search unavailable. Showing local matches.'},
sv:{search:'Sök i ARK',title:'Sök i lokalt minne',placeholder:'Kunskap, modell, pass, fil eller SHA-256',prompt:'Skriv en sökning för hela det lokala arkivet.',doc:'Kunskap',reg:'Pass',file:'Original',model:'3D-modell',none:'Inga träffar',count:'Träffar',limited:'De första 12 träffarna per kategori',close:'Stäng',error:'Fulltextsökning ej tillgänglig. Visar lokala träffar.'}};
function globalMatches(fields,query){const s=fields.map(v=>String(v??'')).join(' ').toLocaleLowerCase();return query.split(/\s+/).every(w=>s.includes(w))}
function globalSearchRender(query,ids=[],error=false,nativeDone=false){
 const dialog=$('#global-search-dialog');if(!dialog?.open)return;
 const w=globalWords[state.lang]||globalWords.ru,term=query.trim().toLocaleLowerCase(),out=$('#global-search-results');globalSearchRows=[];
 out.dataset.native=error?'failed':nativeDone?'complete':'local';if(!term){out.innerHTML='<p class="note">'+safe(w.prompt)+'</p>';return}
 const nativeIds=new Set(ids),docs=(state.knowledge||[]).filter(d=>nativeIds.has(d.id)||matchesDocView(d,term)).map(d=>({kind:'doc',id:d.id,title:displayDoc(d)?.title||d.title,detail:d.version+' · '+d.source}));
 const registry=(state.registry||[]).filter(r=>globalMatches([r.id,r.title,r.model,r.revision,r.serial,r.location,...(r.components||[]).flatMap(c=>[c.code,c.name,c.revision])],term)).map(r=>({kind:'reg',id:r.id,title:r.title,detail:r.model+' · '+r.revision}));
 const originals=(state.files||[]).filter(f=>globalMatches([f.id,f.name,f.hash],term)).map(f=>({kind:String(f.name).toLowerCase().endsWith('.glb')?'model':'file',id:f.id,title:f.name,detail:String(f.hash).slice(0,20)+' · '+size(f.size)}));
 let html='<div class="global-result-count">'+safe(w.count)+' · '+(docs.length+registry.length+originals.length)+'</div>';
 for(const [title,rows] of [[w.doc,docs],[w.reg,registry],[w.file,originals]]){if(!rows.length)continue;html+='<h3>'+safe(title)+' · '+rows.length+'</h3>';for(const r of rows.slice(0,12)){const index=globalSearchRows.push(r)-1;html+='<button class="global-result" data-global-result="'+index+'" data-global-kind="'+r.kind+'" type="button"><span class="global-result-icon">'+({doc:'▤',reg:'◇',file:'▣',model:'⬡'}[r.kind])+'</span><span class="global-result-label"><strong>'+safe(r.title)+'</strong><small>'+safe(r.detail)+'</small></span><span class="tag">'+safe(w[r.kind])+'</span></button>'}}
 if(!globalSearchRows.length)html+='<p class="note">'+safe(w.none)+'</p>';
 if([docs,registry,originals].some(x=>x.length>12))html+='<p class="note">'+safe(w.limited)+'</p>';
 if(error)html+='<p class="note">'+safe(w.error)+'</p>';
 out.innerHTML=html;for(const b of out.querySelectorAll('[data-global-result]'))b.onclick=()=>globalSearchNavigate(globalSearchRows[Number(b.dataset.globalResult)]);
}
async function globalSearchNavigate(row){
 if(!row)return;
 const d=$('#global-search-dialog');d.close();
 if(row.kind==='doc'){if(state.knowledge.some(x=>x.id===row.id))openSource(row.id)}
 else if(row.kind==='reg'){if(state.registry.some(x=>x.id===row.id)){registrySelected=row.id;registryEditing=false;registryQuery='';go('registry')}}
 else if(row.kind==='model'){if(state.files.some(x=>x.id===row.id)){go('atlas');atlasMode='custom';render();await loadCustomModel(row.id)}}
 else if(row.kind==='file'){if(state.files.some(x=>x.id===row.id)){auditChoice=String(row.id);go('vault');$('#audit-file')?.scrollIntoView({block:'center',behavior:'smooth'})}}
}
function openGlobalSearch(){
 if(!invoke)return;const d=$('#global-search-dialog');if(!d||d.open)return;++globalSearchEpoch;clearTimeout(globalSearchTimer);const w=globalWords[state.lang]||globalWords.ru;globalSearchReturn=document.activeElement;
 d.innerHTML='<div class="global-search-head"><div><div class="eyebrow">ARK / LOCAL RETRIEVAL</div><h2 id="global-search-title">'+safe(w.title)+'</h2></div><button id="global-search-close" class="secondary" type="button" aria-label="'+safe(w.close)+'">×</button></div><input id="global-search-input" type="search" class="input" maxlength="160" placeholder="'+safe(w.placeholder)+'" aria-label="'+safe(w.placeholder)+'"><div id="global-search-results" role="region" aria-live="polite"></div>';
 d.showModal();globalSearchRender('');const input=$('#global-search-input');input.focus();$('#global-search-close').onclick=()=>d.close();
 input.oninput=()=>{clearTimeout(globalSearchTimer);const q=input.value,epoch=++globalSearchEpoch;globalSearchRender(q);if(!q.trim())return;globalSearchTimer=setTimeout(async()=>{try{const ids=await invoke('knowledge_search',{query:q});if(epoch===globalSearchEpoch&&d.open&&input.value===q)globalSearchRender(q,ids,false,true)}catch(e){if(epoch===globalSearchEpoch&&d.open)globalSearchRender(q,[],true)}},180)};
 input.onkeydown=e=>{if(e.key==='ArrowDown'){e.preventDefault();$('#global-search-results [data-global-result]')?.focus()}else if(e.key==='Enter'&&globalSearchRows.length===1){e.preventDefault();globalSearchNavigate(globalSearchRows[0])}};
}
function bindGlobalSearch(){
 const b=$('#global-search-open'),d=$('#global-search-dialog');if(!b||!d)return;if(!invoke){b.hidden=true;return;}
 const w=globalWords[state.lang]||globalWords.ru;b.innerHTML='<span class="global-search-symbol">⌕</span><span>'+safe(w.search)+'</span><kbd>Ctrl K</kbd>';b.onclick=openGlobalSearch;
 if(globalSearchBound)return;globalSearchBound=true;
 document.addEventListener('keydown',e=>{if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==='k'){e.preventDefault();openGlobalSearch()}});
 d.addEventListener('close',()=>{if(d.open)return;++globalSearchEpoch;clearTimeout(globalSearchTimer);globalSearchRows=[];if(globalSearchReturn?.isConnected)globalSearchReturn.focus()});
}
