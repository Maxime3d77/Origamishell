use origamishell_core::{Config, SessionRequest, Sessions, TerminalEvent};
use tauri::{ipc::Channel, Manager, State};
use std::{path::PathBuf, sync::{Arc, Mutex}};
use origamishell_core::vault::{Vault, VaultStatus, Secret, SecretInfo};

struct AppState { sessions: Sessions, config_path: PathBuf, config_lock: Mutex<()>, vault: Arc<Mutex<Vault>> }
#[tauri::command]
fn load_config(state: State<AppState>) -> Result<Config, String> {
    let _guard = state.config_lock.lock().map_err(|e| e.to_string())?;
    origamishell_core::load_config(&state.config_path)
}
#[tauri::command]
fn save_config(state: State<AppState>, config: Config) -> Result<(), String> {
    let _guard = state.config_lock.lock().map_err(|e| e.to_string())?;
    origamishell_core::save_config(&state.config_path, &config)
}
#[tauri::command]
fn session_open(state: State<AppState>, request: SessionRequest, output: Channel<TerminalEvent>) -> Result<(), String> {
    state.sessions.open(request, move |event| { let _ = output.send(event); })
}
#[tauri::command]
async fn session_write(state: State<'_, AppState>, id: String, data: String) -> Result<(), String> {
    let sessions = state.sessions.clone();
    tauri::async_runtime::spawn_blocking(move || sessions.write(&id, &data)).await.map_err(|e| e.to_string())?
}
#[tauri::command]
fn session_resize(state: State<AppState>, id: String, rows: u16, cols: u16) -> Result<(), String> { state.sessions.resize(&id, rows, cols) }
#[tauri::command]
fn session_close(state: State<AppState>, id: String) -> Result<(), String> { state.sessions.close(&id) }
#[tauri::command]
fn vault_status(state: State<AppState>) -> Result<VaultStatus,String> { Ok(state.vault.lock().map_err(|e|e.to_string())?.status()) }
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
async fn vault_insert_password(state: State<'_, AppState>, id: String, session_id: String) -> Result<(),String> {
    let password=state.vault.lock().map_err(|e|e.to_string())?.password(&id)?;
    let sessions=state.sessions.clone();
    tauri::async_runtime::spawn_blocking(move||sessions.write(&session_id,&password)).await.map_err(|e|e.to_string())?
}
fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let config_path = app.path().app_config_dir()?.join("config.json");
            let vault=Arc::new(Mutex::new(Vault::new(config_path.with_file_name("vault.json"))));
            let weak=Arc::downgrade(&vault);
            std::thread::spawn(move||loop{
                std::thread::sleep(std::time::Duration::from_secs(10));
                let Some(v)=weak.upgrade() else{break;};
                if let Ok(mut guard)=v.lock(){guard.expire();};
            });
            app.manage(AppState { sessions: Sessions::default(), config_path, config_lock: Mutex::new(()), vault });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![load_config, save_config, session_open, session_write, session_resize, session_close, vault_status, vault_create, vault_unlock, vault_lock, vault_list, vault_put, vault_remove, vault_reveal, vault_insert_password])
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::Destroyed) { let state=window.state::<AppState>(); state.sessions.close_all(); if let Ok(mut v)=state.vault.lock(){v.lock();}; }
        })
        .run(tauri::generate_context!())
        .expect("OrigamiShell: lancement impossible");
}
