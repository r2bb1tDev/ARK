'use strict';
const state={lang:'en'},$=s=>document.querySelector(s);
let holoPlan=null,holoProfile=null;
const safe=s=>String(s).replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));