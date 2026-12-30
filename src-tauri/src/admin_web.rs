//! Dedicated unprivileged administration views, native window or child tab.
//! Both share the same HTTPS navigation/permission restrictions.
use origamishell_core::{web_target,Host};
use tauri::{ipc::Channel,Manager,WebviewUrl,Webview,WebviewBuilder,WebviewWindowBuilder,AppHandle,PhysicalPosition,PhysicalSize,Rect};
use tauri::webview::{NewWindowResponse,PermissionResponse};
use serde::Serialize;
use std::sync::{Arc,atomic::{AtomicBool,Ordering}};
mod tls;

#[derive(Clone,Serialize)]
#[serde(tag="type",rename_all="snake_case")]
pub enum WebEvent{Closed,NavigationBlocked,Certificate{sha256:String,accepted:bool}}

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
    if app.get_webview(&label).is_some(){return Err("Cette vue existe déjà.".into())}
    let origin=url.clone();
    let nav_output=output.clone();
    // Start with an inert blank document and no network traffic. It is allowed
    // only during bootstrap; install native TLS handling before the real URL.
    let boot=Arc::new(AtomicBool::new(true));
    let nav_boot=boot.clone();
    let blank=tauri::Url::parse("about:blank").map_err(|e|e.to_string())?;
    let navigate=move |next:&tauri::Url|{
        let allowed=(nav_boot.load(Ordering::Acquire)&&next.as_str()=="about:blank")||
            web_target::allows_navigation(&origin,next);
        if !allowed{let _=nav_output.send(WebEvent::NavigationBlocked);}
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
            .on_new_window(|_,_|NewWindowResponse::Deny)
            .on_download(|_,_|false)
            .on_permission_request(|_,_|PermissionResponse::Deny);
        #[cfg(windows)]
        let builder=builder.data_directory(profile.directory());
        let browser=builder.build().map_err(|e|format!("Navigateur natif indisponible : {e}"))?;
        let close_output=output.clone();
        browser.on_window_event(move |event|{
            if matches!(event,tauri::WindowEvent::Destroyed){let _=close_output.send(WebEvent::Closed);}
        });
        browser.as_ref().clone()
    };
    let prepared=tls::prepare(&browser,url.clone(),host.web_certificate_sha256,output,profile).await;
    if let Err(e)=prepared{close_browser(&browser);return Err(e)}
    if app.get_webview("main").is_none(){close_browser(&browser);return Err("Fenêtre principale fermée.".into())}
    boot.store(false,Ordering::Release);
    if let Err(e)=browser.navigate(url){close_browser(&browser);return Err(e.to_string())}
    if !host.web_embedded{
        if let Err(e)=browser.window().show(){close_browser(&browser);return Err(e.to_string())}
    }
    Ok(())
}
fn close_browser(browser:&Webview){
    if browser.window().label()=="main"{let _=browser.hide();let _=browser.close();}
    else{let _=browser.window().close();}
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
    for (label,browser) in app.webview_windows(){
        if label.starts_with("admin-web-"){let _=browser.close();}
    }
    // Main destruction closes its child webviews; handle any lingering handles.
    for (label,browser) in app.webviews(){
        if label.starts_with("admin-web-")&&browser.window().label()=="main"{let _=browser.close();}
    }
}
