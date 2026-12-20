import {invoke,Channel} from '@tauri-apps/api/core';
import {save} from '@tauri-apps/plugin-dialog';

const el=(tag,cls,text)=>{const e=document.createElement(tag);if(cls)e.className=cls;if(text!==undefined)e.textContent=text;return e};
const fmtSize=n=>n>=1024*1024?(n/1048576).toFixed(1)+' Mio':Math.round(n/1024)+' Kio';
export function mountUpdates({isDesktop,notify,openSettings,hasSessions=()=>false}){
  const root=document.querySelector('#update-panel'),top=document.querySelector('#update-indicator'),auto=document.querySelector('#autostart');
  const status=root.querySelector('.update-status'),actions=root.querySelector('.update-actions'),bar=root.querySelector('progress'),details=root.querySelector('.update-details'),check=root.querySelector('.update-check');
  let state=null,checking=false,busy=false,done=null,checkedAt=0;
  top.onclick=()=>{openSettings('updates');};
  function show(message,kind='normal'){status.textContent=message;status.dataset.state=kind;}
  function action(label,fn,primary=false){const b=el('button',primary?'primary-btn':'secondary-btn',label);b.type='button';b.onclick=fn;b.disabled=busy;actions.append(b);return b;}
  function render(){
    actions.replaceChildren();check.disabled=checking||busy||!isDesktop||!!done?.installed;
    if(done?.installed){
      top.hidden=false;top.textContent='Redémarrage requis';top.dataset.state='ready';
      show('Mise à jour installée. Redémarrez OrigamiShell pour utiliser la nouvelle version.','ready');
      details.textContent=done.backup?'Ancienne AppImage conservée : '+done.backup:'Paquet DEB mis à jour. Votre coffre et vos connexions sont conservés.';
      action('Redémarrer OrigamiShell',async()=>{
        if(busy)return;
        if(hasSessions()&&!confirm('Le redémarrage fermera les sessions ouvertes. Continuer ?'))return;
        busy=true;render();
        try{await invoke('update_restart');}catch(e){notify(String(e),true);busy=false;render();}
      },true);
      return;
    }
    const latest=state?.latest;
    top.hidden=!latest;
    if(latest){top.textContent='Mise à jour disponible';top.dataset.state='available';}
    if(!latest)return;
    const installation=state.installation;
    const nsis=latest.assets.find(a=>a.kind==='nsis');
    const image=latest.assets.find(a=>a.kind==='appimage'),deb=latest.assets.find(a=>a.kind==='deb');
    // A detected install format gets one primary, compatible action. Never silently migrate formats.
    if(installation?.kind==='nsis'&&nsis){
      if(done?.kind==='nsis'&&done.path)action('Installer et fermer OrigamiShell',async()=>{if(hasSessions()){notify('Fermez toutes les sessions avant de continuer.',true);return;}try{await invoke('update_open_windows',{tag:done.tag,path:done.path});}catch(e){notify(String(e),true);}},true);
      else action('Mettre à jour vers '+latest.version,()=>download(nsis,true),true);
    }else if(installation?.kind==='deb'&&deb){
      action((installation.canInstall?'Mettre à jour vers ':'Préparer la mise à jour ')+latest.version,()=>download(deb,true),true);
    }else if(installation?.kind==='appimage'&&image){
      action(installation.canInstall?'Mettre à jour vers '+latest.version:'Télécharger la nouvelle AppImage',()=>download(image,installation.canInstall),true);
    }else if(installation?.kind==='unknown'&&image){
      action('Télécharger l’AppImage portable',()=>download(image,false),true);
    }else if(installation?.kind==='unknown'&&deb){
      action('Télécharger le paquet DEB',()=>download(deb,false),true);
    }
    if(done?.kind==='deb'&&!done.installed&&done.path)action('Ouvrir le paquet vérifié',async()=>{
      try{await invoke('update_open_deb',{tag:done.tag,path:done.path});notify('Demande d’ouverture envoyée au gestionnaire de paquets.');}catch(e){notify(String(e),true);}
    });
  }
  async function checkNow(manual=false){
    if(!isDesktop||checking||busy||done?.installed)return;
    checking=true;check.disabled=true;show('Vérification sur GitHub…');details.textContent='';bar.hidden=true;
    try{
      const data=await invoke('update_check');
      state=data;checkedAt=Date.now();
      if(done?.tag!==data.latest?.tag)done=null;
      const type=data.installation?.kind==='deb'?'DEB':data.installation?.kind==='appimage'?'AppImage':'Installation non gérée';
      const context=data.installation?.detail||type;
      if(data.latest){show('Version '+data.latest.version+' disponible · version installée '+data.current,'available');details.textContent=context+' · SHA-256 vérifié avant installation.';if(manual)notify('Nouvelle version disponible : '+data.latest.version);}
      else{show('Version '+data.current+' · à jour ou aucun paquet compatible.','ready');details.textContent=context+' · Dernière vérification : '+new Date(checkedAt).toLocaleTimeString();}
    }catch(e){state=null;show(String(e),'error');if(manual)notify(String(e),true);}
    finally{checking=false;render();}
  }
  async function download(asset,install){
    if(busy||!state?.latest)return;
    const release=state.latest;
    // The primary install action itself is the user's consent; administrator authorization
    // remains entirely with Linux. Do not collect system passwords in OrigamiShell.
    busy=true;done=null;render();
    try{
      const destination=install?null:await save({title:'Enregistrer le paquet GitHub',defaultPath:asset.name});
      if(!install&&!destination)return;
      bar.hidden=false;bar.value=0;show('Téléchargement depuis GitHub…');
      const progress=new Channel();
      progress.onmessage=p=>{
        bar.value=p.total?100*p.bytes/p.total:0;
        if(p.phase==='install'){show('Installation système en cours…');details.textContent='Autorisez l’installation dans la fenêtre Linux si elle apparaît.';}
        else if(p.phase==='verify'){show('Vérification du paquet…');details.textContent='Contrôle SHA-256…';}
        else details.textContent=fmtSize(p.bytes)+' / '+fmtSize(p.total);
      };
      const result=await invoke('update_apply',{tag:release.tag,kind:asset.kind,destination,install,progress});
      done={...result,tag:release.tag};bar.value=100;
      if(result.installed){notify('Mise à jour installée. Redémarrage disponible.');}
      else{
        show(result.message||'Paquet vérifié et téléchargé.',result.message?'error':'ready');
        details.textContent=result.path+(asset.kind==='deb'?' · Ouvrez le paquet vérifié avec le bouton ci-dessous ou installez-le avec sudo apt install en indiquant ce chemin.':asset.kind==='nsis'?' · Cliquez sur Installer et fermer OrigamiShell.':' · Lancez l’AppImage téléchargée.');
        notify(result.message||'Paquet téléchargé et vérifié.',!!result.message);
      }
    }catch(e){show(String(e),'error');details.textContent='Aucun fichier non vérifié n’est installé.';notify(String(e),true);}
    finally{busy=false;render();}
  }
  check.onclick=()=>checkNow(true);
  async function loadAutostart(){
    if(!isDesktop){auto.disabled=true;return;}
    auto.disabled=true;
    try{auto.checked=await invoke('autostart_status');auto.disabled=false;}catch(e){document.querySelector('#autostart-status').textContent=String(e);}
  }
  auto.onchange=async()=>{
    const desired=auto.checked;auto.disabled=true;document.querySelector('#autostart-status').textContent='';
    try{auto.checked=await invoke('autostart_set',{enabled:desired});}
    catch(e){auto.checked=!desired;document.querySelector('#autostart-status').textContent=String(e);notify(String(e),true);}
    finally{auto.disabled=false;}
  };
  if(!isDesktop){check.disabled=true;show('Les mises à jour nécessitent OrigamiShell desktop.');}
  else{
    // Do not block the terminal during network requests or force a restart.
    setTimeout(()=>checkNow(),1500);
    setInterval(()=>checkNow(),6*60*60*1000);
  }
  return {loadAutostart,checkNow};
}
