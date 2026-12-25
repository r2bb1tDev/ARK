/* Local-first software updater UI; no network calls on load. */
const ArkReleaseUpdate = (() => {
  const T = {
    ru:{title:'Обновление ARK',desc:'Проверка GitHub запускается только по твоему действию. Архив и обмен узлов остаются автономными.',check:'Проверить обновления',install:'Скачать и установить',disabled:'Канал пока закрыт. Пользуйся текущей версией без интернета.',checking:'Проверяю доступность…',current:'Установлена актуальная версия.',available:'Доступна версия',verify:'Подпись будет проверена до запуска установщика.',running:'Загрузка и проверка подписи. ARK закроется только при начале установки.',failed:'Обновление не выполнено. Можно продолжать работу или повторить проверку.',confirm:'Установить новую версию? Сначала сохрани текущие изменения.'},
    en:{title:'ARK software update',desc:'GitHub is contacted only when you choose to check. Your archive and node exchange remain autonomous.',check:'Check for updates',install:'Download and install',disabled:'The release channel is not enabled. Your current version works offline.',checking:'Checking availability…',current:'Your version is current.',available:'Version available',verify:'The signature is checked before the installer starts.',running:'Downloading and verifying the signature. ARK closes only as installation begins.',failed:'Update not completed. Continue working or check again.',confirm:'Install the new version? Save your current work first.'},
    sv:{title:'ARK-programuppdatering',desc:'GitHub kontaktas endast när du väljer att söka. Arkivet och nodutbytet fungerar oberoende.',check:'Sök efter uppdateringar',install:'Hämta och installera',disabled:'Versionskanalen är inte aktiverad. Din nuvarande version fungerar offline.',checking:'Kontrollerar tillgänglighet…',current:'Din version är aktuell.',available:'Tillgänglig version',verify:'Signaturen kontrolleras innan installationsprogrammet startas.',running:'Hämtar och verifierar signaturen. ARK stängs först när installationen börjar.',failed:'Uppdateringen slutfördes inte. Fortsätt arbeta eller sök igen.',confirm:'Installera den nya versionen? Spara ditt pågående arbete först.'}
  };
  const labels = lang => T[lang] || T.en;
  function render(lang) {
    const t=labels(lang);
    return '<section class="panel" id="ark-release-update"><h3>'+t.title+'</h3><p>'+t.desc+'</p><button class="secondary" id="ark-update-check" disabled>'+t.check+'</button> <button class="primary" id="ark-update-install" hidden>'+t.install+'</button><p class="note" role="status" id="ark-update-status"></p></section>';
  }
  async function bind(invoke,lang) {
    const box=document.getElementById('ark-release-update'); if(!box||!invoke)return;
    const t=labels(lang), check=box.querySelector('#ark-update-check'), install=box.querySelector('#ark-update-install'), status=box.querySelector('#ark-update-status'); let version=null;
    try {const info=await invoke('release_update_status');if(!info.enabled){status.textContent=t.disabled;return}check.disabled=false;} catch {status.textContent=t.disabled;return;}
    check.onclick=async()=>{check.disabled=true;install.hidden=true;version=null;status.textContent=t.checking;
      try{const r=await invoke('release_update_check');if(r.status==='available'){version=r.version;status.textContent=t.available+' '+version+'. '+t.verify;install.hidden=false;}else status.textContent=r.status==='current'?t.current:t.disabled;}catch{status.textContent=t.failed;}finally{check.disabled=false;}};
    install.onclick=async()=>{if(!version||!window.confirm(t.confirm))return; const selected=version;version=null;install.hidden=true;check.disabled=true;status.textContent=t.running;
      try{await invoke('release_update_install',{version:selected,confirmed:true});}catch{status.textContent=t.failed;check.disabled=false;}};
  }
  return {render,bind};
})();
