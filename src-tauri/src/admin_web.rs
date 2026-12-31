//! Dedicated unprivileged administration views, native window or child tab.
//! Both share the same HTTPS navigation/permission restrictions.
use origamishell_core::{web_target,web_login as login,Host};
use tauri::{ipc::Channel,Manager,WebviewUrl,Webview,WebviewBuilder,WebviewWindowBuilder,AppHandle,PhysicalPosition,PhysicalSize,Rect};
use tauri::webview::{NewWindowResponse,PermissionResponse,PageLoadEvent,PageLoadPayload};
use serde::Serialize;
use std::{collections::HashMap,sync::{Arc,Mutex,atomic::{AtomicBool,Ordering}}};
mod tls;

#[derive(Clone,Serialize)]
#[serde(tag="type",rename_all="snake_case")]
pub enum WebEvent{Closed,NavigationBlocked,PageLoading,PageReady,Certificate{sha256:String,accepted:bool}}

#[derive(Default)]
pub struct AuthSessions(Mutex<HashMap<String,Arc<AuthSession>>>);
struct AuthSession{
    host:Host,
    ready:Arc<AtomicBool>,
    tls_rejected:Arc<AtomicBool>,
    busy:AtomicBool,
    automatic_attempted:AtomicBool,
}
impl AuthSessions{
    fn remove(&self,label:&str){if let Ok(mut map)=self.0.lock(){map.remove(label);}}
}
struct Busy<'a>(&'a AtomicBool);
impl Drop for Busy<'_>{fn drop(&mut self){self.0.store(false,Ordering::Release);}}

fn verify_saved(app:&AppHandle,host:&Host)->Result<(),String>{
    let state=app.state::<super::AppState>();
    let _guard=state.config_lock.lock().map_err(|_|"Configuration indisponible.")?;
    verify_saved_config(&state,host)
}
fn verify_saved_config(state:&super::AppState,host:&Host)->Result<(),String>{
    let config=origamishell_core::load_config(&state.config_path)?;
    if !config.hosts.iter().any(|saved|login::same_binding(host,saved)){
        return Err("Association du coffre modifiée ou absente : enregistrez puis reconnectez le profil.".into())
    }
    Ok(())
}
fn page_event(origin:&tauri::Url,ready:&AtomicBool,registered:bool,output:&Channel<WebEvent>,payload:PageLoadPayload<'_>){
    let loaded=matches!(payload.event(),PageLoadEvent::Finished)&&web_target::allows_navigation(origin,payload.url());
    ready.store(loaded,Ordering::Release);
    if registered{let _=output.send(if loaded{WebEvent::PageReady}else{WebEvent::PageLoading});}
}

fn main_only(view:&Webview)->Result<(),String>{
    // Check the webview label, never its parent window label: an untrusted
    // administration child and the trusted UI can share the main window.
    if view.label()!="main"||view.window().label()!="main"{return Err("Fenêtre d’administration non autorisée.".into())}
    Ok(())
}
#[tauri::command]
pub async fn web_open(window:Webview,app:AppHandle,id:String,host:Host,output:Channel<WebEvent>)->Result<(),String>{
    main_only(&window)?;
    let url=web_target::target(&host)?;
    let label=web_target::window_label(&id)?;
    let registered=!host.credential_id.is_empty();
    if registered{verify_saved(&app,&host)?;}
    let ready=Arc::new(AtomicBool::new(false));
    let rejected=Arc::new(AtomicBool::new(false));
    let page_ready=ready.clone();
    let page_origin=url.clone();
    let page_output=output.clone();
    if app.get_webview(&label).is_some(){return Err("Cette vue existe déjà.".into())}
    let origin=url.clone();
    let nav_output=output.clone();
    // Start with an inert blank document and no network traffic. It is allowed
    // only during bootstrap; install native TLS handling before the real URL.
    let boot=Arc::new(AtomicBool::new(true));
    let nav_boot=boot.clone();
    let nav_ready=ready.clone();
    let blank=tauri::Url::parse("about:blank").map_err(|e|e.to_string())?;
    let navigate=move |next:&tauri::Url|{
        let allowed=(nav_boot.load(Ordering::Acquire)&&next.as_str()=="about:blank")||
            web_target::allows_navigation(&origin,next);
        if allowed{nav_ready.store(false,Ordering::Release);}else{let _=nav_output.send(WebEvent::NavigationBlocked);}
        allowed
    };
    let profile=tls::SessionProfile::new()?;
    let browser:Webview=if host.web_embedded {
        // Start with a single-pixel child, no automatic focus, then hide it.
        // Only a subsequent trusted viewport command can reveal the content.
        let parent=window.window();
        let builder:WebviewBuilder<tauri::Wry>=WebviewBuilder::new(&label,WebviewUrl::External(blank))
            .incognito(true).focused(false).devtools(false).disable_drag_drop_handler().general_autofill_enabled(false)
            .on_navigation(navigate)
            .on_page_load(move |_,payload|page_event(&page_origin,&page_ready,registered,&page_output,payload))
            .on_new_window(|_,_|NewWindowResponse::Deny)
            .on_download(|_,_|false)
            .on_permission_request(|_,_|PermissionResponse::Deny);
        #[cfg(windows)]
        let builder=builder.data_directory(profile.directory());
        let browser=parent.add_child(builder,PhysicalPosition::new(0i32,0i32),PhysicalSize::new(1u32,1u32))
            .map_err(|e|format!("Navigateur en onglet indisponible : {e}"))?;
        if let Err(e)=browser.hide(){let _=browser.close();return Err(format!("Impossible de masquer la vue : {e}"))}
        browser
    }else{
        let builder=WebviewWindowBuilder::new(&app,&label,WebviewUrl::External(blank))
            .title(format!("OrigamiShell · {}",url.origin().ascii_serialization()))
            .inner_size(1180.0,780.0).min_inner_size(640.0,480.0).center().visible(false)
            .incognito(true).devtools(false).disable_drag_drop_handler().general_autofill_enabled(false)
            .on_navigation(navigate)
            .on_page_load(move |_,payload|page_event(&page_origin,&page_ready,registered,&page_output,payload))
            .on_new_window(|_,_|NewWindowResponse::Deny)
            .on_download(|_,_|false)
            .on_permission_request(|_,_|PermissionResponse::Deny);
        #[cfg(windows)]
        let builder=builder.data_directory(profile.directory());
        let browser=builder.build().map_err(|e|format!("Navigateur natif indisponible : {e}"))?;
        let close_output=output.clone();
        let close_app=app.clone();let close_label=label.clone();
        browser.on_window_event(move |event|{
            if matches!(event,tauri::WindowEvent::Destroyed){
                close_app.state::<AuthSessions>().remove(&close_label);
                let _=close_output.send(WebEvent::Closed);
            }
        });
        browser.as_ref().clone()
    };
    let prepared=tls::prepare(&browser,url.clone(),host.web_certificate_sha256.clone(),output,profile,rejected.clone()).await;
    if let Err(e)=prepared{close_browser(&browser);return Err(e)}
    if app.get_webview("main").is_none()||app.get_webview(&label).is_none(){close_browser(&browser);return Err("Fenêtre principale ou vue fermée.".into())}
    if registered{
        let auth=app.state::<AuthSessions>();
        let mut map=auth.0.lock().map_err(|_|"Gestion des sessions HTTPS indisponible.")?;
        map.insert(label.clone(),Arc::new(AuthSession{host:host.clone(),ready,tls_rejected:rejected,busy:AtomicBool::new(false),automatic_attempted:AtomicBool::new(false)}));
    }
    boot.store(false,Ordering::Release);
    if let Err(e)=browser.navigate(url){app.state::<AuthSessions>().remove(&label);close_browser(&browser);return Err(e.to_string())}
    if !host.web_embedded{
        if let Err(e)=browser.window().show(){app.state::<AuthSessions>().remove(&label);close_browser(&browser);return Err(e.to_string())}
    }
    Ok(())
}
fn close_browser(browser:&Webview){
    if browser.window().label()=="main"{let _=browser.hide();let _=browser.close();}
    else{let _=browser.window().close();}
}

/// Only the trusted main UI may request filling an already-open registered
/// session. Never accept a credential ID, URL, selector or script over IPC.
#[tauri::command]
pub async fn web_login(window:Webview,app:AppHandle,id:String,automatic:bool)->Result<String,String>{
    main_only(&window)?;
    let label=web_target::window_label(&id)?;
    let session={
        let state=app.state::<AuthSessions>();
        let map=state.0.lock().map_err(|_|"Gestion HTTPS indisponible.")?;
        map.get(&label).cloned().ok_or("Session HTTPS sans compte du coffre.")?
    };
    if session.busy.swap(true,Ordering::AcqRel){return Err("Remplissage HTTPS déjà en cours.".into())}
    let _busy=Busy(&session.busy);
    if automatic&&(!session.host.web_auto_login||session.automatic_attempted.swap(true,Ordering::AcqRel)){
        return Err("Tentative automatique non autorisée ou déjà effectuée.".into())
    }
    if !session.ready.load(Ordering::Acquire)||session.tls_rejected.load(Ordering::Acquire){
        return Err("Page HTTPS non prête ou certificat refusé ; reconnectez si nécessaire.".into())
    }
    let browser=app.get_webview(&label).ok_or("Vue HTTPS fermée.")?;
    let expected=web_target::target(&session.host)?;
    if !web_target::allows_navigation(&expected,&browser.url().map_err(|_|"Adresse HTTPS indisponible.")?){
        return Err("Origine HTTPS inattendue ; aucun identifiant envoyé.".into())
    }
    let (tx,rx)=tokio::sync::oneshot::channel();
    {
        let state=app.state::<super::AppState>();
        let _config_guard=state.config_lock.lock().map_err(|_|"Configuration indisponible.")?;
        verify_saved_config(&state,&session.host)?;
        let mut vault=state.vault.lock().map_err(|_|"Coffre indisponible.")?;
        let password=vault.web_password(&session.host.credential_id,&session.host.username)?;
        let script=login::login_script(&session.host,&password,automatic)?;
        if !session.ready.load(Ordering::Acquire)||session.tls_rejected.load(Ordering::Acquire)||
            app.get_webview(&label).is_none(){return Err("Vue ou confiance TLS modifiée.".into())}
        let tx=Mutex::new(Some(tx));
        // The browser receives a single JSON-escaped script. Do not log either
        // the script or arbitrary evaluation output from untrusted page code.
        browser.eval_with_callback(script.to_string(),move |result|{
            let status=match result.as_str(){
                "\"filled\""=>"filled","\"submitted\""=>"submitted","\"no_form\""=>"no_form",
                "\"unsafe_form\""=>"unsafe_form","\"occupied\""=>"occupied",_=>"unavailable",
            };
            if let Ok(mut slot)=tx.lock(){if let Some(tx)=slot.take(){let _=tx.send(status.to_owned());}}
        }).map_err(|_|"Remplissage natif indisponible.")?;
    }
    tokio::time::timeout(std::time::Duration::from_secs(8),rx).await
        .map_err(|_|"Réponse du formulaire expirée ; ne relancez pas sans vérifier la page.")?
        .map_err(|_|"Réponse du formulaire indisponible.".into())
}

#[tauri::command]
pub fn web_viewport(window:Webview,app:AppHandle,id:String,rect:web_target::Viewport)->Result<(),String>{
    main_only(&window)?;
    let browser=app.get_webview(&web_target::window_label(&id)?).ok_or("Vue fermée.")?;
    if browser.window().label()!="main"{return Err("Vue intégrée requise.".into())}
    let size=window.window().inner_size().map_err(|e|e.to_string())?;
    if let Some((x,y,width,height))=rect.clipped(size.width,size.height){
        let bounds=Rect{position:PhysicalPosition::new(x,y).into(),size:PhysicalSize::new(width,height).into()};
        if let Err(e)=browser.set_bounds(bounds){let _=browser.hide();return Err(e.to_string())}
        if let Err(e)=browser.show(){let _=browser.hide();return Err(e.to_string())}
    }else{browser.hide().map_err(|e|e.to_string())?;}
    Ok(())
}
#[tauri::command]
pub fn web_focus(window:Webview,app:AppHandle,id:String)->Result<(),String>{
    main_only(&window)?;
    let label=web_target::window_label(&id)?;
    if let Some(browser)=app.get_webview_window(&label){
        browser.unminimize().map_err(|e|e.to_string())?;
        return browser.set_focus().map_err(|e|e.to_string())
    }
    let browser=app.get_webview(&label).ok_or("Vue fermée.")?;
    if browser.window().label()!="main"{return Err("Vue intégrée requise.".into())}
    // Focusing must never reveal an inactive pane.
    browser.set_focus().map_err(|e|e.to_string())
}
#[tauri::command]
pub fn web_close(window:Webview,app:AppHandle,id:String)->Result<(),String>{
    main_only(&window)?;
    let label=web_target::window_label(&id)?;
    app.state::<AuthSessions>().remove(&label);
    if let Some(browser)=app.get_webview_window(&label){
        return browser.close().map_err(|e|e.to_string())
    }
    if let Some(browser)=app.get_webview(&label){
        if browser.window().label()!="main"{return Err("Vue intégrée requise.".into())}
        let _=browser.hide();
        browser.close().map_err(|e|e.to_string())?;
    }
    Ok(())
}
#[tauri::command]
pub fn web_external(window:Webview,host:Host)->Result<(),String>{
    main_only(&window)?;
    let url=web_target::target(&host)?;
    origamishell_core::platform::open_browser(url.as_str())
}
pub fn close_all(app:&AppHandle){
    if let Ok(mut map)=app.state::<AuthSessions>().0.lock(){map.clear();}
    for (label,browser) in app.webview_windows(){
        if label.starts_with("admin-web-"){let _=browser.close();}
    }
    // Main destruction closes its child webviews; handle any lingering handles.
    for (label,browser) in app.webviews(){
        if label.starts_with("admin-web-")&&browser.window().label()=="main"{let _=browser.close();}
    }
}
