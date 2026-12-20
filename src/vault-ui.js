import {invoke} from '@tauri-apps/api/core';
export function mountVault({isDesktop,notify,activeTab}) {
  const d=document.createElement('dialog');d.className='vault-dialog';d.id='vault-dialog';
  d.innerHTML=`
  <div class="dialog-head"><div><h2>Coffre-fort local</h2><p>Argon2id · XChaCha20-Poly1305</p></div><button id="vault-close" class="icon-btn" aria-label="Fermer">×</button></div>
  <div class="fields">
    <div id="vault-banner" class="info-panel">Les clés et mots de passe sont chiffrés sur votre ordinateur. Le mot de passe maître n’est pas récupérable.</div>
    <form id="vault-auth-form" hidden>
      <label id="vault-password-label">Mot de passe maître<input type="password" id="vault-master" autocomplete="off" required maxlength="1024"></label>
      <label id="vault-confirm-label" hidden>Confirmer<input type="password" id="vault-confirm" autocomplete="off" maxlength="1024"></label>
      <button class="primary-btn" id="vault-auth-submit" type="submit">Déverrouiller</button>
    </form>
    <section id="vault-content" hidden>
      <div class="vault-toolbar"><strong>Secrets enregistrés</strong><button class="secondary-btn" id="vault-lock">Verrouiller</button><button class="primary-btn" id="vault-add">+ Ajouter</button></div>
      <div id="vault-list" class="vault-list"></div>
      <form id="vault-entry-form" hidden>
        <input type="hidden" id="vault-entry-id">
        <label>Nom<input id="vault-entry-label" required maxlength="200" placeholder="Compte serveur"></label>
        <label>Utilisateur (facultatif)<input id="vault-entry-username" maxlength="200"></label>
        <label>Type<select id="vault-entry-kind"><option value="password">Mot de passe</option><option value="ssh-key">Clé SSH privée</option><option value="note">Note protégée</option></select></label>
        <label id="vault-entry-value-label">Contenu<input type="password" id="vault-entry-password" autocomplete="off"><textarea id="vault-entry-value" rows="4" autocomplete="off" spellcheck="false" hidden></textarea><small>Les mots de passe restent masqués. Les clés SSH et notes sont visibles pendant la saisie.</small></label>
        <label id="vault-passphrase-label" hidden>Phrase secrète de la clé (facultative)<input type="password" id="vault-entry-passphrase" autocomplete="off" maxlength="4096"><small>Pour les clés OpenSSH chiffrées. La phrase secrète est conservée uniquement dans le coffre chiffré.</small></label><div class="vault-toolbar"><button class="secondary-btn" type="button" id="vault-entry-cancel">Annuler</button><button class="primary-btn" type="submit">Enregistrer</button></div>
      </form>
      <section id="vault-reveal-section" hidden>
        <label>Secret révélé temporairement<textarea id="vault-revealed" readonly rows="4" spellcheck="false"></textarea></label>
        <div class="vault-toolbar"><button class="secondary-btn" id="vault-hide">Masquer</button></div>
      </section>
      <p class="vault-hint"><span id="vault-idle-hint"></span> Les comptes peuvent être associés aux connexions SSH. Les clés OpenSSH chiffrées peuvent être associées à leur phrase secrète.</p>
    </section>
    <p id="vault-error" class="form-error" role="alert"></p>
  </div>`;
  document.body.append(d);
  const $=s=>d.querySelector(s);let status={exists:false,unlocked:false},busy=false,hideTimer=null,unlockWait=null;
  const showError=e=>{$('#vault-error').textContent=String(e);};
  function clearReveal(){clearTimeout(hideTimer);$('#vault-revealed').value='';$('#vault-reveal-section').hidden=true;}
  function entryKind(){const isKey=$('#vault-entry-kind').value==='ssh-key';$('#vault-passphrase-label').hidden=!isKey;if(!isKey)$('#vault-entry-passphrase').value='';const isPassword=$('#vault-entry-kind').value==='password';$('#vault-entry-password').hidden=!isPassword;$('#vault-entry-password').required=isPassword;$('#vault-entry-value').hidden=isPassword;$('#vault-entry-value').required=!isPassword;}
  $('#vault-entry-kind').onchange=()=>{ $('#vault-entry-passphrase').value='';$('#vault-entry-password').value='';$('#vault-entry-value').value='';entryKind();};
  function clearEditor(){for(const id of ['id','label','username','value','password','passphrase'])$('#vault-entry-'+id).value='';$('#vault-entry-form').hidden=true;}
  function clearSensitive(){clearReveal();clearEditor();$('#vault-master').value='';$('#vault-confirm').value='';}
  function renderStatus(){
    $('#vault-auth-form').hidden=!isDesktop||status.unlocked;
    $('#vault-content').hidden=!status.unlocked;
    $('#vault-confirm-label').hidden=status.exists;$('#vault-confirm').required=!status.exists;
    $('#vault-auth-submit').textContent=status.exists?'Déverrouiller':'Créer le coffre';
    $('#vault-master').minLength=status.exists?1:12;
    const minutes=status.idle_minutes??30;$('#vault-idle-hint').textContent=minutes===0?'Verrouillage à la fermeture ou manuellement.':'Verrouillage automatique après '+minutes+' minutes sans utilisation du coffre.';
    if(!status.unlocked)clearSensitive();
  }
  async function refresh(loadEntries=true){
    if(!isDesktop){$('#vault-banner').textContent='Le coffre-fort nécessite l’application desktop Tauri. Aucun secret n’est accepté dans l’aperçu web.';renderStatus();return;}
    status=await invoke('vault_status');renderStatus();
    if(status.unlocked&&loadEntries)await list();
  }
  function btn(label,fn,cls='secondary-btn'){const b=document.createElement('button');b.type='button';b.className=cls;b.textContent=label;b.onclick=fn;return b;}
  async function operation(fn){if(busy)return;busy=true;$('#vault-error').textContent='';try{await fn();}catch(e){showError(e);try{const s=await invoke('vault_status');status=s;renderStatus();}catch{}}finally{busy=false;}}
  async function list(){
    const entries=await invoke('vault_list'),root=$('#vault-list');root.replaceChildren();
    if(!entries.length){const p=document.createElement('p');p.className='empty-list';p.textContent='Aucun secret. Ajoutez un mot de passe, une clé ou une note.';root.append(p);}
    for(const entry of entries){
      const row=document.createElement('div');row.className='secret-row';
      const text=document.createElement('div');text.className='secret-info';
      const strong=document.createElement('strong');strong.textContent=entry.label;const small=document.createElement('small');small.textContent=({password:'Mot de passe','ssh-key':'Clé SSH',note:'Note'})[entry.kind]+(entry.username?' · '+entry.username:'')+(entry.has_passphrase?' · Phrase secrète enregistrée':'');text.append(strong,small);row.append(text);
      row.append(btn('Révéler',()=>operation(async()=>{clearReveal();$('#vault-revealed').value=await invoke('vault_reveal',{id:entry.id});$('#vault-reveal-section').hidden=false;hideTimer=setTimeout(clearReveal,30000);})));
      if(entry.kind==='password')row.append(btn('Insérer',()=>operation(async()=>{
        const tab=activeTab();if(!tab||tab.mode!=='ssh'||tab.state!=='running'||!tab.runId)throw new Error('Ouvrez d’abord une session SSH.');
        if(!confirm('Insérer ce mot de passe dans '+tab.label+' ? Vérifiez que le terminal attend bien un mot de passe. Aucun retour à la ligne ne sera envoyé.'))return;
        await invoke('vault_insert_password',{id:entry.id,sessionId:tab.runId});d.close();tab.term.focus();notify('Secret inséré sans validation de la ligne.');
      })));
      row.append(btn('Modifier',()=>operation(async()=>{clearReveal();$('#vault-entry-id').value=entry.id;$('#vault-entry-label').value=entry.label;$('#vault-entry-username').value=entry.username;$('#vault-entry-kind').value=entry.kind;entryKind();$('#vault-entry-passphrase').value='';$('#vault-entry-passphrase').value=entry.has_passphrase?await invoke('vault_key_passphrase',{id:entry.id}):'';$(entry.kind==='password'?'#vault-entry-password':'#vault-entry-value').value=await invoke('vault_reveal',{id:entry.id});$('#vault-entry-form').hidden=false;})));
      row.append(btn('×',()=>operation(async()=>{if(confirm('Supprimer ce secret ?')){await invoke('vault_remove',{id:entry.id});clearReveal();clearEditor();await list();}}),'danger-btn'));
      root.append(row);
    }
  }
  $('#vault-close').onclick=()=>d.close();
  d.addEventListener('close',()=>{clearSensitive();if(unlockWait){const resolve=unlockWait;unlockWait=null;resolve(status.unlocked);}});
  $('#vault-auth-form').onsubmit=e=>{e.preventDefault();operation(async()=>{
    let password=$('#vault-master').value;
    if(!status.exists&&password!==$('#vault-confirm').value){clearSensitive();throw new Error('Les mots de passe ne correspondent pas.');}
    $('#vault-master').value='';$('#vault-confirm').value='';
    try{await invoke(status.exists?'vault_unlock':'vault_create',{password});}finally{password='';}
    await refresh();notify('Coffre déverrouillé.');if(unlockWait&&status.unlocked)d.close();
  });};
  $('#vault-lock').onclick=()=>operation(async()=>{await invoke('vault_lock');await refresh();notify('Coffre verrouillé.');});
  $('#vault-add').onclick=()=>{clearReveal();clearEditor();$('#vault-entry-kind').value='password';entryKind();$('#vault-entry-form').hidden=false;$('#vault-entry-label').focus();};
  $('#vault-entry-cancel').onclick=clearEditor;$('#vault-hide').onclick=clearReveal;
  $('#vault-entry-form').onsubmit=e=>{e.preventDefault();operation(async()=>{
    const entry={id:$('#vault-entry-id').value||crypto.randomUUID(),label:$('#vault-entry-label').value.trim(),username:$('#vault-entry-username').value.trim(),kind:$('#vault-entry-kind').value,value:$('#vault-entry-kind').value==='password'?$('#vault-entry-password').value:$('#vault-entry-value').value,passphrase:$('#vault-entry-kind').value==='ssh-key'?$('#vault-entry-passphrase').value:''};
    try{await invoke('vault_put',{entry});}finally{entry.passphrase='';$('#vault-entry-passphrase').value='';entry.value='';$('#vault-entry-value').value='';$('#vault-entry-password').value='';}
    clearEditor();await list();notify('Secret chiffré et enregistré.');
  });};
  setInterval(async()=>{if(!d.open||busy||!isDesktop)return;try{const next=await invoke('vault_status');if(next.unlocked!==status.unlocked){status=next;renderStatus();if(status.unlocked)await list();}}catch{}},5000);
  async function open(){if(d.open)return;clearSensitive();$('#vault-error').textContent='';d.showModal();try{await refresh();}catch(e){showError(e);}}
  let pending=null;
  async function ensureUnlocked(){
    if(!isDesktop)return false;
    if((await invoke('vault_status')).unlocked)return true;
    if(pending)return pending;
    pending=new Promise(resolve=>{unlockWait=resolve;open().then(()=>{if(status.unlocked&&d.open)d.close();});});
    try{return await pending;}finally{pending=null;}
  }
  return {open,ensureUnlocked};
}
