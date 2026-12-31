'use strict';
const modes = KubaUI.mountControls({native:true});
const t = KubaUI.localize(window.KubaNative?.language?.() || navigator.language);
const el=id=>document.getElementById(id);
const state={connected:false,controlsReady:false,bluetoothEnabled:true,battery:null,mode:null,gains:{anc:null,trans:null}};
const labels={normal:t.normal,anc:t.anc,transparencia:t.trans};
let staged={};let busy=false;
const rows=[...document.querySelectorAll('.gain-row')];
const controls=[...document.querySelectorAll('[data-mode],.gain-row input,.step,[data-limit],#reset,[aria-labelledby=diagnostico] [data-command]')];
const hardware=new Set(['ganhos','info','exportar-anc']);
const mediaVolume=el('media-volume');
mediaVolume.oninput=()=>{el('volume-level').textContent=mediaVolume.value+'%';};
mediaVolume.onchange=()=>dispatch('volume-set',mediaVolume.valueAsNumber);
window.kubaMedia=media=>{
 el('media-status').textContent=media.playing?t.playing:t.idle;
 const label=media.playing===true?t.pause:media.playing===false?t.play:t.toggle;
 el('media-play').setAttribute('aria-label',label);
 el('media-play').title=label;
 el('play-icon').className='transport-icon '+(media.playing===true?'pause':'play');
 if(Number.isFinite(media.volume)){
   mediaVolume.value=media.volume;
   mediaVolume.oninput();
   mediaVolume.disabled=Boolean(media.fixed);
 }
};
window.kubaDeviceDetails=value=>{
 const result=el('device-result');
 result.textContent=value||'';
 result.hidden=!value;
};
const remember=el('remember-settings');
window.kubaRemember=checked=>{remember.checked=checked;};
remember.onchange=()=>dispatch('cache-settings',remember.checked);
const hero=el('hero');
function updateConnectionArt(){
 const phase = !state.connected ? 'closed' : state.controlsReady ? 'connected' : busy ? 'reading' : 'open';
 KubaUI.showProduct(hero, 'assets/', phase, t);
}
function refresh(){
 window.showGainBank?.();
 remember.disabled=busy;
 el('restore-all').disabled=busy||!state.controlsReady;
 el('connect').textContent=state.connected?(state.controlsReady?t.connected:busy?t.reading:t.sync):t.connect;
 el('connect').disabled=busy;
 el('connect').title=state.connected&&state.controlsReady?t.disconnect:'';
 el('top-status').textContent=!state.bluetoothEnabled?t.btOff:!state.connected?t.deviceOffline:
   state.controlsReady?t.online:busy?t.loading:t.audioOnly;
 el('top-dot').style.background=state.connected?'var(--success)':'#be7869';
 updateConnectionArt();
 el('battery').textContent=state.battery==null?'—':state.battery+'%';
 el('mode').textContent=state.connected?(labels[state.mode]||t.unknownMode):t.notConnected;
 KubaUI.selectMode(modes,state.mode);
 for(const control of controls){
   control.disabled=busy||(!state.controlsReady&&(control.matches('[data-mode],.gain-row input,.step,[data-limit],#reset')||hardware.has(control.dataset.command)));

 }
 for(const row of rows){const input=row.querySelector('input');const value=staged[row.dataset.kind]??state.gains[row.dataset.kind];
   if(document.activeElement!==input||input.readOnly)input.value=value==null?'':Number(value).toLocaleString(document.documentElement.lang,{minimumFractionDigits:2,maximumFractionDigits:5});
 }
 el('apply').disabled=busy||!state.controlsReady||Object.keys(staged).length===0;
}
function message(value){el('message').textContent=value;}
function stage(row,value){
 const kind=row.dataset.kind;
 if(!Number.isFinite(value)||value< -30||value>(kind==='anc'?3:0)){message(t.gain);refresh();return;}
 staged[kind]=Math.round(value*1e5)/1e5;message(t.staged);refresh();
}
function dispatch(action,value){window.KubaNative.send(JSON.stringify({action,value}));}
window.kubaUpdate=update=>{
 if(update.connected===false){staged={};window.kubaDeviceDetails('');window.kubaFilters?.(null);}
 if(update.clearDraft)staged={};
 if(update.message!==undefined)message(update.message);
 if(update.busy!==undefined)busy=update.busy;
 Object.assign(state,update);
 refresh();
};
el('connect').onclick=()=>dispatch(state.connected&&state.controlsReady?'disconnect':'connect');
el('apply').onclick=()=>{if(window.keepGains())dispatch('apply',{...staged});};
el('reset').onclick=()=>{if(window.keepGains())dispatch('reset');};
el('restore-all').onclick=()=>{if(window.keepGains())dispatch('restore');};
for(const button of document.querySelectorAll('[data-command]'))button.onclick=()=>dispatch(button.dataset.command);
for(const button of modes)button.onclick=()=>dispatch('mode',button.dataset.mode);
for(const row of rows){
 const input=row.querySelector('input');const kind=row.dataset.kind;
 input.onclick=()=>{input.readOnly=false;input.select();};
 input.onkeydown=e=>{if(e.key==='Enter')input.blur();if(e.key==='Escape'){input.readOnly=true;refresh();input.blur();}};
 input.onblur=()=>{if(!input.readOnly){input.readOnly=true;if(input.value.trim())stage(row,Number(input.value.replace(',','.')));else refresh();}};
 for(const button of row.querySelectorAll('[data-limit]'))button.onclick=()=>stage(row,Number(button.dataset.limit));
 for(const button of row.querySelectorAll('.step'))button.onclick=()=>{
    const current=staged[kind]??state.gains[kind];
    if(current==null){message(t.readFirst);return;}
    stage(row,KubaUI.stepGain(kind,current,Number(button.dataset.step)));
 };
}
refresh();
