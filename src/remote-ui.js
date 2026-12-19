import {invoke} from '@tauri-apps/api/core';
import {open as pickFile,save as pickDestination} from '@tauri-apps/plugin-dialog';
const el=(name,cls,txt)=>{const e=document.createElement(name);if(cls)e.className=cls;if(txt!==undefined)e.textContent=txt;return e};
const fmt=v=>v==null?'—':v<1024?v+' o':v<1048576?(v/1024).toFixed(1)+' Kio':(v/1048576).toFixed(1)+' Mio';
const join=(p,n)=>p==='/'?'/'+n:p.replace(/\/$/,'')+'/'+n;
const parent=p=>p==='/'?'/':p.slice(0,p.lastIndexOf('/'))||'/';
function button(label,fn,cls='secondary-btn'){const b=el('button',cls,label);b.type='button';b.onclick=fn;return b;}
function modal(title,sub){const d=el('dialog','remote-dialog');const head=el('div','dialog-head');const body=el('div');body.append(el('h2','',title),el('p','',sub));head.append(body,button('×',()=>d.close(),'icon-btn'));d.append(head);document.body.append(d);return d;}
function sessionFor(tab){if(!tab||tab.mode!=='ssh'||tab.state!=='running'||!tab.runId)throw new Error('Ouvrez une session SSH et authentifiez-vous d’abord.');return tab.runId;}
export function mountRemoteTools({activeTab,allTabs,notify,isDesktop}){
  let current=null,serial=0,working=false,entries=[],edit=null,dirty=false;
  const file=modal('Explorateur SFTP','Transferts via la session SSH active');
  file.innerHTML+=`<div class="remote-toolbar"><button id="sftp-up" class="secondary-btn">↑ Parent</button><input id="sftp-path" aria-label="Chemin distant" placeholder="/etc"><button id="sftp-go" class="secondary-btn">Aller</button><button id="sftp-refresh" class="secondary-btn">Actualiser</button></div><div class="remote-toolbar"><button id="sftp-upload" class="primary-btn">Envoyer un fichier</button><button id="sftp-mkdir" class="secondary-btn">Nouveau dossier</button><input id="sftp-filter" aria-label="Filtrer" placeholder="Filtrer les fichiers…"><span id="sftp-status"></span></div><div id="sftp-table" class="remote-scroll"><table class="file-table"><thead><tr><th>Nom</th><th>Taille</th><th>Droits</th><th>Actions</th></tr></thead><tbody id="sftp-rows"></tbody></table></div><div id="sftp-error" class="form-error remote-message" role="alert"></div><section id="remote-editor" hidden><div class="editor-toolbar"><strong id="editor-name"></strong><span id="editor-lines"></span><button id="editor-discard" class="secondary-btn">Fermer</button><button id="editor-save" class="primary-btn">Sauvegarder</button></div><div class="editor-hint">Sauvegarde de l'ancien contenu et contrôle des modifications distantes. Fichiers UTF-8, max. 1 Mio.</div><textarea id="editor-content" spellcheck="false" aria-label="Contenu du fichier"></textarea><p id="editor-result" class="remote-message"></p></section>`;
  // innerHTML append recreates the initial close button, restore its handler.
  file.querySelector('.dialog-head button').onclick=()=>closeFile();
  const f=s=>file.querySelector(s);
  function closeFile(){if(working){notify('Une opération SFTP est en cours.');return;}if(dirty&&!confirm('Fermer sans sauvegarder les modifications ?'))return;file.close();}
  function resetEditor(){edit=null;dirty=false;f('#remote-editor').hidden=true;f('#editor-content').value='';f('#editor-result').textContent='';}
  file.addEventListener('cancel',e=>{e.preventDefault();closeFile()});
  file.addEventListener('close',()=>{serial++;resetEditor();current=null});
  async function op(fn,quiet=false){
    if(working)return;working=true;f('#sftp-error').textContent='';f('#sftp-status').textContent='En cours…';
    try{await fn();if(!quiet)f('#sftp-status').textContent='Prêt';}catch(e){f('#sftp-error').textContent=String(e);f('#sftp-status').textContent='Échec';}finally{working=false;}
  }
  function args(){if(!current)throw Error('Session fermée');return {sessionId:current.id};}
  async function refresh(path){
    const value=await invoke('sftp_list',{...args(),path});
    if(!current)return;current.path=value.path;entries=value.entries;f('#sftp-path').value=value.path;renderRows();
    f('#sftp-status').textContent=entries.length+' entrées'+(value.omitted?' · '+value.omitted+' noms non pris en charge':'');
  }
  function renderRows(){const body=f('#sftp-rows');body.replaceChildren();let q=f('#sftp-filter').value.toLowerCase();for(const e of entries.filter(e=>e.name.toLowerCase().includes(q))){
    const row=el('tr');const name=el('td');const sym={directory:'▰',file:'▤',symlink:'↗',other:'·'}[e.kind];
    const label=button(sym+' '+e.name,()=>{if(e.kind==='directory'||e.kind==='symlink')op(()=>refresh(e.path),true);else if(e.kind==='file')openEditor(e);},'file-name');name.append(label);
    row.append(name,el('td','file-size',e.kind==='directory'?'—':fmt(e.size)),el('td','file-perms',e.permissions??'—'));const actions=el('td','file-actions');
    if(e.kind==='file'){actions.append(button('Éditer',()=>openEditor(e),'small-btn'),button('Télécharger',()=>op(async()=>{
      const dest=await pickDestination({defaultPath:e.name,title:'Télécharger '+e.name});if(!dest)return;
      const n=await invoke('sftp_download',{...args(),remotePath:e.path,localPath:dest});notify(fmt(n)+' téléchargés.');}),'small-btn'));}
    row.append(actions);body.append(row);
  }}
  f('#sftp-up').onclick=()=>op(()=>refresh(parent(current?.path||'/')),true);
  f('#sftp-go').onclick=()=>op(()=>refresh(f('#sftp-path').value.trim()||'.'),true);
  f('#sftp-path').onkeydown=e=>{if(e.key==='Enter'){e.preventDefault();f('#sftp-go').click()}};
  f('#sftp-refresh').onclick=()=>op(()=>refresh(current.path),true);f('#sftp-filter').oninput=renderRows;
  f('#sftp-upload').onclick=()=>op(async()=>{const path=await pickFile({multiple:false,directory:false,title:'Sélectionner un fichier'});if(typeof path!=='string')return;const name=path.split('/').at(-1);const target=join(current.path,name);const n=await invoke('sftp_upload',{...args(),remotePath:target,localPath:path});notify(fmt(n)+' envoyés.');await refresh(current.path)},true);
  f('#sftp-mkdir').onclick=()=>op(async()=>{const name=prompt('Nom du nouveau dossier');if(!name)return;if(/[\/\x00-\x1f]/.test(name)||['.','..'].includes(name))throw Error('Nom de dossier invalide');await invoke('sftp_mkdir',{...args(),path:join(current.path,name)});await refresh(current.path)},true);
  function openEditor(e){if(dirty&&!confirm('Abandonner les modifications précédentes ?'))return;op(async()=>{const doc=await invoke('sftp_read_text',{...args(),path:e.path});edit={path:e.path,revision:doc.revision};dirty=false;f('#remote-editor').hidden=false;f('#editor-name').textContent=e.path;f('#editor-content').value=doc.text;f('#editor-result').textContent='';lineCount();f('#editor-content').focus();});}
  function lineCount(){f('#editor-lines').textContent=f('#editor-content').value.split('\n').length+' lignes'+(dirty?' · Modifié':'')}
  f('#editor-content').oninput=()=>{dirty=true;lineCount();};
  f('#editor-content').onkeydown=e=>{if(e.ctrlKey&&e.key==='s'){e.preventDefault();f('#editor-save').click()}if(e.key==='Tab'){e.preventDefault();const t=e.target;t.setRangeText('  ',t.selectionStart,t.selectionEnd,'end');dirty=true;lineCount()}};
  f('#editor-discard').onclick=()=>{if(!dirty||confirm('Fermer sans enregistrer ?'))resetEditor()};
  f('#editor-save').onclick=()=>{if(!edit||!dirty)return;op(async()=>{const saved=await invoke('sftp_save_text',{...args(),path:edit.path,revision:edit.revision,text:f('#editor-content').value});edit.revision=saved.revision;dirty=false;lineCount();f('#editor-result').textContent='Enregistré. Sauvegarde : '+saved.backup;notify('Fichier distant enregistré.')})};
  async function openFiles(){try{if(!isDesktop)throw Error('L’explorateur SFTP nécessite OrigamiShell desktop.');const tab=activeTab();const id=sessionFor(tab);current={id,path:'.'};entries=[];f('#sftp-filter').value='';f('#sftp-rows').replaceChildren();resetEditor();file.querySelector('.dialog-head p').textContent=tab.label+' · '+tab.host.address;file.showModal();await op(()=>refresh('.'),true);}catch(e){notify(String(e),true);}}
  const multi=modal('Exécution multiserveur','Canaux indépendants sur les sessions SSH déjà ouvertes');
  const multiBody=el('div','fields');multi.append(multiBody);
  const targetList=el('div','target-list'),cmd=el('textarea','multi-command'),results=el('div','multi-results');
  cmd.placeholder='Ex. systemctl status nginx --no-pager';cmd.rows=3;cmd.setAttribute('aria-label','Commande distante');
  const execute=button('Exécuter sur les serveurs sélectionnés',runMulti,'primary-btn');
  multiBody.append(el('strong','','Sessions SSH'),targetList,el('strong','','Commande'),cmd,execute,results);
  let runningMulti=false;
  function openMulti(){if(!isDesktop){notify('Le mode multiserveur nécessite OrigamiShell desktop.',true);return;}targetList.replaceChildren();results.replaceChildren();cmd.value='';
    const tabs=allTabs().filter(t=>t.mode==='ssh'&&t.state==='running'&&t.runId);
    for(const tab of tabs){const label=el('label','target-row'),cb=el('input');cb.type='checkbox';cb.value=tab.runId;cb.dataset.label=tab.label+' ('+tab.host.address+')';label.append(cb,el('span','',cb.dataset.label));if(tab.host.environment==='production')label.append(el('span','env-label','PRODUCTION'));targetList.append(label);}
    if(!tabs.length)targetList.append(el('p','empty-list','Aucune session SSH ouverte.'));
    multi.showModal();
  }
  async function runMulti(){if(runningMulti)return;const chosen=[...targetList.querySelectorAll('input:checked')];const command=cmd.value.trim();if(!chosen.length||!command){notify('Sélectionnez des cibles et saisissez une commande.',true);return;}
    if(!confirm('EXÉCUTER sur '+chosen.length+' session(s) :\n'+chosen.map(c=>c.dataset.label).join('\n')+'\n\n'+command+'\n\nLes commandes exécutées ne sont pas annulables par la fermeture du dialogue.'))return;
    runningMulti=true;execute.disabled=true;results.replaceChildren();
    for(let i=0;i<chosen.length;i+=4){await Promise.all(chosen.slice(i,i+4).map(async target=>{const box=el('div','remote-result');const title=el('strong','',target.dataset.label+' · en cours');const output=el('pre','');box.append(title,output);results.append(box);try{const r=await invoke('remote_exec',{sessionId:target.value,command});title.textContent=target.dataset.label+' · code '+(r.code??'?');title.className=r.code===0?'remote-ok':'remote-fail';output.textContent=r.stdout+(r.stderr?'\n[stderr]\n'+r.stderr:'');}catch(e){title.className='remote-fail';title.textContent=target.dataset.label+' · échec';output.textContent=String(e);}}));}
    runningMulti=false;execute.disabled=false;
  }
  multi.addEventListener('cancel',e=>{if(runningMulti){e.preventDefault();notify('Attendez la fin des commandes.')}});
  multi.querySelector('.dialog-head button').onclick=()=>{if(!runningMulti)multi.close();else notify('Attendez la fin des commandes.')};
  const monitor=modal('Supervision rapide','Mesures Linux via la session SSH active');
  const monitorBody=el('div','fields'),metrics=el('div','metric-grid'),info=el('p','remote-message');
  const refreshMonitor=button('Actualiser',loadMonitor,'primary-btn');monitorBody.append(metrics,refreshMonitor,info);monitor.append(monitorBody);
  let monitored=null,monitorBusy=false;
  async function loadMonitor(){if(!monitored||monitorBusy)return;monitorBusy=true;refreshMonitor.disabled=true;info.textContent='Mesure en cours…';try{const r=await invoke('remote_monitor',{sessionId:monitored.id});if(r.code!==0)throw Error(r.stderr||'Collecte impossible');const m=parseMonitor(r.stdout);metrics.replaceChildren();for(const item of m){const box=el('div','metric-card');box.append(el('small','',item.label),el('strong','',item.value));if(item.percent!==undefined){const bar=el('div','metric-track'),fill=el('span','');fill.style.width=Math.max(0,Math.min(100,item.percent))+'%';if(item.percent>=90)fill.className='critical';else if(item.percent>=80)fill.className='warning';bar.append(fill);box.append(bar)}metrics.append(box)}info.textContent='Mesuré à '+new Date().toLocaleTimeString();}catch(e){info.textContent=String(e);}finally{monitorBusy=false;refreshMonitor.disabled=false}}
  async function openMonitor(){try{if(!isDesktop)throw Error('La supervision nécessite OrigamiShell desktop.');const tab=activeTab();monitored={id:sessionFor(tab),label:tab.label};monitor.querySelector('.dialog-head p').textContent=tab.label+' · '+tab.host.address;metrics.replaceChildren();monitor.showModal();await loadMonitor()}catch(e){notify(String(e),true)}}
  return {openFiles,openMulti,openMonitor};
}
export function parseMonitor(text){
  const rows=new Map(text.split('\n').map(l=>{const [key,...v]=l.trim().split(/\s+/);return [key,v.map(Number)]}));const out=[];
  const a=rows.get('CPU1'),b=rows.get('CPU2');
  if(a?.length===8&&b?.length===8){const totals=b.map((v,i)=>v-a[i]);const sum=totals.reduce((x,y)=>x+y,0);if(sum>0){const pct=100*(sum-totals[3]-totals[4])/sum;if(pct>=0&&pct<=100)out.push({label:'CPU',value:pct.toFixed(1)+' %',percent:pct})}}
  const mem=rows.get('MEM');if(mem?.length===2&&mem[0]>0&&mem[1]>=0&&mem[1]<=mem[0]){const pct=100*(mem[0]-mem[1])/mem[0];out.push({label:'RAM',value:pct.toFixed(1)+' %',percent:pct});}
  const disk=rows.get('DISK');if(disk?.length===2&&disk[0]>0&&disk[1]>=0){const pct=100*disk[1]/disk[0];out.push({label:'Disque /',value:pct.toFixed(1)+' %',percent:pct});}
  const load=rows.get('LOAD');if(load?.length===3&&load.every(Number.isFinite))out.push({label:'Charge 1 / 5 / 15 min',value:load.map(n=>n.toFixed(2)).join(' / ')});
  const u=rows.get('UPTIME')?.[0];if(Number.isFinite(u)&&u>=0)out.push({label:'Uptime',value:Math.floor(u/86400)+' j '+Math.floor(u%86400/3600)+' h '+Math.floor(u%3600/60)+' min'});
  if(!out.length)throw Error('Aucune mesure Linux exploitable.');return out;
}
