//! Native administration browser in a separate, unprivileged window.
//! No application commands, remote capabilities, automatic login or TLS bypass.
use origamishell_core::{web_target,Host};
use tauri::{ipc::Channel,Manager,WebviewUrl,WebviewWindow,WebviewWindowBuilder,AppHandle};
use tauri::webview::{NewWindowResponse,PermissionResponse};
use serde::Serialize;

#[derive(Clone,Serialize)]
#[serde(tag="type",rename_all="snake_case")]
pub enum WebEvent{Closed,NavigationBlocked}

fn main_only(window:&WebviewWindow)->Result<(),String>{
    if window.label()!="main"{return Err("Fenêtre d’administration non autorisée.".into())}
    Ok(())
}
#[tauri::command]
pub async fn web_open(window:WebviewWindow,app:AppHandle,id:String,host:Host,output:Channel<WebEvent>)->Result<(),String>{
    main_only(&window)?;
    let url=web_target::target(&host)?;
    let label=web_target::window_label(&id)?;
    if app.get_webview_window(&label).is_some(){return Err("Cette fenêtre existe déjà.".into())}
    let origin=url.clone();
    let nav_output=output.clone();
    let browser=WebviewWindowBuilder::new(&app,&label,WebviewUrl::External(url.clone()))
        // The title contains the configured origin, not untrusted document titles.
        .title(format!("OrigamiShell · {}",url.origin().ascii_serialization()))
        .inner_size(1180.0,780.0)
        .min_inner_size(640.0,480.0)
        .center()
        .incognito(true)
        .devtools(false)
        .on_navigation(move |next|{
            let allowed=web_target::allows_navigation(&origin,next);
            if !allowed{let _=nav_output.send(WebEvent::NavigationBlocked);}
            allowed
        })
        .on_new_window(|_,_|NewWindowResponse::Deny)
        .on_download(|_,_|false)
        .on_permission_request(|_,_|PermissionResponse::Deny)
        .build().map_err(|e|format!("Navigateur natif indisponible : {e}"))?;
    browser.on_window_event(move |event|{
        if matches!(event,tauri::WindowEvent::Destroyed){let _=output.send(WebEvent::Closed);}
    });
    // A close request may have raced the asynchronous native window creation.
    if app.get_webview_window("main").is_none(){let _=browser.close();return Err("Fenêtre principale fermée.".into())}
    Ok(())
}
#[tauri::command]
pub fn web_focus(window:WebviewWindow,app:AppHandle,id:String)->Result<(),String>{
    main_only(&window)?;
    let browser=app.get_webview_window(&web_target::window_label(&id)?).ok_or("Fenêtre fermée.")?;
    browser.unminimize().map_err(|e|e.to_string())?;
    browser.set_focus().map_err(|e|e.to_string())
}
#[tauri::command]
pub fn web_close(window:WebviewWindow,app:AppHandle,id:String)->Result<(),String>{
    main_only(&window)?;
    if let Some(browser)=app.get_webview_window(&web_target::window_label(&id)?){
        browser.close().map_err(|e|e.to_string())?;
    }
    Ok(())
}
#[tauri::command]
pub fn web_external(window:WebviewWindow,host:Host)->Result<(),String>{
    main_only(&window)?;
    let url=web_target::target(&host)?;
    origamishell_core::platform::open_browser(url.as_str())
}
pub fn close_all(app:&AppHandle){
    for (label,browser) in app.webview_windows(){
        if label.starts_with("admin-web-"){let _=browser.close();}
    }
}
