//! Native TLS exception handling. No global browser flags, system trust
//! changes, TLS proxy or network probe: the actual failing handshake provides
//! the leaf certificate. A saved fingerprint is an exception, not PKI pinning.
use super::WebEvent;
use std::sync::{Arc,atomic::{AtomicBool,Ordering}};
use origamishell_core::web_target;
use tauri::{ipc::Channel,webview::PlatformWebview,Url,Webview};

/// A fresh Windows user data directory separates the native TLS exception
/// cache from all other sessions (including the trusted app).
#[cfg(windows)]
pub struct SessionProfile(tempfile::TempDir);
#[cfg(not(windows))]
pub struct SessionProfile;
impl SessionProfile{
    pub fn new()->Result<Self,String>{
        #[cfg(windows)]
        {tempfile::Builder::new().prefix("origamishell-web-").tempdir().map(Self).map_err(|e|format!("Profil navigateur temporaire indisponible : {e}"))}
        #[cfg(not(windows))]
        {Ok(Self)}
    }
    #[cfg(windows)]
    pub fn directory(&self)->std::path::PathBuf{self.0.path().to_path_buf()}
}

pub async fn prepare(browser:&Webview,origin:Url,pin:String,output:Channel<WebEvent>,profile:SessionProfile,rejected:Arc<AtomicBool>)->Result<(),String>{
    let (tx,rx)=tokio::sync::oneshot::channel();
    browser.with_webview(move |native|{
        let result=install(native,origin,pin,output,profile,rejected);
        let _=tx.send(result);
    }).map_err(|e|e.to_string())?;
    // Do not navigate until the main-thread callback confirmed installation.
    tokio::time::timeout(std::time::Duration::from_secs(10),rx).await
        .map_err(|_|"Initialisation TLS du navigateur expirée.".to_owned())?
        .map_err(|_|"Initialisation TLS du navigateur interrompue.".to_owned())?
}

#[cfg(target_os="linux")]
fn install(native:PlatformWebview,origin:Url,pin:String,output:Channel<WebEvent>,_profile:SessionProfile,rejected:Arc<AtomicBool>)->Result<(),String>{
    use gio::prelude::TlsCertificateExt;
    use webkit2gtk::{WebContextExt,WebViewExt,TLSErrorsPolicy};
    let view=native.inner();
    let context=view.context().ok_or("Contexte TLS WebKitGTK absent.")?;
    // Wry creates a separate ephemeral WebContext for each incognito view.
    if !context.is_ephemeral(){return Err("Contexte WebKitGTK privé requis.".into())}
    context.set_tls_errors_policy(TLSErrorsPolicy::Fail);
    let retried=std::cell::Cell::new(false);
    view.connect_load_failed_with_tls_errors(move |view,uri,cert,_errors|{
        let Ok(request)=Url::parse(uri) else{return true};
        if !web_target::allows_navigation(&origin,&request){return true}
        let sha=cert.certificate_pem().and_then(|pem|web_target::certificate_sha256_from_pem(pem.as_str())).unwrap_or_default();
        let accepted=!retried.get()&&web_target::certificate_exception_matches(&origin,&request,&pin,&sha);
        if accepted{
            if let (Some(context),Some(host))=(view.context(),request.host_str()){
                // Native allowance is scoped to this exact certificate and host
                // within this ephemeral context. Top-level origin is additionally
                // restricted by the navigation handler.
                if context.is_ephemeral(){
                    retried.set(true);
                    context.allow_tls_certificate_for_host(cert,host.trim_matches(&['[',']'][..]));
                    let _=output.send(WebEvent::Certificate{sha256:sha,accepted:true});
                    view.load_uri(uri);
                    return true
                }
            }
        }
        rejected.store(true,Ordering::Release);
        let _=output.send(WebEvent::Certificate{sha256:sha,accepted:false});
        // Suppress the default error page; the trusted local bar reports why.
        true
    });
    Ok(())
}

#[cfg(windows)]
fn install(native:PlatformWebview,origin:Url,pin:String,output:Channel<WebEvent>,profile:SessionProfile,rejected:Arc<AtomicBool>)->Result<(),String>{
    use webview2_com::{Microsoft::Web::WebView2::Win32::*,take_pwstr,ServerCertificateErrorDetectedEventHandler};
    use windows::core::Interface;
    let err=|e:windows::core::Error|format!("Gestion TLS WebView2 indisponible : {e}");
    unsafe{
        let webview=native.controller().CoreWebView2().map_err(err)?;
        let webview=webview.cast::<ICoreWebView2_14>().map_err(err)?;
        let native_profile=webview.Profile().map_err(err)?;
        let mut private=Default::default();
        native_profile.IsInPrivateModeEnabled(&mut private).map_err(err)?;
        if !private.as_bool(){return Err("Profil WebView2 InPrivate requis.".into())}
        let handler=ServerCertificateErrorDetectedEventHandler::create(Box::new(move |_,args|{
            // Keep the unique data directory alive for the lifetime of the
            // handler (best-effort cleanup when the controller releases it).
            let _keep_alive=&profile;
            let Some(args)=args else{rejected.store(true,Ordering::Release);return Ok(())};
            // Fail closed on every error, even if extracting the cert fails.
            args.SetAction(COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_CANCEL)?;
            let mut uri=Default::default();
            let result=args.RequestUri(&mut uri);
            let uri=take_pwstr(uri);
            if result.is_err(){rejected.store(true,Ordering::Release);return Ok(())}
            let Ok(request)=Url::parse(&uri) else{rejected.store(true,Ordering::Release);return Ok(())};
            if !web_target::allows_navigation(&origin,&request){return Ok(())}
            let sha=(||{
                let cert=args.ServerCertificate().ok()?;
                let mut pem=Default::default();
                let result=cert.ToPemEncoding(&mut pem);
                let pem=take_pwstr(pem);
                result.ok()?;
                web_target::certificate_sha256_from_pem(&pem)
            })().unwrap_or_default();
            let accepted=web_target::certificate_exception_matches(&origin,&request,&pin,&sha);
            if accepted{args.SetAction(COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_ALWAYS_ALLOW)?;}else{rejected.store(true,Ordering::Release);}
            let _=output.send(WebEvent::Certificate{sha256:sha,accepted});
            Ok(())
        }));
        let mut token=0i64;
        webview.add_ServerCertificateErrorDetected(&handler,&mut token).map_err(err)?;
        Ok(())
    }
}

#[cfg(not(any(windows,target_os="linux")))]
fn install(_native:PlatformWebview,_origin:Url,_pin:String,_output:Channel<WebEvent>,_profile:SessionProfile,_rejected:Arc<AtomicBool>)->Result<(),String>{
    Err("Gestion TLS native non disponible sur cette plateforme.".into())
}
