import {invoke,Channel} from '@tauri-apps/api/core';
import {save} from '@tauri-apps/plugin-dialog';

const el=(tag,cls,text)=>{const e=document.createElement(tag);if(cls)e.className=cls;if(text!==undefined)e.textContent=text;return e};
const fmtSize=n=>n>=1024*1024?(n/1048576).toFixed(1)+' Mio':Math.round(n/1024)+' Kio';
export function mountUpdates({isDesktop,notify,openSettings}){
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
      show('Mise à jour installée. Fermez OrigamiShell quand vos sessions sont terminées, puis relancez-le.','ready');
      details.textContent='Ancienne AppImage conservée : '+done.backup;
      return;
    }
    const latest=state?.latest;
    top.hidden=!latest;
    if(latest){top.textContent='Mise à jour disponible';top.dataset.state='available';}
    if(!latest)return;
    const image=latest.assets.find(a=>a.kind==='appimage'),deb=latest.assets.find(a=>a.kind==='deb');
    if(image&&state.canInstallAppimage)action('Installer '+latest.version+' sans root',()=>download(image,true),true);
    if(deb)action('Télécharger DEB · '+fmtSize(deb.size),()=>download(deb,false),!state.canInstallAppimage);
    if(image)action('Télécharger AppImage · '+fmtSize(image.size),()=>download(image,false));
    if(done?.kind==='deb'&&!done.installed)action('Ouvrir le paquet DEB',async()=>{
      try{await invoke('update_open_deb',{tag:done.tag,path:done.path});notify('Demande d’ouverture envoyée au gestionnaire de paquets.');}catch(e){notify(String(e),true);}
    });
  }
  async function checkNow(manual=false){
    if(!isDesktop||checking||busy||done?.installed)return;
    checking=true;check.disabled=true;show('Vérification sur GitHub…');details.textContent='';bar.hidden=true;
    try{
      const data=await invoke('update_check');
      state=data;checkedAt=Date.now();
      if(data.latest){show('Version '+data.latest.version+' disponible · version installée '+data.current,'available');details.textContent='Source : Releases de Maxime3d77/Origamishell. Contrôle SHA-256 avant installation.';if(manual)notify('Nouvelle version disponible : '+data.latest.version);}
      else{show('Version '+data.current+' · aucune mise à jour compatible et vérifiable.','ready');details.textContent='Dernière vérification : '+new Date(checkedAt).toLocaleTimeString();}
    }catch(e){state=null;show(String(e),'error');if(manual)notify(String(e),true);}
    finally{checking=false;render();}
  }
  async function download(asset,install){
    if(busy||!state?.latest)return;
    const release=state.latest;
    if(install&&!confirm('Installer la version '+release.version+' dans votre AppImage actuelle ?\nVotre session reste ouverte ; relancez OrigamiShell lorsque vous serez prêt.'))return;
    busy=true;done=null;render();
    try{
      const destination=install?null:await save({title:'Enregistrer le paquet GitHub',defaultPath:asset.name});
      if(!install&&!destination)return;
      bar.hidden=false;bar.value=0;show('Téléchargement depuis GitHub…');
      const progress=new Channel();
      progress.onmessage=p=>{bar.value=p.total?100*p.bytes/p.total:0;details.textContent=p.phase==='verify'?'Vérification SHA-256…':fmtSize(p.bytes)+' / '+fmtSize(p.total);};
      const result=await invoke('update_apply',{tag:release.tag,kind:asset.kind,destination,install,progress});
      done={...result,tag:release.tag};bar.value=100;
      if(result.installed){notify('Mise à jour installée ; relancez OrigamiShell quand vous serez prêt.');}
      else{
        show('Paquet vérifié et téléchargé.','ready');
        details.textContent=result.path+(asset.kind==='deb'?' · Ouvrez-le avec le gestionnaire de paquets ou installez-le avec sudo apt install en indiquant ce chemin.':' · Lancez l’AppImage téléchargée.');
        notify('Paquet téléchargé et vérifié.');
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
