'use strict';
let knowledgeSources=[];
async function loadKnowledgeSources(){if(invoke)knowledgeSources=await invoke('knowledge_source_links')}
const sourceWords={
ru:['Первоисточник','Связанный оригинал доступен','Редакция записи изменилась','Оригинал отсутствует','Запись отсутствует','Оригинал ещё не привязан','Выберите файл хранилища','Выбрать файл','Привязать оригинал','Сохранить проверенную копию','Отвязать','Локальная ссылка. Проверка байтов не подтверждает содержание. Привязка не передаётся в обычных пакетах.','Сначала импортируйте оригинал в хранилище.'],
en:['Original evidence','Linked original available','Document revision changed','Original missing','Document missing','No original linked','Select an archived file','Select file','Link original','Save verified copy','Unlink','Local link. Byte verification does not validate the contents. Link is not included in ordinary transfer packages.','Import the original in Vault first.'],
sv:['Originalkälla','Länkat original tillgängligt','Dokumentversionen har ändrats','Original saknas','Dokument saknas','Inget original länkat','Välj arkiverad fil','Välj fil','Länka original','Spara verifierad kopia','Ta bort länk','Lokal länk. Bytekontroll verifierar inte innehållets riktighet. Länken ingår inte i vanliga överföringspaket.','Importera originalet i valvet först.']};
function knowledgeSourcePanel(doc){
const w=sourceWords[state.lang]||sourceWords.ru,l=knowledgeSources.find(x=>x.id===doc.id);
const status=l?({available:w[1],'stale-revision':w[2],'missing-original':w[3],'missing-document':w[4]}[l.status]||w[3]):w[5];
return '<section class="panel registry-model-panel"><div class="eyebrow">ARK / SOURCE EVIDENCE</div><h3>'+safe(w[0])+'</h3><span class="tag '+(l&&l.status!=='available'?'warn':'')+'">'+safe(status)+'</span>'+(l?'<div class="review-hash"><span class="review-original">'+safe(l.name)+'</span><code>'+safe(l.sha256)+'</code></div><div class="registry-link-controls"><button id="knowledge-source-restore" class="primary" '+(l.status==='available'?'':'disabled')+'>'+safe(w[9])+'</button><button id="knowledge-source-unlink" class="secondary">'+safe(w[10])+'</button></div>':'')+(state.files.length?'<label>'+safe(w[6])+'<select id="knowledge-source-select" class="input"><option value="">'+safe(w[7])+'</option>'+state.files.map(f=>'<option value="'+safe(f.id)+'">'+safe(f.name)+' · '+safe(f.hash.slice(0,12))+'</option>').join('')+'</select></label><button id="knowledge-source-link" class="secondary" disabled>'+safe(w[8])+'</button>':'<p class="note">'+safe(w[12])+'</p>')+'<p class="note">'+safe(w[11])+'</p><p id="knowledge-source-status" role="status" class="note"></p></section>';
}
function bindKnowledgeSources(){
const doc=state.knowledge.find(x=>x.id===state.selectedDoc),l=knowledgeSources.find(x=>x.id===state.selectedDoc),s=$('#knowledge-source-select');
if(!invoke||!doc)return;
if(s)s.onchange=()=>{$('#knowledge-source-link').disabled=!s.value};
const run=(id,f)=>{const b=$(id);if(b)b.onclick=async()=>{b.disabled=true;try{await f()}catch(e){if($('#knowledge-source-status'))$('#knowledge-source-status').textContent=String(e)}finally{if($(id)===b)b.disabled=false}}};
run('#knowledge-source-link',async()=>{const f=state.files.find(f=>String(f.id)===s.value);if(!f)return;knowledgeSources=await invoke('knowledge_link_source',{expected:doc,fileId:f.id,expectedSha:f.hash});await refresh()});
run('#knowledge-source-unlink',async()=>{if(!l)return;knowledgeSources=await invoke('knowledge_unlink_source',{id:l.id,expectedSha:l.sha256,expectedDocHash:l.doc_hash});await refresh()});
run('#knowledge-source-restore',async()=>{if(l)await invoke('knowledge_restore_source',{expected:l})});
}