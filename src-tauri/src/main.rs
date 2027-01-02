#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use origamishell_core::{Config, SessionRequest, Sessions, TerminalEvent, remote, transfer, desktop, updates, cloud, backup::BackupService, rdp, Host};
use tauri::{ipc::Channel, Manager, State};
use std::{collections::HashMap, path::PathBuf, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}}, time::Duration};
use origamishell_core::vault::{Vault, VaultStatus, Secret, SecretInfo};
mod admin_web;

#[derive(Clone, serde::Serialize)]
#[serde(rename_all="camelCase")]
struct EditorContext {session_id:String,path:String,theme:String}
struct AppState { editors: Mutex<HashMap<String, EditorContext>>, sessions: Sessions, rdp: rdp::RdpSessions, vnc: origamishell_core::vnc::Sessions, config_path: PathBuf, config_lock: Arc<Mutex<()>>, backup: Arc<BackupService>, vault: Arc<Mutex<Vault>>, transfers: Mutex<HashMap<String, Arc<AtomicBool>>>, update_lock: Arc<Mutex<()>>, update_restart_path: Arc<Mutex<Option<PathBuf>>>, pending_restore: Arc<Mutex<Option<origamishell_core::vault::PreparedRestore>>>, cloud_login: Arc<Mutex<Option<cloud::LoginFlow>>> }
#[tauri::command]
fn load_config(state: State<AppState>) -> Result<Config, String> {
    let _guard = state.config_lock.lock().map_err(|e| e.to_string())?;
    origamishell_core::load_config(&state.config_path)
}
#[tauri::command]
fn save_config(state: State<AppState>, config: Config) -> Result<(), String> {
    let _guard = state.config_lock.lock().map_err(|e| e.to_string())?;
    origamishell_core::save_config(&state.config_path, &config)?;
    state.vault.lock().map_err(|e|e.to_string())?.set_idle_minutes(config.vault_idle_minutes)
}
#[tauri::command]
async fn session_open(state: State<'_, AppState>, request: SessionRequest, manual_credential:Option<origamishell_core::ManualCredential>, output: Channel<TerminalEvent>) -> Result<(), String> {
    let vault = state.vault.clone();
    let sessions = state.sessions.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let credential = if let Some(manual)=manual_credential{
            if matches!(request.mode,origamishell_core::Mode::Local)||!request.manual_auth{return Err("Authentification manuelle non autorisée.".into())}
            Some(manual.into_credential(request.host.as_ref().ok_or("Profil SSH requis")?)?)
        }else if matches!(request.mode, origamishell_core::Mode::Local) || request.manual_auth { None } else {
            let host = request.host.as_ref().ok_or("Connexion manquante")?;
            host.validate()?;
            if host.credential_id.is_empty() { None } else {
                Some(vault.lock().map_err(|e| e.to_string())?.ssh_credential(&host.credential_id, &host.username)?)
            }
        };
        sessions.open_with_credential(request, credential, move |event| { let _ = output.send(event); })
    }).await.map_err(|e| e.to_string())?
}
#[tauri::command]
fn session_auth_reply(window:tauri::Webview,state:State<AppState>,id:String,reply:origamishell_core::AuthReply)->Result<(),String>{
    if window.label()!="main"{return Err("Fenêtre d’authentification non autorisée.".into())}
    state.sessions.auth_reply(&id,reply)
}
#[tauri::command]
async fn ssh_replace_host_key(window:tauri::Webview,host:Host,fingerprint:String)->Result<(),String>{
    if window.label()!="main"{return Err("Fenêtre non autorisée".into());}
    tauri::async_runtime::spawn_blocking(move||origamishell_core::replace_openssh_host_key(&host,&fingerprint)).await.map_err(|e|e.to_string())?
}
#[tauri::command]
fn dependency_status() -> Vec<origamishell_core::platform::DependencyStatus> { origamishell_core::platform::dependencies() }
#[tauri::command]
fn vnc_engine()->Option<String>{origamishell_core::vnc::engine_info()}
#[tauri::command]
fn vnc_open(window:tauri::Webview,state:State<AppState>,id:String,host:Host,viewport:Option<origamishell_core::rdp_embed::Viewport>,output:Channel<origamishell_core::vnc::Event>)->Result<(),String>{
    if window.label()!="main"{return Err("Fenêtre VNC non autorisée.".into())}
    #[cfg(windows)] let parent=if viewport.is_some(){Some(window.window().hwnd().map_err(|e|e.to_string())?.0 as usize)}else{None};
    #[cfg(not(windows))] let parent=None;
    state.vnc.open(id,host,viewport,parent,move |event|{let _=output.send(event);})
}
#[tauri::command]
fn vnc_viewport(state:State<AppState>,id:String,rect:origamishell_core::rdp_embed::Viewport)->Result<(),String>{state.vnc.viewport(&id,rect)}
#[tauri::command]
fn vnc_close(state:State<AppState>,id:String)->Result<(),String>{state.vnc.close(&id)}
#[tauri::command]
fn rdp_engine() -> Option<String> { rdp::engine_info() }
#[tauri::command]
async fn rdp_open(window:tauri::Webview,state: State<'_, AppState>, id: String, host: Host, password: String, viewport: Option<origamishell_core::rdp_embed::Viewport>, output: Channel<rdp::RdpEvent>) -> Result<(), String> {
    if window.label()!="main"{return Err("Fenêtre RDP non autorisée.".into())}
    #[cfg(windows)]
    let parent=if viewport.is_some(){Some(window.window().hwnd().map_err(|e|e.to_string())?.0 as usize)}else{None};
    let sessions = state.rdp.clone();
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        host.validate()?;
        if host.protocol != "rdp" { return Err("Profil RDP requis".into()); }
        origamishell_core::quantum::require_rdp_supported(&host.quantum_policy)?;
        let manual = rdp::manual_password(password);
        let secret = if host.credential_id.is_empty() { manual } else {
            vault.lock().map_err(|e| e.to_string())?.rdp_password(&host.credential_id, &host.username)?
        };
        #[cfg(windows)]
        {sessions.open_with_parent(id, host, secret, viewport, parent, move |event| { let _ = output.send(event); })}
        #[cfg(not(windows))]
        {sessions.open(id, host, secret, viewport, move |event| { let _ = output.send(event); })}
    }).await.map_err(|e| e.to_string())?
}
#[tauri::command]
async fn rdp_viewport(state: State<'_,AppState>, id:String, rect:origamishell_core::rdp_embed::Viewport)->Result<(),String>{let sessions=state.rdp.clone();tauri::async_runtime::spawn_blocking(move||sessions.viewport(&id,rect)).await.map_err(|e|e.to_string())?}
#[tauri::command]
fn rdp_send_shortcut(state:State<AppState>,id:String,shortcut:String)->Result<(),String>{state.rdp.send_shortcut(&id,&shortcut)}
#[tauri::command]
fn rdp_close(state: State<AppState>, id: String) -> Result<(), String> { state.rdp.close(&id) }
#[tauri::command]
async fn session_write(state: State<'_, AppState>, id: String, data: String) -> Result<(), String> {
    let sessions = state.sessions.clone();
    tauri::async_runtime::spawn_blocking(move || sessions.write(&id, &data)).await.map_err(|e| e.to_string())?
}
#[tauri::command]
fn session_resize(state: State<AppState>, id: String, rows: u16, cols: u16) -> Result<(), String> { state.sessions.resize(&id, rows, cols) }
#[tauri::command]
fn session_close(state: State<AppState>, id: String) -> Result<(), String> {
    if state.editors.lock().map_err(|e|e.to_string())?.values().any(|e|e.session_id==id){return Err("Fermez les éditeurs distants de cette session avant de la fermer ou de la reconnecter.".into())}
    state.sessions.close(&id)
}
#[tauri::command]
async fn vault_status(state: State<'_,AppState>) -> Result<VaultStatus,String> { let vault=state.vault.clone();tauri::async_runtime::spawn_blocking(move||Ok(vault.lock().map_err(|e|e.to_string())?.status())).await.map_err(|e|e.to_string())? }
#[tauri::command]
async fn vault_create(state: State<'_, AppState>, password: String) -> Result<(),String> {
    let v=state.vault.clone();
    tauri::async_runtime::spawn_blocking(move||v.lock().map_err(|e|e.to_string())?.create(password)).await.map_err(|e|e.to_string())?
}
#[tauri::command]
async fn vault_unlock(state: State<'_, AppState>, password: String) -> Result<(),String> {
    let v=state.vault.clone();
    tauri::async_runtime::spawn_blocking(move||v.lock().map_err(|e|e.to_string())?.unlock(password)).await.map_err(|e|e.to_string())?
}
#[tauri::command]
async fn vault_remember(state:State<'_,AppState>,enabled:bool)->Result<(),String>{
    let vault=state.vault.clone();
    tauri::async_runtime::spawn_blocking(move||vault.lock().map_err(|e|e.to_string())?.remember_in_keyring(enabled)).await.map_err(|e|e.to_string())?
}
#[tauri::command]
fn vault_lock(state: State<AppState>) -> Result<(),String> { state.vault.lock().map_err(|e|e.to_string())?.lock(); Ok(()) }
#[tauri::command]
fn vault_list(state: State<AppState>) -> Result<Vec<SecretInfo>,String> { state.vault.lock().map_err(|e|e.to_string())?.list() }
#[tauri::command]
fn vault_put(state: State<AppState>, entry: Secret) -> Result<(),String> { state.vault.lock().map_err(|e|e.to_string())?.put(entry) }
#[tauri::command]
fn vault_remove(state: State<AppState>, id: String) -> Result<(),String> { state.vault.lock().map_err(|e|e.to_string())?.remove(&id) }
#[tauri::command]
fn vault_reveal(state: State<AppState>, id: String) -> Result<String,String> { state.vault.lock().map_err(|e|e.to_string())?.reveal(&id) }
#[tauri::command]
fn vault_key_passphrase(state: State<AppState>, id: String) -> Result<String,String> {state.vault.lock().map_err(|e|e.to_string())?.key_passphrase(&id)}
#[tauri::command]
async fn vault_insert_password(state: State<'_, AppState>, id: String, session_id: String) -> Result<(),String> {
    let password=state.vault.lock().map_err(|e|e.to_string())?.password(&id)?;
    let sessions=state.sessions.clone();
    tauri::async_runtime::spawn_blocking(move||sessions.write(&session_id,&password)).await.map_err(|e|e.to_string())?
}
#[tauri::command]
async fn local_list(path:String)->Result<remote::Directory,String>{
    transfer::local_list(&path).await
}
#[tauri::command]
async fn local_drop_entries(paths:Vec<String>)->Result<Vec<remote::Entry>,String>{
    transfer::local_drop_entries(paths).await
}
#[tauri::command]
async fn sftp_check_upload(state:State<'_,AppState>,session_id:String,path:String)->Result<(),String>{
    let control=state.sessions.remote(&session_id)?;
    let conn=control.sftp().await?;
    let result=tokio::time::timeout(Duration::from_secs(30),transfer::check_upload_directory(&conn.client,&path)).await.unwrap_or_else(|_|Err("Délai de vérification des droits dépassé ; vérifiez si un fichier .origamishell-write-test est présent.".into()));
    conn.finish().await;result
}
#[tauri::command]
async fn local_mkdir(path:String)->Result<(),String>{
    transfer::local_mkdir(&path).await
}
#[tauri::command]
fn transfer_cancel(state:State<AppState>,transfer_id:String)->Result<(),String>{
    let map=state.transfers.lock().map_err(|e|e.to_string())?;
    if let Some(flag)=map.get(&transfer_id){flag.store(true,Ordering::Relaxed);}
    Ok(())
}
#[tauri::command]
async fn scp_transfer(window:tauri::Webview,state:State<'_,AppState>,session_id:String,transfer_id:String,direction:transfer::Direction,source:String,dest:String,progress:Channel<transfer::Progress>)->Result<transfer::TransferResult,String>{
    if window.label()!="main"{return Err("Fenêtre SCP non autorisée.".into())}
    if transfer_id.is_empty()||transfer_id.len()>128{return Err("Identifiant de transfert invalide".into())}
    let control=state.sessions.remote(&session_id)?;
    let flag=Arc::new(AtomicBool::new(false));
    {
        let mut map=state.transfers.lock().map_err(|e|e.to_string())?;
        if map.len()>=4||map.contains_key(&transfer_id){return Err("Trop de transferts simultanés ou identifiant déjà utilisé".into())}
        map.insert(transfer_id.clone(),flag.clone());
    }
    let result=tokio::select!{
        result=tokio::time::timeout(Duration::from_secs(3600),origamishell_core::scp::transfer(&control,direction,&source,&dest,&flag,|event|{if progress.send(event).is_err(){flag.store(true,Ordering::Relaxed);}}))=>result.unwrap_or_else(|_|Err("Délai SCP dépassé ; vérifiez la destination et les fichiers temporaires.".into())),
        _=async{while !flag.load(Ordering::Relaxed){tokio::time::sleep(Duration::from_millis(100)).await;}}=>Err("SCP annulé ; vérifiez la destination si la publication était déjà en cours.".into())
    };
    state.transfers.lock().map_err(|e|e.to_string())?.remove(&transfer_id);
    result
}
#[tauri::command]
async fn sftp_transfer(state:State<'_,AppState>,session_id:String,transfer_id:String,direction:transfer::Direction,source:String,dest:String,resume:Option<bool>,progress:Channel<transfer::Progress>)->Result<transfer::TransferResult,String>{
    if transfer_id.is_empty()||transfer_id.len()>128{return Err("Identifiant de transfert invalide".into())}
    let control=state.sessions.remote(&session_id)?;
    let flag=Arc::new(AtomicBool::new(false));
    {
        let mut map=state.transfers.lock().map_err(|e|e.to_string())?;
        if map.len()>=4||map.contains_key(&transfer_id){return Err("Trop de transferts simultanés ou identifiant déjà utilisé".into())}
        map.insert(transfer_id.clone(),flag.clone());
    }
    let result=async{
        let conn=control.sftp().await?;
        let result=tokio::select! {
            r=tokio::time::timeout(Duration::from_secs(3600),async {
                let emit=|event|{if progress.send(event).is_err(){flag.store(true,Ordering::Relaxed)}};
                if resume.unwrap_or(false){transfer::resume_transfer(&conn.client,direction,&source,&dest,&flag,emit).await}
                else{transfer::transfer(&conn.client,direction,&source,&dest,&flag,emit).await}
            })=>r.unwrap_or_else(|_|Err("Délai de transfert dépassé ; vérifiez les éléments partiels.".into())),
            _=async{while !flag.load(Ordering::Relaxed){tokio::time::sleep(Duration::from_millis(250)).await;}}=>Err("Transfert annulé ; vérifiez les éléments partiels.".into()),
        };
        conn.finish().await;result
    }.await;
    state.transfers.lock().map_err(|e|e.to_string())?.remove(&transfer_id);
    result
}
#[tauri::command]
async fn sftp_list(state:State<'_,AppState>,session_id:String,path:String)->Result<remote::Directory,String>{
    let control=state.sessions.remote(&session_id)?;
    let conn=control.sftp().await?;
    let result=tokio::time::timeout(std::time::Duration::from_secs(30),remote::list(&conn.client,&path)).await.map_err(|_|"Délai SFTP dépassé".to_string())?;
    conn.finish().await;result
}
#[tauri::command]
async fn sftp_download(state:State<'_,AppState>,session_id:String,remote_path:String,local_path:String)->Result<u64,String>{
    let control=state.sessions.remote(&session_id)?;
    let conn=control.sftp().await?;
    let result=tokio::time::timeout(std::time::Duration::from_secs(600),remote::download(&conn.client,&remote_path,&local_path)).await.map_err(|_|"Délai de transfert dépassé ; vérifiez le fichier local".to_string())?;
    conn.finish().await;result
}
#[tauri::command]
async fn sftp_upload(state:State<'_,AppState>,session_id:String,local_path:String,remote_path:String)->Result<u64,String>{
    let control=state.sessions.remote(&session_id)?;
    let conn=control.sftp().await?;
    let result=tokio::time::timeout(std::time::Duration::from_secs(600),remote::upload(&conn.client,&local_path,&remote_path)).await.map_err(|_|"Délai de transfert dépassé ; vérifiez le fichier distant".to_string())?;
    conn.finish().await;result
}
#[tauri::command]
async fn sftp_mkdir(state:State<'_,AppState>,session_id:String,path:String)->Result<(),String>{
    let control=state.sessions.remote(&session_id)?;
    let conn=control.sftp().await?;
    let result=tokio::time::timeout(std::time::Duration::from_secs(30),remote::mkdir(&conn.client,&path)).await.map_err(|_|"Délai SFTP dépassé".to_string())?;
    conn.finish().await;result
}
#[tauri::command]
async fn sftp_create_file(state:State<'_,AppState>,session_id:String,path:String)->Result<(),String>{
    let control=state.sessions.remote(&session_id)?;let conn=control.sftp().await?;
    let result=tokio::time::timeout(Duration::from_secs(30),remote::create_file(&conn.client,&path)).await.map_err(|_|"Délai SFTP dépassé".to_string())?;
    conn.finish().await;result
}
#[tauri::command]
async fn editor_open(app:tauri::AppHandle,state:State<'_,AppState>,session_id:String,path:String,editor_id:String)->Result<(),String>{
    state.sessions.remote(&session_id)?;
    if !editor_id.starts_with("editor-")||editor_id.len()>64||!editor_id.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-')||!path.starts_with('/')||path.len()>8192||path.chars().any(char::is_control){return Err("Chemin ou éditeur invalide".into())}
    let theme=origamishell_core::load_config(&state.config_path)?.theme;
    {
        let mut editors=state.editors.lock().map_err(|e|e.to_string())?;
        if let Some((label,_))=editors.iter().find(|(_,e)|e.session_id==session_id&&e.path==path){
            if let Some(window)=app.get_webview_window(label){let _=window.set_focus();}
            return Ok(())
        }
        if editors.contains_key(&editor_id){return Err("Éditeur déjà ouvert".into())}
        editors.insert(editor_id.clone(),EditorContext{session_id,path:path.clone(),theme});
    }
    let result=tauri::WebviewWindowBuilder::new(&app,&editor_id,tauri::WebviewUrl::App("index.html".into()))
        .title(format!("OrigamiShell — {}",path.rsplit('/').next().unwrap_or(&path)))
        .inner_size(1150.,800.).min_inner_size(720.,500.).center().build();
    if let Err(e)=result{state.editors.lock().map_err(|e|e.to_string())?.remove(&editor_id);return Err(e.to_string())}
    Ok(())
}
#[tauri::command]
fn editor_context(window:tauri::Webview,state:State<AppState>)->Result<EditorContext,String>{
    state.editors.lock().map_err(|e|e.to_string())?.get(window.label()).cloned().ok_or("Éditeur introuvable".into())
}
fn check_editor_path(state:&AppState,id:&str,path:&str)->Result<(),String>{
    if state.editors.lock().map_err(|e|e.to_string())?.values().any(|e|e.session_id==id&&std::path::Path::new(&e.path).starts_with(std::path::Path::new(path))){
        return Err("Fermez le fichier dans l’éditeur avant de le déplacer ou de le supprimer.".into())
    }
    Ok(())
}
#[tauri::command]
async fn sftp_remove(state:State<'_,AppState>,session_id:String,path:String)->Result<(),String>{
    check_editor_path(&state,&session_id,&path)?;
    let control=state.sessions.remote(&session_id)?;let conn=control.sftp().await?;
    let result=tokio::time::timeout(Duration::from_secs(30),remote::remove(&conn.client,&path)).await.map_err(|_|"Délai SFTP dépassé ; vérifiez si le fichier existe".to_string())?;
    conn.finish().await;result
}
#[tauri::command]
async fn sftp_rename(state:State<'_,AppState>,session_id:String,source:String,destination:String)->Result<(),String>{
    check_editor_path(&state,&session_id,&source)?;
    state.sessions.remote(&session_id)?.rename(&source,&destination).await
}
#[tauri::command]
async fn cloud_login_start(state:State<'_,AppState>,base:String)->Result<(),String>{
    let login=state.cloud_login.clone();let vault=state.vault.clone();let config_path=state.config_path.clone();let config_lock=state.config_lock.clone();
    tauri::async_runtime::spawn_blocking(move||{
        if {let _guard=config_lock.lock().map_err(|e|e.to_string())?;origamishell_core::load_config(&config_path)?.cloud_quantum_required}{return Err("Le SSO navigateur ne peut pas garantir le mode post-quantique. Utilisez un mot de passe d’application déjà autorisé ou désactivez explicitement le mode obligatoire avant une nouvelle autorisation.".into())}
        if !vault.lock().map_err(|e|e.to_string())?.status().unlocked{return Err("Déverrouillez le coffre avant l’autorisation Nextcloud".into())}
        let mut pending=login.lock().map_err(|e|e.to_string())?;
        *pending=Some(cloud::begin_login(&base)?);Ok(())
    }).await.map_err(|e|e.to_string())?
}
#[derive(serde::Serialize)]
struct CloudLoginStatus{pending:bool,url:Option<String>,username:Option<String>}
#[tauri::command]
async fn cloud_login_poll(state:State<'_,AppState>)->Result<CloudLoginStatus,String>{
    let login=state.cloud_login.clone();let vault=state.vault.clone();let config_path=state.config_path.clone();let config_lock=state.config_lock.clone();
    tauri::async_runtime::spawn_blocking(move||{
        let strict={let _guard=config_lock.lock().map_err(|e|e.to_string())?;origamishell_core::load_config(&config_path)?.cloud_quantum_required};
        let mut pending=login.lock().map_err(|e|e.to_string())?;
        if strict{*pending=None;return Err("Autorisation SSO annulée : mode post-quantique obligatoire.".into())}
        let flow=pending.as_ref().ok_or("Aucune autorisation en cours")?;
        match cloud::poll_login(flow){
            Ok(None)=>Ok(CloudLoginStatus{pending:true,url:None,username:None}),
            Ok(Some(credential))=>{
                *pending=None;
                vault.lock().map_err(|e|e.to_string())?.remember_nextcloud(&credential)?;
                Ok(CloudLoginStatus{pending:false,url:Some(credential.url.clone()),username:Some(credential.username.clone())})
            }
            Err(e)=>{*pending=None;Err(e)}
        }
    }).await.map_err(|e|e.to_string())?
}
#[tauri::command]
async fn cloud_login_cancel(state:State<'_,AppState>)->Result<(),String>{
    let login=state.cloud_login.clone();
    tauri::async_runtime::spawn_blocking(move||{*login.lock().map_err(|e|e.to_string())?=None;Ok(())}).await.map_err(|e|e.to_string())?
}
#[tauri::command]
async fn cloud_sync(window:tauri::Webview,state:State<'_,AppState>,password:String,phrase:String,resolution:Option<origamishell_core::sync::Resolution>)->Result<origamishell_core::sync::SyncResult,String>{
    if window.label()!="main"{return Err("Fenêtre de synchronisation non autorisée.".into())}
    if !state.editors.lock().map_err(|e|e.to_string())?.is_empty()||!state.sessions.is_empty()?||!state.rdp.is_empty()?||!state.vnc.is_empty()?||!state.transfers.lock().map_err(|e|e.to_string())?.is_empty(){
        return Err("Fermez toutes les sessions, éditeurs et transferts avant la synchronisation.".into())
    }
    *state.pending_restore.lock().map_err(|e|e.to_string())?=None;
    let service=state.backup.clone();let path=state.config_path.clone();let lock=state.config_lock.clone();let vault=state.vault.clone();
    tauri::async_runtime::spawn_blocking(move||{
        let _gate=service.operation_guard()?;
        origamishell_core::sync::run(&path,&lock,&vault,password,phrase,resolution)
    }).await.map_err(|e|e.to_string())?
}
#[tauri::command]
fn cloud_sync_remember(window:tauri::Webview,state:State<AppState>,phrase:String)->Result<(),String>{
    if window.label()!="main"{return Err("Fenêtre non autorisée.".into())}
    let _guard=state.config_lock.lock().map_err(|e|e.to_string())?;
    let config=origamishell_core::load_config(&state.config_path)?;
    if config.cloud_mode!="nextcloud"{return Err("Sélectionnez une destination Nextcloud.".into())}
    state.vault.lock().map_err(|e|e.to_string())?.remember_sync_phrase(&config.cloud_url,&config.cloud_username,phrase)
}
#[tauri::command]
async fn cloud_sync_auto(window:tauri::Webview,state:State<'_,AppState>,allow_pull:Option<bool>)->Result<origamishell_core::sync::SyncResult,String>{
    if window.label()!="main"{return Err("Fenêtre de synchronisation non autorisée.".into())}
    let allow_pull=allow_pull.unwrap_or(false);
    if allow_pull&&(!state.editors.lock().map_err(|e|e.to_string())?.is_empty()||!state.sessions.is_empty()?||!state.rdp.is_empty()?||!state.vnc.is_empty()?||!state.transfers.lock().map_err(|e|e.to_string())?.is_empty()){
        return Err("Synchronisation reportée : session, éditeur ou transfert ouvert.".into())
    }
    if state.pending_restore.lock().map_err(|e|e.to_string())?.is_some(){return Err("Synchronisation reportée : restauration préparée.".into())}
    let service=state.backup.clone();let path=state.config_path.clone();let lock=state.config_lock.clone();let vault=state.vault.clone();
    tauri::async_runtime::spawn_blocking(move||{
        let _gate=service.operation_guard()?;
        origamishell_core::sync::run_automatic(&path,&lock,&vault,allow_pull)
    }).await.map_err(|e|e.to_string())?
}
#[tauri::command]
async fn cloud_backup_folder(state:State<'_,AppState>,folder:String)->Result<cloud::BackupResult,String>{
    let service=state.backup.clone();
    tauri::async_runtime::spawn_blocking(move||service.manual_folder(folder)).await.map_err(|e|e.to_string())?
}
#[tauri::command]
fn cloud_backup_status(state:State<AppState>)->Result<origamishell_core::backup::BackupStatus,String>{state.backup.status()}
#[tauri::command]
async fn cloud_list_versions(state:State<'_,AppState>,password:String)->Result<Vec<cloud::ArchiveVersion>,String>{
    let service=state.backup.clone();
    tauri::async_runtime::spawn_blocking(move||service.list(password)).await.map_err(|e|e.to_string())?
}
#[tauri::command]
async fn cloud_prepare_restore_file(state:State<'_,AppState>,path:String,master:String)->Result<cloud::RestoreResult,String>{
    let pending=state.pending_restore.clone();
    *pending.lock().map_err(|e|e.to_string())?=None;
    let dir=state.config_path.parent().ok_or("Dossier de configuration introuvable")?.to_owned();
    tauri::async_runtime::spawn_blocking(move||{
        let data=cloud::read_folder_file(std::path::Path::new(&path))?;
        let prepared=Vault::restore_to_folder(&data,master,&dir)?;
        let folder=prepared.folder.to_string_lossy().into_owned();
        *pending.lock().map_err(|e|e.to_string())?=Some(prepared);
        Ok(cloud::RestoreResult{folder,config_dir:dir.to_string_lossy().into_owned()})
    }).await.map_err(|e|e.to_string())?
}
#[tauri::command]
async fn cloud_backup(state:State<'_,AppState>,url:String,username:String,password:String,remember:bool)->Result<cloud::BackupResult,String>{
    let service=state.backup.clone();
    tauri::async_runtime::spawn_blocking(move||service.manual_nextcloud(url,username,password,remember)).await.map_err(|e|e.to_string())?
}
#[tauri::command]
async fn cloud_prepare_restore(state:State<'_,AppState>,url:String,username:String,password:String,filename:String,master:String)->Result<cloud::RestoreResult,String>{
    let vault=state.vault.clone();let pending=state.pending_restore.clone();let config_path=state.config_path.clone();let config_lock=state.config_lock.clone();
    *pending.lock().map_err(|e|e.to_string())?=None;
    let dir=state.config_path.parent().ok_or("Dossier de configuration introuvable")?.to_owned();
    tauri::async_runtime::spawn_blocking(move||{
        let url=cloud::normalize_url(&url)?;
        let password=if password.is_empty(){vault.lock().map_err(|e|e.to_string())?.nextcloud_password(&url,&username)?.to_string()}else{password};
        let quantum_required={let _guard=config_lock.lock().map_err(|e|e.to_string())?;origamishell_core::load_config(&config_path)?.cloud_quantum_required};
        let credential=cloud::SavedCredential{url,username,password,quantum_required};
        let encrypted=cloud::download(&credential,&filename)?;
        let prepared=Vault::restore_to_folder(&encrypted,master,&dir)?;
        let folder=prepared.folder.to_string_lossy().into_owned();
        *pending.lock().map_err(|e|e.to_string())?=Some(prepared);
        Ok(cloud::RestoreResult{folder,config_dir:dir.to_string_lossy().into_owned()})
    }).await.map_err(|e|e.to_string())?
}
#[tauri::command]
fn cloud_apply_restore(state:State<AppState>)->Result<String,String>{
    let _backup_guard=state.backup.operation_guard()?;
    if !state.editors.lock().map_err(|e|e.to_string())?.is_empty(){return Err("Fermez tous les éditeurs avant de continuer.".into())}
    if !state.sessions.is_empty()?||!state.rdp.is_empty()?||!state.vnc.is_empty()?||!state.transfers.lock().map_err(|e|e.to_string())?.is_empty(){
        return Err("Fermez toutes les sessions et terminez les transferts avant la restauration.".into())
    }
    let _config_lock=state.config_lock.lock().map_err(|e|e.to_string())?;
    let mut pending=state.pending_restore.lock().map_err(|e|e.to_string())?;
    let prepared=pending.as_ref().ok_or("Aucune sauvegarde vérifiée à restaurer")?;
    let result=state.vault.lock().map_err(|e|e.to_string())?.apply_restore(&state.config_path,prepared)?;
    *pending=None;
    Ok(result.to_string_lossy().into_owned())
}
#[tauri::command]
fn cloud_forget(state:State<AppState>)->Result<(),String>{
    state.vault.lock().map_err(|e|e.to_string())?.remove("origami-nextcloud-v1")
}
#[tauri::command]
async fn sftp_read_text(state:State<'_,AppState>,session_id:String,path:String)->Result<remote::TextFile,String>{
    let control=state.sessions.remote(&session_id)?;
    let conn=control.sftp().await?;
    let result=tokio::time::timeout(std::time::Duration::from_secs(30),remote::read_text(&conn.client,&path)).await.map_err(|_|"Délai SFTP dépassé".to_string())?;
    conn.finish().await;result
}
#[tauri::command]
async fn sftp_save_text(state:State<'_,AppState>,session_id:String,path:String,revision:String,text:String)->Result<remote::SavedText,String>{
    let control=state.sessions.remote(&session_id)?;
    let conn=control.sftp().await?;
    let result=tokio::time::timeout(std::time::Duration::from_secs(30),remote::save_text(&conn.client,&path,&revision,&text)).await.map_err(|_|"Délai SFTP dépassé ; vérifiez le fichier distant".to_string())?;
    conn.finish().await;result
}
#[tauri::command]
async fn remote_exec(state:State<'_,AppState>,session_id:String,command:String)->Result<remote::CommandResult,String>{
    state.sessions.remote(&session_id)?.exec(&command).await
}
#[tauri::command]
async fn remote_monitor(state:State<'_,AppState>,session_id:String)->Result<remote::CommandResult,String>{
    state.sessions.remote(&session_id)?.exec(remote::MONITOR_COMMAND).await
}
#[tauri::command]
fn autostart_status()->Result<bool,String>{desktop::autostart_enabled()}
#[tauri::command]
fn autostart_set(enabled:bool)->Result<bool,String>{desktop::autostart_set(enabled)}
#[tauri::command]
async fn update_check()->Result<updates::UpdateStatus,String>{
    tauri::async_runtime::spawn_blocking(updates::check).await.map_err(|e|e.to_string())?
}
#[tauri::command]
async fn update_apply(state:State<'_,AppState>,tag:String,kind:String,destination:Option<String>,install:bool,progress:Channel<updates::Progress>)->Result<updates::Installed,String>{
    let lock=state.update_lock.clone();
    let restart_path=state.update_restart_path.clone();
    tauri::async_runtime::spawn_blocking(move||{
        let _guard=lock.try_lock().map_err(|_|"Une mise à jour est déjà en cours".to_string())?;
        let dest=destination.as_deref().map(std::path::Path::new);
        let result=updates::apply(&tag,&kind,dest,install,|event|progress.send(event).is_ok())?;
        if result.installed {
            *restart_path.lock().map_err(|e|e.to_string())?=Some(PathBuf::from(&result.path));
        }
        Ok(result)
    }).await.map_err(|e|e.to_string())?
}
#[tauri::command]
async fn update_open_deb(tag:String,path:String)->Result<(),String>{
    tauri::async_runtime::spawn_blocking(move||updates::open_deb(&tag,std::path::Path::new(&path))).await.map_err(|e|e.to_string())?
}
#[tauri::command]
async fn update_open_windows(app:tauri::AppHandle,tag:String,path:String)->Result<(),String>{
    tauri::async_runtime::spawn_blocking(move||{
    let state=app.state::<AppState>();
    let _backup_guard=state.backup.operation_guard()?;
    let _guard=state.update_lock.try_lock().map_err(|_|"Une mise à jour est déjà en cours".to_string())?;
    if !state.editors.lock().map_err(|e|e.to_string())?.is_empty()||!state.sessions.is_empty()?||!state.rdp.is_empty()?||!state.vnc.is_empty()?||!state.transfers.lock().map_err(|e|e.to_string())?.is_empty(){return Err("Fermez les sessions et les éditeurs avant de lancer l’installateur.".into())}
    updates::open_windows(&tag,std::path::Path::new(&path))?;
    if let Ok(mut v)=state.vault.lock(){v.lock();}
    app.exit(0);Ok(())
    }).await.map_err(|e|e.to_string())?
}
#[tauri::command]
fn update_restart(app:tauri::AppHandle,state:State<AppState>)->Result<(),String>{
    let _backup_guard=state.backup.operation_guard()?;
    if !state.editors.lock().map_err(|e|e.to_string())?.is_empty(){return Err("Fermez tous les éditeurs avant de continuer.".into())}
    let _guard=state.update_lock.try_lock().map_err(|_|"Une mise à jour est déjà en cours".to_string())?;
    if !state.transfers.lock().map_err(|e|e.to_string())?.is_empty(){
        return Err("Attendez la fin des transferts SFTP avant de redémarrer.".into())
    }
    let path=state.update_restart_path.lock().map_err(|e|e.to_string())?.clone().ok_or("Aucune installation confirmée")?;
    if !path.is_absolute()||!path.is_file(){return Err("Nouvel exécutable introuvable".into())}
    // Relaunch the installed pathname, not /proc/self/exe (which may be the old inode).
    let mut command=std::process::Command::new(path);
    if std::env::var_os("APPIMAGE").is_some(){
        for name in ["APPIMAGE","APPDIR","OWD","ARGV0","LD_LIBRARY_PATH","LD_PRELOAD"]{command.env_remove(name);}
    }
    command.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().map_err(|e|format!("Relance impossible : {e}"))?;
    state.sessions.close_all(); state.rdp.close_all(); state.vnc.close_all();
    if let Ok(mut vault)=state.vault.lock(){vault.lock();}
    app.exit(0);
    Ok(())
}
// Give generate_handler! an explicit Invoke<Wry> signature through its Fn
// bound. Only the local application and editor webviews may reach commands.
fn trusted_invoke_handler(
    handler: impl Fn(tauri::ipc::Invoke<tauri::Wry>) -> bool + Send + Sync + 'static,
) -> impl Fn(tauri::ipc::Invoke<tauri::Wry>) -> bool + Send + Sync + 'static {
    move |invoke: tauri::ipc::Invoke<tauri::Wry>| {
        if !origamishell_core::web_target::trusted_app_label(invoke.message.webview_ref().label()) {
            return false;
        }
        handler(invoke)
    }
}

fn main() {
    if let Some(code) = origamishell_core::auth::askpass_exit_code() { std::process::exit(code); }
    tauri::Builder::default()
        .manage(admin_web::AuthSessions::default())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let config_path = app.path().app_config_dir()?.join("config.json");
            let mut initial_vault=Vault::new(config_path.with_file_name("vault.json"));
            if let Ok(config)=origamishell_core::load_config(&config_path){let _=initial_vault.set_idle_minutes(config.vault_idle_minutes);}
            let vault=Arc::new(Mutex::new(initial_vault));
            let startup=vault.clone();
            std::thread::spawn(move||{if let Ok(mut v)=startup.lock(){let _=v.unlock_from_keyring();}});
            let weak=Arc::downgrade(&vault);
            std::thread::spawn(move||loop{
                std::thread::sleep(std::time::Duration::from_secs(10));
                let Some(v)=weak.upgrade() else{break;};
                if let Ok(mut guard)=v.lock(){guard.expire();};
            });
            let config_lock=Arc::new(Mutex::new(()));
            let backup=Arc::new(BackupService::new(config_path.clone(),config_lock.clone(),vault.clone()));
            backup.start();
            app.manage(AppState { editors: Mutex::new(HashMap::new()), sessions: Sessions::default(), rdp: rdp::RdpSessions::default(), vnc: origamishell_core::vnc::Sessions::default(), config_path, config_lock, backup, vault, transfers: Mutex::new(HashMap::new()), update_lock: Arc::new(Mutex::new(())), update_restart_path: Arc::new(Mutex::new(None)), pending_restore: Arc::new(Mutex::new(None)), cloud_login: Arc::new(Mutex::new(None)) });
            Ok(())
        })
        .invoke_handler(trusted_invoke_handler(tauri::generate_handler![load_config, save_config, session_open, session_auth_reply, session_write, session_resize, session_close, ssh_replace_host_key, dependency_status, vnc_engine, vnc_open, vnc_viewport, vnc_close, rdp_engine, rdp_open, rdp_viewport, rdp_send_shortcut, rdp_close, vault_status, vault_create, vault_unlock, vault_remember, vault_lock, vault_list, vault_put, vault_remove, vault_reveal, vault_key_passphrase, vault_insert_password, local_list, local_drop_entries, sftp_check_upload, local_mkdir, transfer_cancel, sftp_transfer, scp_transfer, sftp_list, sftp_download, sftp_upload, sftp_mkdir, sftp_create_file, editor_open, editor_context, sftp_remove, sftp_rename, cloud_login_start, cloud_login_poll, cloud_login_cancel, cloud_sync, cloud_sync_auto, cloud_sync_remember, cloud_backup_folder, cloud_backup_status, cloud_list_versions, cloud_prepare_restore_file, cloud_backup, cloud_prepare_restore, cloud_apply_restore, cloud_forget, sftp_read_text, sftp_save_text, remote_exec, remote_monitor, autostart_status, autostart_set, update_check, update_apply, update_open_deb, update_open_windows, update_restart, admin_web::web_open, admin_web::web_login, admin_web::web_focus, admin_web::web_viewport, admin_web::web_close, admin_web::web_external]))
        .on_window_event(|window, event| {
            let state=window.state::<AppState>();
            if window.label().starts_with("editor-"){
                if matches!(event,tauri::WindowEvent::Destroyed){if let Ok(mut editors)=state.editors.lock(){editors.remove(window.label());}}
                return;
            }
            if window.label()!="main"{return}
            if let tauri::WindowEvent::CloseRequested{api,..}=event{
                if let Ok(editors)=state.editors.lock(){if let Some(label)=editors.keys().next(){api.prevent_close();if let Some(editor)=window.app_handle().get_webview_window(label){let _=editor.set_focus();}return;}}
            }
            if matches!(event, tauri::WindowEvent::Destroyed) { admin_web::close_all(window.app_handle()); state.sessions.close_all(); state.rdp.close_all(); state.vnc.close_all(); if let Ok(map)=state.transfers.lock(){for flag in map.values(){flag.store(true,Ordering::Relaxed);}} if let Ok(mut v)=state.vault.lock(){v.lock();}; }
        })
        .run(tauri::generate_context!())
        .expect("OrigamiShell: lancement impossible");
}
