import {invoke,Channel} from '@tauri-apps/api/core';
import {open as pickFile,save as pickSave} from '@tauri-apps/plugin-dialog';
import {createScpWorkspace,beginScpBrowse,scpBrowseIsCurrent,completeScpBrowse,assertScpSession,scpSelectionJobs,scpUploadJobs,parseScpListing} from './scp-workspace.js';
const el=(name,cls,txt)=>{const e=document.createElement(name);if(cls)e.className=cls;if(txt!==undefined)e.textContent=txt;return e};
const fmt=v=>{if(v==null)return '—';const units=['o','Kio','Mio','Gio','Tio'];let i=0;while(v>=1024&&i<units.length-1){v/=1024;i++;}return (i?v.toFixed(1):Math.round(v))+' '+units[i]};
const join=(p,n)=>p==='/'?'/'+n:p.replace(/\/$/,'')+'/'+n;
const isAbsolute=(side,p)=>p.startsWith('/')||(side==='local'&&/^[A-Za-z]:[\\/]/.test(p));
const parent=p=>p==='/'||/^[A-Za-z]:\/$/.test(p)||/^\/\/[^/]+\/[^/]+\/?$/.test(p)?p:(p.slice(0,p.lastIndexOf('/')).replace(/^([A-Za-z]:)$/,'$1/')||'/');
function button(label,fn,cls='secondary-btn'){const b=el('button',cls,label);b.type='button';b.onclick=fn;return b;}
function modal(title,sub){const d=el('dialog','remote-dialog');const head=el('div','dialog-head');const body=el('div');body.append(el('h2','',title),el('p','',sub));head.append(body,button('×',()=>d.close(),'icon-btn'));d.append(head);document.body.append(d);return d;}
function sessionFor(tab){if(!tab||tab.mode!=='ssh'||tab.state!=='running'||!tab.runId)throw new Error('Ouvrez une session SSH et authentifiez-vous d’abord.');return tab.runId;}
export function mountRemoteTools({activeTab,allTabs,notify,isDesktop}){
  let current=null,working=false,drag=null,activeTransfer=null,stopQueue=false;
  const panes={local:{path:'~',entries:[],selected:new Set()},remote:{path:'.',entries:[],selected:new Set()}};
  const file=modal('Gestionnaire de fichiers','Transferts SFTP via la session SSH active');
  file.classList.add('transfer-dialog');
  function paneMarkup(side,title,sub){
    return `<section class="transfer-pane" data-side="${side}">
      <div class="pane-heading"><div><strong>${title}</strong><small>${sub}</small></div><span class="pane-count"></span></div>
      <div class="pane-nav"><button data-act="up" title="Dossier parent" aria-label="Dossier parent ${title}">↑</button><input data-act="path" aria-label="Chemin ${title}"><button data-act="go">Aller</button><button data-act="refresh" title="Actualiser" aria-label="Actualiser ${title}">↻</button></div>
      <div class="pane-tools"><button data-act="mkdir" class="secondary-btn">+ Dossier</button>${side==='local'?'<button data-act="browse" class="secondary-btn" title="Choisir un dossier local ou un lecteur">Parcourir…</button>':''}<input data-act="filter" placeholder="Filtrer…" aria-label="Filtrer ${title}"></div>
      ${side==='remote'?'<div class="pane-commands"><button data-act="newfile" class="secondary-btn">+ Fichier</button><button data-act="edit" class="secondary-btn">Éditer</button><button data-act="rename" class="secondary-btn">Renommer</button><button data-act="move" class="secondary-btn">Déplacer</button><button data-act="remove" class="danger-btn">Supprimer</button></div>':''}
      <div class="pane-table"><table class="file-table"><thead><tr><th><input type="checkbox" data-act="all" aria-label="Tout sélectionner ${title}"></th><th>Nom</th><th>Taille</th><th>${side==='remote'?'Droits':''}</th></tr></thead><tbody></tbody></table></div>
      <div class="pane-footer"><span class="pane-selected"></span></div>
    </section>`;
  }
  file.insertAdjacentHTML('beforeend',`<div class="transfer-grid">${paneMarkup('local','Local','Cet ordinateur')}<div class="transfer-arrows"><button id="sftp-upload-selected" class="transfer-arrow" title="Envoyer les éléments sélectionnés" aria-label="Envoyer la sélection">→</button><button id="sftp-download-selected" class="transfer-arrow" title="Télécharger les éléments sélectionnés" aria-label="Télécharger la sélection">←</button></div>${paneMarkup('remote','Distant','Serveur SSH')}</div>
    <div class="transfer-actions"><button id="sftp-upload" class="secondary-btn">Choisir des fichiers…</button><label class="setting-check"><input id="sftp-resume" type="checkbox"> Reprendre fichiers et dossiers partiels</label><span>Glissez les éléments entre panneaux, ou déposez des fichiers et dossiers du bureau dans le panneau distant (sans reprise).</span><span id="sftp-status" role="status"></span></div>
    <div id="sftp-error" class="form-error remote-message" role="alert"></div>
    <section id="transfer-panel" class="transfer-panel" hidden><div class="transfer-head"><div><strong id="transfer-title">Transferts</strong><small id="transfer-detail"></small></div><button id="transfer-cancel" class="secondary-btn">Annuler</button></div><progress id="transfer-progress" max="100"></progress><div id="transfer-jobs" class="transfer-jobs"></div></section>
    <div id="sftp-context" class="file-context" role="menu" hidden></div>
`);
  const f=s=>file.querySelector(s), panel=side=>f(`[data-side="${side}"]`), ctl=(side,act)=>panel(side).querySelector(`[data-act="${act}"]`);
  file.querySelector('.dialog-head button').onclick=()=>closeFile();
  function closeContext(){f('#sftp-context').hidden=true;}
  function closeFile(){closeContext();if(working){notify('Une opération SFTP est en cours.');return;}file.close();}
  file.addEventListener('cancel',e=>{e.preventDefault();if(!f('#sftp-context').hidden)closeContext();else closeFile()});
  file.addEventListener('close',()=>{closeContext();current=null;drag=null;});
  function setBusy(b){working=b;if(b)closeContext();file.querySelectorAll('.transfer-grid button,.transfer-grid input,#sftp-upload,#sftp-resume').forEach(e=>e.disabled=b);if(!b){renderRows('local');renderRows('remote');}updateSelection();}
  async function op(fn){
    if(working)return;setBusy(true);f('#sftp-error').textContent='';f('#sftp-status').textContent='En cours…';
    try{await fn();f('#sftp-status').textContent='Prêt';return true;}catch(e){f('#sftp-error').textContent=String(e);f('#sftp-status').textContent='Échec';return false;}finally{setBusy(false);}
  }
  function args(){if(!current)throw Error('Session fermée');return {sessionId:current.id};}
  function visible(side){const q=ctl(side,'filter').value.toLowerCase();return panes[side].entries.filter(e=>e.name.toLowerCase().includes(q))}
  function transferable(e){return e.kind==='file'||e.kind==='directory'}
  function selected(side){return panes[side].entries.filter(e=>transferable(e)&&panes[side].selected.has(e.path));}
  function updateSelection(){
    for(const side of ['local','remote']){
      const n=selected(side).length,vis=visible(side).filter(transferable);
      panel(side).querySelector('.pane-selected').textContent=n+' sélectionné'+(n>1?'s':'');
      const all=ctl(side,'all');const count=vis.filter(e=>panes[side].selected.has(e.path)).length;all.checked=vis.length>0&&count===vis.length;all.indeterminate=count>0&&count<vis.length;
    }
    const ready=['local','remote'].every(s=>isAbsolute(s,panes[s].path));
    f('#sftp-upload-selected').disabled=working||!ready||!selected('local').length;
    f('#sftp-download-selected').disabled=working||!ready||!selected('remote').length;
    f('#sftp-upload').disabled=working||!panes.remote.path.startsWith('/');
    const items=selected('remote');
    ctl('remote','newfile').disabled=working||!ready;
    ctl('remote','edit').disabled=working||items.length!==1||items[0].kind!=='file';
    ctl('remote','rename').disabled=working||items.length!==1;
    ctl('remote','move').disabled=working||!items.length;
    ctl('remote','remove').disabled=working||!items.length;
  }
  async function refresh(side,path){
    const value=side==='local'?await invoke('local_list',{path}):await invoke('sftp_list',{...args(),path});
    if(!current)return;
    const state=panes[side];state.path=value.path;state.entries=value.entries;state.selected.clear();ctl(side,'path').value=value.path;
    panel(side).querySelector('.pane-count').textContent=value.entries.length+' éléments'+(value.omitted?' · '+value.omitted+' masqués':'');renderRows(side);
  }
  function renderRows(side){
    const body=panel(side).querySelector('tbody');body.replaceChildren();
    for(const e of visible(side)){
      const row=el('tr');row.dataset.path=e.path;
      const check=el('input');check.type='checkbox';check.setAttribute('aria-label','Sélectionner '+e.name+' ('+side+')');check.disabled=working||!transferable(e);check.checked=panes[side].selected.has(e.path);
      check.onchange=()=>{if(check.checked)panes[side].selected.add(e.path);else panes[side].selected.delete(e.path);row.classList.toggle('selected',check.checked);updateSelection()};
      if(check.checked)row.classList.add('selected');
      const ct=el('td');ct.append(check);
      const name=el('td');const sym={directory:'▰',file:'▤',symlink:'↗',other:'·'}[e.kind];
      const label=button(sym+' '+e.name,()=>{
        if(working)return;
        if(e.kind==='directory'||e.kind==='symlink')op(()=>refresh(side,e.path));
        else if(e.kind==='file'){check.checked=!check.checked;check.onchange();}
      },'file-name');label.title=e.name;label.disabled=working;name.append(label);
      row.append(ct,name,el('td','file-size',e.kind==='directory'?'—':fmt(e.size)));
      if(side==='remote'){
        row.oncontextmenu=ev=>{
          ev.preventDefault();ev.stopPropagation();if(working)return;
          if(transferable(e)&&!panes.remote.selected.has(e.path)){
            panes.remote.selected.clear();panes.remote.selected.add(e.path);renderRows('remote');
          }
          showContext(ev,transferable(e)?selected('remote'):[e]);
        };
        if(e.kind==='file')label.ondblclick=ev=>{ev.preventDefault();openEditor(e);};
      }
      const action=el('td','file-actions');
      if(side==='remote'){
        if(e.kind==='file'){const editBtn=button('Éditer',()=>openEditor(e),'small-btn');editBtn.disabled=working;editBtn.title='Édition distante';action.append(el('span','perm-inline',e.permissions??'—'),editBtn)}
        else action.textContent=e.permissions??'—';
      }
      row.append(action);
      if(transferable(e)){
        row.draggable=!working;
        row.ondragstart=ev=>{
          if(working){ev.preventDefault();return;}
          if(!panes[side].selected.has(e.path)){panes[side].selected.clear();panes[side].selected.add(e.path);}
          drag={side,entries:selected(side)};ev.dataTransfer.effectAllowed='copy';ev.dataTransfer.setData('application/x-origamishell','selection');
          updateSelection();
        };
        row.ondragend=()=>{drag=null;for(const s of ['local','remote'])panel(s).classList.remove('drag-over');if(!working){renderRows('local');renderRows('remote');}};
      }
      body.append(row);
    }
    if(!body.children.length){const row=el('tr'),cell=el('td','pane-empty','Aucun élément');cell.colSpan=4;row.append(cell);body.append(row);}
    updateSelection();
  }
  for(const side of ['local','remote']){
    const state=panes[side];
    ctl(side,'up').onclick=()=>op(()=>refresh(side,parent(state.path)));
    ctl(side,'go').onclick=()=>op(()=>refresh(side,ctl(side,'path').value.trim()||'.'));
    ctl(side,'path').onkeydown=e=>{if(e.key==='Enter'){e.preventDefault();ctl(side,'go').click()}};
    ctl(side,'refresh').onclick=()=>op(()=>refresh(side,state.path));ctl(side,'filter').oninput=()=>renderRows(side);
    ctl(side,'all').onchange=()=>{for(const e of visible(side).filter(transferable))if(ctl(side,'all').checked)state.selected.add(e.path);else state.selected.delete(e.path);renderRows(side)};
    ctl(side,'mkdir').onclick=()=>op(async()=>{
      if(!isAbsolute(side,state.path))throw Error('Ouvrez un dossier valide.');
      const name=prompt('Nom du nouveau dossier');if(!name)return;
      if(/[\/\x00-\x1f]/.test(name)||['.','..'].includes(name))throw Error('Nom de dossier invalide');
      const path=join(state.path,name);
      if(side==='local')await invoke('local_mkdir',{path});else await invoke('sftp_mkdir',{...args(),path});
      await refresh(side,state.path);
    });
    const pane=panel(side);
    pane.ondragover=e=>{if(drag&&drag.side!==side&&!working){e.preventDefault();e.dataTransfer.dropEffect='copy';pane.classList.add('drag-over')}};
    pane.ondragleave=e=>{if(!pane.contains(e.relatedTarget))pane.classList.remove('drag-over')};
    pane.ondrop=e=>{e.preventDefault();pane.classList.remove('drag-over');if(!drag||drag.side===side||working)return;const d=drag;drag=null;startTransfer(d.side,d.entries)};
  }
  const goodName=n=>n&&n!=='.'&&n!=='..'&&!/[\/\x00-\x1f\x7f]/.test(n);
  function newRemoteFile(){
    if(working||!panes.remote.path.startsWith('/'))return;
    const name=prompt('Nom du nouveau fichier');if(name===null)return;
    if(!goodName(name)){notify('Nom de fichier invalide.',true);return;}
    const path=join(panes.remote.path,name);
    op(async()=>{await invoke('sftp_create_file',{...args(),path});await refresh('remote',panes.remote.path);await loadEditor({path});});
  }
  function remoteRename(items){
    if(working||items.length!==1)return;
    const entry=items[0],name=prompt('Nouveau nom',entry.name);if(name===null||name===entry.name)return;
    if(!goodName(name)){notify('Nom de fichier invalide.',true);return;}
    const destination=join(parent(entry.path),name);
    op(async()=>{await invoke('sftp_rename',{...args(),source:entry.path,destination});await refresh('remote',panes.remote.path);});
  }
  function remoteMove(items){
    if(working||!items.length)return;
    const dir=prompt('Dossier distant de destination (chemin absolu)',panes.remote.path);if(dir===null)return;
    if(!dir.startsWith('/')||/[\x00-\x1f\x7f]/.test(dir)||dir.split('/').includes('..')){notify('Chemin distant absolu invalide.',true);return;}
    if(!confirm('Déplacer '+items.length+' élément(s) vers '+dir+' ?\n'+items.map(e=>e.name).join('\n')+'\nLes destinations existantes sont refusées.'))return;
    mutateMany(items,async e=>invoke('sftp_rename',{...args(),source:e.path,destination:join(dir,e.name)}));
  }
  function remoteRemove(items){
    if(working||!items.length)return;
    if(!confirm('SUPPRIMER définitivement '+items.length+' élément(s) sur '+file.querySelector('.dialog-head p').textContent+' ?\n'+items.map(e=>e.path).join('\n')+'\nLes dossiers non vides sont refusés.'))return;
    mutateMany(items,async e=>invoke('sftp_remove',{...args(),path:e.path}));
  }
  function mutateMany(items,operation){op(async()=>{
    const errors=[];
    for(const entry of items){try{await operation(entry);}catch(e){errors.push(entry.name+' : '+String(e));}}
    await refresh('remote',panes.remote.path);
    if(errors.length)throw Error(errors.join(' ; '));
  });}
  function showContext(ev,items=[]){
    if(working)return;const menu=f('#sftp-context');menu.replaceChildren();
    function item(label,fn,disabled=false,danger=false){const b=button(label,()=>{closeContext();fn();},danger?'context-danger':'context-item');b.setAttribute('role','menuitem');b.disabled=disabled;menu.append(b)}
    item('Nouveau fichier',newRemoteFile,!panes.remote.path.startsWith('/'));
    item('Nouveau dossier',()=>ctl('remote','mkdir').click(),!panes.remote.path.startsWith('/'));
    if(items.length){
      menu.append(el('div','context-divider'));
      item('Éditer',()=>openEditor(items[0]),items.length!==1||items[0].kind!=='file');
      item('Renommer',()=>remoteRename(items),items.length!==1);
      item('Déplacer…',()=>remoteMove(items));
      item('Supprimer',()=>remoteRemove(items),false,true);
    }
    menu.hidden=false;
    const rect=menu.getBoundingClientRect();menu.style.left=Math.max(4,Math.min(ev.clientX,window.innerWidth-rect.width-4))+'px';menu.style.top=Math.max(4,Math.min(ev.clientY,window.innerHeight-rect.height-4))+'px';
    menu.querySelector('button:not(:disabled)')?.focus();
  }
  panel('remote').oncontextmenu=ev=>{ev.preventDefault();showContext(ev);};
  file.addEventListener('pointerdown',ev=>{if(!f('#sftp-context').contains(ev.target))closeContext();});
  f('#sftp-context').addEventListener('keydown',ev=>{
    if(ev.key==='Escape'){ev.preventDefault();ev.stopPropagation();closeContext();return;}
    if(ev.key==='ArrowDown'||ev.key==='ArrowUp'){
      ev.preventDefault();const buttons=[...f('#sftp-context').querySelectorAll('button:not(:disabled)')];const i=buttons.indexOf(document.activeElement);buttons[(i+(ev.key==='ArrowDown'?1:-1)+buttons.length)%buttons.length]?.focus();
    }
  });
  ctl('remote','newfile').onclick=newRemoteFile;
  ctl('remote','edit').onclick=()=>{const items=selected('remote');if(items.length===1)openEditor(items[0]);};
  ctl('remote','rename').onclick=()=>remoteRename(selected('remote'));
  ctl('remote','move').onclick=()=>remoteMove(selected('remote'));
  ctl('remote','remove').onclick=()=>remoteRemove(selected('remote'));
  async function refreshBoth(){
    const results=await Promise.allSettled(['local','remote'].map(s=>refresh(s,panes[s].path)));
    const errors=results.filter(x=>x.status==='rejected');if(errors.length)throw Error(errors.map(x=>String(x.reason)).join(' ; '));
  }
  function startTransfer(side,items,{nativeDrop=false}={}){
    if(working||!items.length)return;
    const target=panes[side==='local'?'remote':'local'].path;
    if(!isAbsolute(side==='local'?'remote':'local',target)){notify('Sélectionnez un dossier de destination valide.',true);return;}
    const direction=side==='local'?'upload':'download';
    const resume=!nativeDrop&&f('#sftp-resume').checked;
    if(!confirm((direction==='upload'?'Envoyer':'Télécharger')+' '+items.length+' élément(s) vers '+target+' ?\n'+(direction==='upload'?'Connexion SSH : '+file.querySelector('.dialog-head p').textContent+' (droits du compte de connexion, sans sudo).\n':'')+(resume?'Reprise vérifiée : les fichiers identiques sont conservés, les préfixes valides complétés et les éléments absents créés. Un conflit ou un élément supplémentaire dans un dossier bloque sa reprise. Ne modifiez pas les fichiers pendant le transfert.':'Les fichiers existants ne sont pas écrasés. Les liens symboliques sont refusés.')))return;
    op(async()=>{if(direction==='upload'&&!resume){f('#sftp-status').textContent='Vérification du droit d’écriture…';await invoke('sftp_check_upload',{...args(),path:target});}await runQueue(direction,items,target,resume);});
    f('#sftp-resume').checked=false;
  }
  async function runQueue(direction,items,target,resume=false){
    stopQueue=false;f('#transfer-panel').hidden=false;f('#transfer-cancel').disabled=false;
    const jobs=f('#transfer-jobs');jobs.replaceChildren();const rows=items.map(e=>{const row=el('div','transfer-job');const label=el('span','',e.name);const status=el('small','','En attente');row.append(label,status);jobs.append(row);return status});
    let failures=0,ok=0;
    for(let i=0;i<items.length;i++){
      if(stopQueue){rows[i].textContent='Annulé';continue;}
      const item=items[i],transferId=crypto.randomUUID();activeTransfer=transferId;
      rows[i].textContent='En cours';f('#transfer-title').textContent=(direction==='upload'?'Envoi':'Téléchargement')+' · '+(i+1)+'/'+items.length;
      f('#transfer-detail').textContent='Préparation de '+item.name;f('#transfer-progress').removeAttribute('value');
      const progress=new Channel();const since=performance.now();
      progress.onmessage=p=>{
        if(activeTransfer!==transferId)return;
        if(['preflight','verifying','validating'].includes(p.phase)){f('#transfer-progress').value=p.totalBytes?100*p.bytes/p.totalBytes:0;f('#transfer-detail').textContent=({preflight:'Contrôle avant toute écriture',verifying:'Vérification du préfixe',validating:'Vérification finale'}[p.phase])+' · '+fmt(p.bytes)+' / '+fmt(p.totalBytes)+' · '+p.current;return;}
        if(p.phase==='planning'){f('#transfer-detail').textContent='Analyse de '+p.current;return;}
        const percent=p.totalBytes?100*p.bytes/p.totalBytes:100*p.done/Math.max(1,p.totalItems);
        f('#transfer-progress').value=Math.min(100,Math.max(0,percent));
        const elapsed=Math.max(.15,(performance.now()-since)/1000);
        f('#transfer-detail').textContent=fmt(p.bytes)+' / '+fmt(p.totalBytes)+' · '+p.done+'/'+p.totalItems+' éléments · '+(resume?'reprise vérifiée · ':fmt(p.bytes/elapsed)+'/s · ')+p.current;
      };
      try{
        const result=await invoke('sftp_transfer',{...args(),transferId,direction,source:item.path,dest:join(target,item.name),resume,progress});
        rows[i].textContent='Terminé · '+fmt(result.bytes);rows[i].className='remote-ok';ok++;
        f('#transfer-progress').value=100;
      }catch(e){rows[i].textContent=stopQueue?'Annulé':'Échec : '+String(e);rows[i].className='remote-fail';failures++;}
      finally{activeTransfer=null;}
    }
    f('#transfer-cancel').disabled=true;f('#transfer-title').textContent=stopQueue?'Transfert interrompu':failures?'Transfert terminé avec erreurs':'Transfert terminé';
    f('#transfer-detail').textContent=ok+'/'+items.length+' éléments sélectionnés transférés'+(failures?' · '+failures+' erreur(s) ; vérifiez les données partielles.':'');
    if((failures||stopQueue)&&!f('#transfer-progress').hasAttribute('value'))f('#transfer-progress').value=0;
    await refreshBoth();
    if(failures||stopQueue)throw Error('Certaines opérations ont échoué ou ont été annulées. Consultez la file de transferts.');
  }
  f('#transfer-cancel').onclick=async()=>{stopQueue=true;f('#transfer-cancel').disabled=true;f('#transfer-detail').textContent='Annulation demandée…';if(activeTransfer)try{await invoke('transfer_cancel',{transferId:activeTransfer})}catch(e){notify(String(e),true)}};
  f('#sftp-upload-selected').onclick=()=>startTransfer('local',selected('local'));
  f('#sftp-download-selected').onclick=()=>startTransfer('remote',selected('remote'));
  ctl('local','browse').onclick=async()=>{if(working)return;try{const path=await pickFile({directory:true,multiple:false,title:'Choisir le dossier ou lecteur local'});if(typeof path==='string'&&current&&!working)await op(()=>refresh('local',path));}catch(e){notify(String(e),true);}};
  f('#sftp-upload').onclick=async()=>{if(working)return;try{const paths=await pickFile({multiple:true,directory:false,title:'Sélectionner les fichiers à envoyer'});if(!paths)return;startTransfer('local',(Array.isArray(paths)?paths:[paths]).map(path=>({path,name:path.split(/[\\/]/).at(-1)})));}catch(e){notify(String(e),true)}};
  async function loadEditor(e){await invoke('editor_open',{...args(),path:e.path,editorId:'editor-'+crypto.randomUUID()});}
  function openEditor(e){if(!working)op(()=>loadEditor(e));}
  async function openFiles(tabOverride=null,remotePath='.'){
    try{
      if(!isDesktop)throw Error('Le gestionnaire SFTP nécessite OrigamiShell desktop.');
      const tab=tabOverride?.mode?tabOverride:activeTab();current={id:sessionFor(tab)};
      for(const side of ['local','remote']){panes[side].path=side==='local'?'~':remotePath;panes[side].entries=[];panes[side].selected.clear();ctl(side,'path').value=panes[side].path;ctl(side,'filter').value='';renderRows(side);}
      f('#transfer-panel').hidden=true;file.querySelector('.dialog-head p').textContent=tab.label+' · '+tab.host.address;file.showModal();return await op(refreshBoth);
    }catch(e){notify(String(e),true);}
  }
  function desktopDropTarget(element){
    if(scp.open&&!queueRunning&&scpPath('remote')&&element&&sq('scp-browser').contains(element))return sq('scp-browser');
    return file.open&&element&&panel('remote').contains(element)?panel('remote'):null;
  }
  async function dropDesktopFiles(paths,tab=null,remotePath=null){
    if(!tab&&scp.open)return dropScpFiles(paths);
    if(working||!paths.length)return;
    try{
      if(tab){
        if(!await openFiles(tab,remotePath))return;
      }else if(!file.open||!current)return;
      const snapshot=current.id,target=panes.remote.path;
      const items=await invoke('local_drop_entries',{paths});
      if(!file.open||!current||current.id!==snapshot||working||panes.remote.path!==target)return;
      startTransfer('local',items,{nativeDrop:true});
    }catch(e){notify(String(e),true);}
  }
  const scp=modal('Transfert SCP','SSH · protocole historique, indépendant du sous-système SFTP');
  scp.classList.add('scp-dialog');
  const scpStyle=document.createElement('style');scpStyle.textContent=".scp-dialog.scp-dialog{width:min(1280px,96vw);max-width:1280px;max-height:94vh}.scp-fields{padding:18px 22px;gap:14px;overflow:auto;min-height:0}.scp-fields label{display:grid;gap:6px;color:var(--muted)}.scp-fields input:not([type=checkbox]),.scp-fields select{background:var(--bg);color:var(--text);border:1px solid var(--border);border-radius:6px;padding:8px;min-width:0}.scp-fields .scp-dual-pane section{min-width:0;border:1px solid var(--border);border-radius:9px;padding:12px;display:grid;gap:10px;background:var(--surface2)}.scp-fields .scp-dual-pane strong{font-size:14px}.scp-fields #scp-local-entries,.scp-fields #scp-entries{height:clamp(150px,30vh,360px)!important;max-height:none!important;background:var(--bg);border:1px solid var(--border);border-radius:6px}.scp-fields .scp-entry{align-items:center;gap:8px;padding:3px 8px;border-bottom:1px solid var(--border)}.scp-fields .scp-entry:hover{background:var(--surface3)}.scp-fields .scp-entry button{min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;padding:6px;background:transparent;border:0}.scp-fields input[type=checkbox]{width:15px;height:15px;flex:none;accent-color:var(--accent)}.scp-fields .cloud-actions button:not(.primary-btn){border:1px solid var(--border);border-radius:6px;padding:8px 10px;background:var(--surface2)}.scp-fields #scp-queue{background:var(--bg);border:1px solid var(--border);border-radius:7px;padding:8px;min-height:42px;overflow-wrap:anywhere}.scp-fields small{color:var(--muted);line-height:1.5}.scp-fields p{margin:0}.scp-fields .scp-options{display:grid;grid-template-columns:1fr 1fr;gap:12px}.scp-fields .scp-pane-actions{display:flex;gap:8px;flex-wrap:wrap}.scp-fields .scp-pane-actions button{font-size:12px}.scp-fields .scp-queue-title{margin:4px 0 0}";scp.append(scpStyle);
  scp.insertAdjacentHTML('beforeend',`<div class="scp-fields"><p id="scp-connection"></p>
    <div class="scp-options"><label>Sens du transfert<select id="scp-direction"><option value="upload">Envoyer vers le serveur</option><option value="download">Télécharger depuis le serveur</option></select></label>
    <label>Type de source<select id="scp-kind"><option value="file">Fichier</option><option value="directory">Dossier</option></select></label></div><label>Source / destination locale<div class="cloud-path"><input id="scp-local" readonly placeholder="Choisir un fichier"><button id="scp-pick" class="secondary-btn">Parcourir…</button></div></label>
    <label>Chemin distant<div class="cloud-path"><input id="scp-remote" placeholder="/var/tmp/fichier.txt" maxlength="8192"><button id="scp-browse" class="secondary-btn">Parcourir…</button></div></label><div class="scp-dual-pane" style="display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:12px"><section id="scp-local-browser"><strong>Ordinateur local</strong><div class="cloud-path"><button id="scp-local-up" class="secondary-btn">↑</button><input id="scp-local-dir" value="~" aria-label="Dossier local"><button id="scp-local-go" class="secondary-btn">Ouvrir</button></div><div id="scp-local-entries" style="height:240px;overflow:auto"></div><div class="scp-pane-actions"><button id="scp-local-use" class="secondary-btn">Choisir ce dossier</button><button id="scp-refresh-local" class="secondary-btn">↻ Actualiser</button></div></section><section id="scp-browser"><strong>Serveur distant</strong><div class="cloud-path"><button id="scp-up" class="secondary-btn">↑ Parent</button><input id="scp-dir" value="/" aria-label="Dossier distant"><button id="scp-go" class="secondary-btn">Ouvrir</button></div><div id="scp-entries" style="max-height:240px;overflow:auto"></div><div class="scp-pane-actions"><button id="scp-use-dir" class="secondary-btn">Choisir ce dossier</button><button id="scp-refresh-remote" class="secondary-btn">↻ Actualiser</button></div></section></div>
    <small>Fichiers et dossiers dans les deux sens, sans écrasement. Serveur POSIX avec OpenSSH scp et, pour l'envoi, mktemp et ln -T. Déposez des fichiers ou dossiers de votre explorateur dans le panneau distant pour les ajouter à la file sans lancer le transfert. Les mêmes règles SSH et de vérification d'hôte s'appliquent.</small>
    <div class="cloud-actions"><button id="scp-start" class="primary-btn">Transférer</button><button id="scp-cancel" class="secondary-btn" disabled>Annuler</button></div>
    <div class="cloud-actions"><button id="scp-add-local">Ajouter sélection locale →</button><button id="scp-add-remote">← Ajouter sélection distante</button><button id="scp-mkdir-local">Nouveau dossier local</button><button id="scp-mkdir-remote">Nouveau dossier distant</button></div><div class="cloud-actions"><button id="scp-run-queue">Exécuter la file</button><button id="scp-retry-queue">Réessayer les échecs</button><button id="scp-clear-queue">Vider la file</button></div><strong class="scp-queue-title">File de transferts</strong><div id="scp-queue" style="max-height:160px;overflow:auto"></div><progress id="scp-progress" max="100" value="0"></progress><p id="scp-status" role="status"></p>
    <p id="scp-error" class="form-error" role="alert"></p></div>`);
  const sq=id=>scp.querySelector('#'+id);
  let scpRun=null,scpTab=null,scpWorkspace=null;
  let queueRunning=false,queueStop=false,queue=[],dragSide=null;
  const scpPath=side=>scpWorkspace?.panes[side].path;
  const scpSession=()=>{
    if(!scpTab||scpTab.closing||scpTab.restarting||!allTabs().includes(scpTab))
      throw Error('La session SSH est fermée ou en cours de reconnexion. Fermez puis rouvrez le transfert SCP.');
    return assertScpSession(scpWorkspace,sessionFor(scpTab));
  };
  const scpCurrent=workspace=>scp.open&&workspace!==null&&scpWorkspace===workspace;
  const browseCurrent=(workspace,side,generation)=>scpCurrent(workspace)&&scpBrowseIsCurrent(workspace,side,generation);
  function updateScpControls(){
    const ready=!!scpPath('local')&&!!scpPath('remote');
    sq('scp-add-local').disabled=queueRunning||!ready||!scpWorkspace?.panes.local.selected.size;
    sq('scp-add-remote').disabled=queueRunning||!ready||!scpWorkspace?.panes.remote.selected.size;
    for(const [side,prefix] of [['local','scp-local'],['remote','scp']]){
      sq(prefix+'-up').disabled=queueRunning||!scpPath(side);
      sq(side==='local'?'scp-local-use':'scp-use-dir').disabled=queueRunning||!scpPath(side);
      sq('scp-mkdir-'+side).disabled=queueRunning||!scpPath(side);
    }
    sq('scp-run-queue').disabled=queueRunning||!queue.some(j=>j.status==='En attente');
    sq('scp-retry-queue').disabled=queueRunning||!queue.some(j=>['Échec','Annulé'].includes(j.status));
    sq('scp-clear-queue').disabled=queueRunning||!queue.length;
  }
  function scpBusy(b){
    for(const id of ['scp-direction','scp-kind','scp-pick','scp-remote','scp-browse','scp-local-go','scp-local-dir','scp-go','scp-dir','scp-start','scp-refresh-local','scp-refresh-remote'])sq(id).disabled=b;
    scp.querySelectorAll('.scp-entry button,.scp-entry input').forEach(e=>e.disabled=b);
    sq('scp-cancel').disabled=!b;scp.querySelector('.dialog-head button').disabled=b;
    updateScpControls();
  }
  scp.addEventListener('cancel',e=>{if(queueRunning)e.preventDefault();});
  scp.addEventListener('close',()=>{if(!scp.open){scpWorkspace=null;scpTab=null;dragSide=null;}});
  sq('scp-kind').onchange=()=>{sq('scp-local').value='';};
  sq('scp-direction').onchange=()=>{sq('scp-kind').value='file';sq('scp-local').value='';sq('scp-status').textContent='';sq('scp-error').textContent='';sq('scp-progress').value=0;};
  sq('scp-pick').onclick=async()=>{
    const workspace=scpWorkspace;
    try{
      scpSession();
      const direction=sq('scp-direction').value,kind=sq('scp-kind').value,remote=sq('scp-remote').value;
      const name=remote.split('/').filter(Boolean).at(-1);
      const path=direction==='upload'?await pickFile({directory:kind==='directory',multiple:false,title:'Source à envoyer en SCP'}):kind==='directory'?await pickFile({directory:true,multiple:false,title:'Dossier parent de destination'}):await pickSave({title:'Enregistrer le fichier SCP',...(name?{defaultPath:name}:{})});
      if(typeof path==='string'&&scpCurrent(workspace)&&!queueRunning&&direction===sq('scp-direction').value&&kind===sq('scp-kind').value&&remote===sq('scp-remote').value){
        scpSession();sq('scp-local').value=direction==='download'&&kind==='directory'&&name?join(path,name):path;
      }
    }catch(e){if(scpCurrent(workspace))sq('scp-error').textContent=String(e);}
  };
  function beginBrowse(side,path){
    const workspace=scpWorkspace;
    const generation=beginScpBrowse(workspace,side);
    const list=sq(side==='local'?'scp-local-entries':'scp-entries');
    sq(side==='local'?'scp-local-dir':'scp-dir').value=path;
    dragSide=null;
    list.replaceChildren(el('p','','Chargement…'));updateScpControls();
    return {workspace,generation,list};
  }
  async function browseLocal(path){
    if(!scp.open||queueRunning)return;
    const {workspace,generation,list}=beginBrowse('local',path);
    try{
      scpSession();
      const data=await invoke('local_list',{path});
      if(!browseCurrent(workspace,'local',generation))return;
      scpSession();completeScpBrowse(workspace,'local',generation,data.path);
      sq('scp-local-dir').value=data.path;list.replaceChildren();
      for(const entry of [...data.entries].sort((a,b)=>Number(b.kind==='directory')-Number(a.kind==='directory')||a.name.localeCompare(b.name,undefined,{numeric:true}))){
        if(!['directory','file'].includes(entry.kind))continue;
        const b=button((entry.kind==='directory'?'📁 ':'📄 ')+entry.name,()=>{
          if(queueRunning||!browseCurrent(workspace,'local',generation))return;
          if(entry.kind==='directory'){browseLocal(entry.path);return;}
          if(sq('scp-direction').value==='upload'){sq('scp-kind').value='file';sq('scp-local').value=entry.path;}
        });
        b.disabled=queueRunning;b.style.cssText='flex:1;text-align:left';const row=el('div');row.style.display='flex';row.append(b);selectScp('local',entry,row,workspace,generation);list.append(row);
      }
    }catch(e){if(browseCurrent(workspace,'local',generation)){list.replaceChildren(el('p','',String(e)));sq('scp-error').textContent=String(e);}}
    finally{if(scpCurrent(workspace))updateScpControls();}
  }
  function invalidateScpInput(side){
    if(!scpWorkspace||queueRunning)return;
    beginScpBrowse(scpWorkspace,side);dragSide=null;
    sq(side==='local'?'scp-local-entries':'scp-entries').replaceChildren(el('p','empty-list','Cliquez sur Ouvrir pour confirmer le dossier.'));
    updateScpControls();
  }
  sq('scp-local-dir').oninput=()=>invalidateScpInput('local');
  sq('scp-dir').oninput=()=>invalidateScpInput('remote');
  sq('scp-local-go').onclick=()=>browseLocal(sq('scp-local-dir').value);
  sq('scp-refresh-local').onclick=()=>browseLocal(scpPath('local')||sq('scp-local-dir').value);
  sq('scp-local-dir').onkeydown=e=>{if(e.key==='Enter'){e.preventDefault();if(!queueRunning)browseLocal(e.target.value);}};
  sq('scp-local-up').onclick=()=>{if(scpPath('local'))browseLocal(parent(scpPath('local')));};
  sq('scp-local-use').onclick=()=>{
    const path=scpPath('local');if(queueRunning||!path)return;
    if(sq('scp-direction').value==='upload'){sq('scp-kind').value='directory';sq('scp-local').value=path;}
    else{const name=sq('scp-remote').value.split('/').filter(Boolean).at(-1);if(!name){sq('scp-error').textContent='Choisissez d’abord la source distante.';return;}sq('scp-local').value=join(path,name);}
  };
  const quoteScp=s=>"'"+s.replaceAll("'","'\\''")+"'";
  async function browseScp(path){
    if(!scp.open||queueRunning)return;
    const {workspace,generation,list}=beginBrowse('remote',path);
    try{
      if(!path.startsWith('/')||/[\x00-\x1f\x7f]/.test(path))throw Error('Chemin absolu requis.');
      const command="LC_ALL=C; cd "+quoteScp(path)+" && find . -mindepth 1 -maxdepth 1 -printf '%y\\0%f\\0'";
      const result=await invoke('remote_exec',{sessionId:scpSession(),command});
      if(!browseCurrent(workspace,'remote',generation))return;
      scpSession();
      if(result.code!==0)throw Error('Impossible de lire ce dossier (find GNU et droits de lecture requis).');
      const entries=parseScpListing(result.stdout);
      completeScpBrowse(workspace,'remote',generation,path);
      entries.sort((a,b)=>Number(b.kind==='d')-Number(a.kind==='d')||a.name.localeCompare(b.name,undefined,{numeric:true}));
      list.replaceChildren();
      for(const {kind,name} of entries){
        if(!['d','f'].includes(kind)||!name||name==='.'||name==='..'||/[\/\x00-\x1f\x7f]/.test(name))continue;
        const target=join(path,name);
        const b=button((kind==='d'?'📁 ':'📄 ')+name,()=>{if(queueRunning||!browseCurrent(workspace,'remote',generation))return;if(kind==='d')browseScp(target);else if(sq('scp-direction').value==='download'){sq('scp-kind').value='file';sq('scp-remote').value=target;sq('scp-local').value='';}});
        b.disabled=queueRunning;b.style.flex='1';b.style.textAlign='left';const row=el('div');row.style.display='flex';row.append(b);selectScp('remote',{path:target,name,kind},row,workspace,generation);list.append(row);
      }
      if(!list.children.length)list.append(el('p','empty-list','Aucun fichier ou dossier.'));
    }catch(e){if(browseCurrent(workspace,'remote',generation)){sq('scp-error').textContent=String(e);list.replaceChildren(el('p','',String(e)));}}
    finally{if(scpCurrent(workspace))updateScpControls();}
  }
  sq('scp-browse').onclick=()=>{sq('scp-browser').hidden=false;browseScp(parent(sq('scp-remote').value||'/'));};
  sq('scp-go').onclick=()=>browseScp(sq('scp-dir').value);
  sq('scp-refresh-remote').onclick=()=>browseScp(scpPath('remote')||sq('scp-dir').value);
  sq('scp-dir').onkeydown=e=>{if(e.key==='Enter'){e.preventDefault();if(!queueRunning)browseScp(e.target.value);}};
  sq('scp-up').onclick=()=>{if(scpPath('remote'))browseScp(parent(scpPath('remote')));};
  sq('scp-use-dir').onclick=()=>{
    const path=scpPath('remote');if(queueRunning||!path)return;
    if(sq('scp-direction').value==='download'){if(path==='/'){sq('scp-error').textContent='Choisissez un sous-dossier distant.';return;}sq('scp-kind').value='directory';sq('scp-remote').value=path;sq('scp-local').value='';return;}
    const name=sq('scp-local').value.replaceAll('\\','/').split('/').filter(Boolean).at(-1);
    if(!name){sq('scp-error').textContent='Choisissez d’abord la source locale.';return;}sq('scp-remote').value=join(path,name);
  };
  function renderQueue(){
    const list=sq('scp-queue');list.replaceChildren();
    if(!queue.length)list.append(el('p','empty-list','Aucun transfert en attente.'));
    for(const job of queue){const row=el('div','',job.status+' · '+(job.direction==='upload'?'Local → distant : ':'Distant → local : ')+job.source+' → '+job.dest);row.title=job.error||'';list.append(row);}
    updateScpControls();
  }
  function selectScp(side,entry,container,workspace,generation){
    container.classList.add('scp-entry');
    const cb=el('input');cb.type='checkbox';cb.disabled=queueRunning;cb.setAttribute('aria-label','Sélectionner '+entry.name);
    const selected=workspace.panes[side].selected;
    cb.onchange=()=>{if(queueRunning||!browseCurrent(workspace,side,generation)){cb.checked=selected.has(entry.path);return;}if(cb.checked)selected.set(entry.path,entry);else selected.delete(entry.path);updateScpControls();};
    container.prepend(cb);container.draggable=true;
    container.ondragstart=e=>{if(queueRunning||!browseCurrent(workspace,side,generation)){e.preventDefault();return;}if(!selected.has(entry.path)){selected.clear();selected.set(entry.path,entry);for(const input of container.parentElement.querySelectorAll('input[type=checkbox]'))input.checked=input===cb;}dragSide=side;e.dataTransfer.setData('text/plain','origamishell-scp');e.dataTransfer.effectAllowed='copy';updateScpControls();};
    container.ondragend=()=>{dragSide=null;};
  }
  function appendScpJobs(jobs){
    const previous=queue.length;
    for(const job of jobs)if(!queue.some(j=>j.source===job.source&&j.dest===job.dest&&j.direction===job.direction&&j.status==='En attente'))queue.push(job);
    return queue.length-previous;
  }
  async function dropScpFiles(paths){
    if(queueRunning||!paths.length)return;
    const workspace=scpWorkspace,destination=scpPath('remote');
    if(!destination)return;
    const generation=workspace.panes.remote.generation;
    try{
      scpSession();
      const items=await invoke('local_drop_entries',{paths});
      if(!scpCurrent(workspace))return;
      if(queueRunning||!browseCurrent(workspace,'remote',generation)||scpPath('remote')!==destination){
        if(!queueRunning)sq('scp-status').textContent='Dépôt ignoré : le dossier de destination a changé.';
        return;
      }
      scpSession();const added=appendScpJobs(scpUploadJobs(workspace,items));
      sq('scp-error').textContent='';renderQueue();
      sq('scp-status').textContent=added?added+' élément(s) ajouté(s) à la file · lancez les transferts lorsque vous êtes prêt.':'Les éléments sont déjà dans la file.';
    }catch(e){if(scpCurrent(workspace))sq('scp-error').textContent=String(e);}
  }
  function addSelected(side){
    if(queueRunning)return;
    try{
      scpSession();
      appendScpJobs(scpSelectionJobs(scpWorkspace,side));
      sq('scp-error').textContent='';renderQueue();
    }catch(e){sq('scp-error').textContent=String(e);}
  }
  async function runScpQueue(){
    if(queueRunning||!queue.some(j=>j.status==='En attente'))return;
    const workspace=scpWorkspace;
    let sessionId;try{sessionId=scpSession();}catch(e){sq('scp-error').textContent=String(e);return;}
    const count=queue.filter(j=>j.status==='En attente').length;
    if(!confirm('Exécuter '+count+' transfert(s) en attente sur '+sq('scp-connection').textContent+' ? Aucun fichier existant ne sera écrasé.'))return;
    queueRunning=true;queueStop=false;scpBusy(true);sq('scp-error').textContent='';
    try{
      for(const job of queue){
        if(queueStop)break;if(job.status!=='En attente')continue;
        try{scpSession();}catch(e){sq('scp-error').textContent=String(e);queueStop=true;break;}
        const transferId=crypto.randomUUID();scpRun=transferId;job.status='En cours';renderQueue();
        sq('scp-progress').value=0;
        const progress=new Channel();const since=performance.now();
        progress.onmessage=p=>{if(scpRun!==transferId)return;sq('scp-progress').value=Math.min(100,p.totalBytes?100*p.bytes/p.totalBytes:100*p.done/Math.max(1,p.totalItems));sq('scp-status').textContent=fmt(p.bytes)+' / '+fmt(p.totalBytes)+' · '+p.done+'/'+p.totalItems+' éléments · '+fmt(p.bytes/Math.max(.15,(performance.now()-since)/1000))+'/s';};
        try{await invoke('scp_transfer',{sessionId,transferId,direction:job.direction,source:job.source,dest:job.dest,progress});job.status='Terminé';sq('scp-progress').value=100;}
        catch(e){job.status=queueStop?'Annulé':'Échec';job.error=String(e);sq('scp-error').textContent=job.error;queueStop=true;}
        finally{scpRun=null;renderQueue();}
      }
      sq('scp-status').textContent=queueStop?'File interrompue':'File terminée';
    }finally{
      queueRunning=false;scpBusy(false);
      if(scpCurrent(workspace)){try{scpSession();const local=scpPath('local'),remote=scpPath('remote');if(local)browseLocal(local);if(remote)browseScp(remote);}catch(e){sq('scp-error').textContent=String(e);}}
    }
  }
  sq('scp-start').onclick=()=>{
    if(queueRunning)return;
    const direction=sq('scp-direction').value,local=sq('scp-local').value,remote=sq('scp-remote').value;
    if(!local||!remote.startsWith('/')||remote.endsWith('/')||/[\x00-\x1f\x7f]/.test(remote)){sq('scp-error').textContent='Choisissez les chemins source et destination.';return;}
    try{scpSession();}catch(e){sq('scp-error').textContent=String(e);return;}
    const job={direction,source:direction==='upload'?local:remote,dest:direction==='upload'?remote:local,status:'En attente'};
    appendScpJobs([job]);
    renderQueue();runScpQueue();
  };
  sq('scp-add-local').onclick=()=>addSelected('local');
  sq('scp-add-remote').onclick=()=>addSelected('remote');
  sq('scp-run-queue').onclick=runScpQueue;
  sq('scp-clear-queue').onclick=()=>{if(!queueRunning){queue=[];renderQueue();}};
  sq('scp-retry-queue').onclick=()=>{if(queueRunning)return;for(const job of queue)if(['Échec','Annulé'].includes(job.status)){job.status='En attente';delete job.error;}renderQueue();};
  sq('scp-cancel').onclick=async()=>{queueStop=true;if(!scpRun)return;sq('scp-cancel').disabled=true;try{await invoke('transfer_cancel',{transferId:scpRun});}catch(e){sq('scp-error').textContent=String(e);}};
  for(const [side,id] of [['local','scp-local-entries'],['remote','scp-entries']]){
    const target=sq(id);target.ondragover=e=>{if(!queueRunning&&dragSide&&dragSide!==side&&scpPath(side)&&scpPath(dragSide)){e.preventDefault();e.dataTransfer.dropEffect='copy';}};
    target.ondrop=e=>{if(!queueRunning&&dragSide&&dragSide!==side){e.preventDefault();addSelected(dragSide);dragSide=null;}};
  }
  async function makeScpDir(side){
    const workspace=scpWorkspace,path=scpPath(side);
    if(queueRunning||!path)return;
    const name=prompt('Nom du nouveau dossier');if(!name)return;
    if(name==='.'||name==='..'||/[\\/\x00-\x1f\x7f]/.test(name)){sq('scp-error').textContent='Nom invalide.';return;}
    try{
      const sessionId=scpSession();
      if(side==='local')await invoke('local_mkdir',{path:join(path,name)});
      else{const result=await invoke('remote_exec',{sessionId,command:'umask 077; mkdir -- '+quoteScp(join(path,name))});if(result.code!==0)throw Error('Création distante impossible.');}
      if(scpCurrent(workspace)&&scpPath(side)===path&&!queueRunning){scpSession();if(side==='local')browseLocal(path);else browseScp(path);}
    }catch(e){if(scpCurrent(workspace))sq('scp-error').textContent=String(e);}
  }
  sq('scp-mkdir-local').onclick=()=>makeScpDir('local');
  sq('scp-mkdir-remote').onclick=()=>makeScpDir('remote');
  function openScp(){
    try{
      if(!isDesktop)throw Error('SCP nécessite OrigamiShell desktop.');
      if(scp.open)return;
      const tab=activeTab();scpWorkspace=createScpWorkspace(sessionFor(tab));scpTab=tab;dragSide=null;queue=[];
      sq('scp-connection').textContent=tab.host.username+'@'+tab.host.address+':'+tab.host.port;
      sq('scp-local').value='';sq('scp-remote').value='';sq('scp-direction').value='upload';sq('scp-kind').value='file';sq('scp-status').textContent='';sq('scp-error').textContent='';sq('scp-progress').value=0;scpBusy(false);renderQueue();
      sq('scp-browser').hidden=false;scp.showModal();browseLocal('~');browseScp('/');
    }catch(e){notify(String(e),true);}
  }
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
  return {openFiles,openScp,openMulti,openMonitor,desktopDropTarget,dropDesktopFiles};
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
