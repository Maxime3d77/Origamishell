//! TigerVNC viewer adapter. No secrets in arguments or on disk.
//! Classic unauthenticated transport is allowed only on loopback (for a local tunnel).
use crate::{err,Host,Result,rdp_embed::Viewport};
use std::{collections::HashMap,path::PathBuf,process::{Child,Command,Stdio},sync::{Arc,Mutex},thread,time::{Duration,Instant}};
use serde::{Deserialize,Serialize};

#[derive(Clone,Debug,Deserialize,Serialize,PartialEq,Eq)]
#[serde(default)]
pub struct Options{pub clipboard:bool,pub view_only:bool,pub fullscreen:bool,pub embedded:bool}
impl Default for Options{fn default()->Self{Self{clipboard:false,view_only:false,fullscreen:false,embedded:true}}}
impl Options{pub fn is_default(&self)->bool{self==&Self::default()}}
pub(crate) fn desktop_window_title(title:&str)->bool{
    title.ends_with(" - TigerVNC")||title.ends_with(" - TigerVNC (keyboard grabbed)")
}

pub fn engine()->Option<PathBuf>{
    #[cfg(windows)]
    {
        // Only a private bundled viewer or the administrator-installed TigerVNC path.
        let mut paths=Vec::new();
        if let Ok(exe)=std::env::current_exe(){if let Some(dir)=exe.parent(){paths.push(dir.join("tigervnc").join("vncviewer.exe"));}}
        for variable in ["ProgramFiles","ProgramW6432","ProgramFiles(x86)"]{
            if let Some(dir)=std::env::var_os(variable).map(PathBuf::from).filter(|p|p.is_absolute()){paths.push(dir.join("TigerVNC").join("vncviewer.exe"));}
        }
        paths.into_iter().find(|p|p.is_file())
    }
    #[cfg(not(windows))]
    {["/usr/bin/xtigervncviewer","/usr/bin/vncviewer"].into_iter().map(PathBuf::from).find(|p|p.is_file())}
}
pub fn engine_info()->Option<String>{engine().map(|p|format!("TigerVNC · {}",p.display()))}
pub fn arguments(host:&Host)->Result<Vec<String>>{
    host.validate()?;
    if host.protocol!="vnc"{return Err("Profil VNC requis".into())}
    if host.quantum_policy=="require"{return Err("Le moteur VNC ne garantit pas les échanges post-quantiques.".into())}
    let loopback=host.address=="localhost"||host.address.parse::<std::net::IpAddr>().is_ok_and(|a|a.is_loopback());
    let address=if host.address.contains(':'){format!("[{}]",host.address)}else{host.address.clone()};
    let security=if loopback{"X509Vnc,X509Plain,VncAuth"}else{"X509Vnc,X509Plain"};
    let opts=&host.vnc;
    Ok(vec![format!("-SecurityTypes={security}"),"-Shared=1".into(),
        format!("-SendClipboard={}",u8::from(opts.clipboard)),format!("-AcceptClipboard={}",u8::from(opts.clipboard)),
        format!("-ViewOnly={}",u8::from(opts.view_only)),format!("-FullScreen={}",u8::from(opts.fullscreen&&!opts.embedded)),
        format!("{address}::{}",host.port)])
}
#[derive(Clone,Serialize)]
#[serde(tag="type",rename_all="lowercase")]
pub enum Event{Embedded,Waiting{message:String},Exit{code:Option<i32>,diagnostic:Option<String>}}
struct Running{child:Mutex<Child>,viewport:Option<Mutex<Viewport>>}
type Handle=Arc<Running>;
#[derive(Clone,Default)]
pub struct Sessions{children:Arc<Mutex<HashMap<String,Handle>>>}
impl Sessions{
    pub fn open(&self,id:String,host:Host,viewport:Option<Viewport>,parent:Option<usize>,output:impl Fn(Event)+Send+'static)->Result<()>{
        if id.is_empty()||id.len()>100{return Err("Identifiant VNC invalide".into())}
        let args=arguments(&host)?;
        let embedded=host.vnc.embedded;
        if embedded&&!viewport.is_some_and(|r|r.valid())||!embedded&&viewport.is_some(){return Err("Zone VNC intégrée invalide".into())}
        #[cfg(windows)] if embedded&&parent.is_none(){return Err("Fenêtre principale Windows introuvable".into())}
        #[cfg(not(windows))] let _=parent;
        let program=engine().ok_or("TigerVNC introuvable. Linux : installez tigervnc-viewer ; Windows : installez TigerVNC depuis le site officiel.")?;
        let mut map=self.children.lock().map_err(err)?;
        if map.contains_key(&id)||map.len()>=32{return Err("Session VNC déjà ouverte ou limite atteinte".into())}
        let mut command=Command::new(program);command.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        if std::env::var_os("APPIMAGE").is_some(){for name in ["APPIMAGE","APPDIR","OWD","ARGV0","LD_LIBRARY_PATH","LD_PRELOAD"]{command.env_remove(name);}}
        let child=command.spawn().map_err(err)?;let pid=child.id();
        let running=Arc::new(Running{child:Mutex::new(child),viewport:viewport.map(Mutex::new)});
        map.insert(id.clone(),running.clone());drop(map);
        let children=self.children.clone();
        thread::spawn(move||{
            let mut diagnostic=None;
            #[cfg(windows)]
            let display=if embedded{crate::rdp_embed::Embedded::new_vnc(parent.unwrap_or_default(),pid).map(Some)}else{Ok(None)};
            #[cfg(not(windows))]
            let display=if let Some(v)=viewport{crate::rdp_embed::VncEmbedded::new(v).map(Some)}else{Ok(None)};
            let mut display=match display{
                Ok(d)=>d,
                Err(e)=>{diagnostic=Some(e);if let Ok(mut c)=running.child.lock(){let _=c.kill();}None}
            };
            let started=Instant::now();let mut ready=false;let mut warned=false;
            let code=loop{
                match running.child.lock().map(|mut p|p.try_wait()){
                    Ok(Ok(Some(status)))=>break status.code(),Ok(Ok(None))=>{},_=>break None,
                }
                if let (Some(d),Some(v))=(&mut display,&running.viewport){
                    if let Ok(rect)=v.lock().map(|r|*r){
                        #[cfg(windows)] let result=d.update(rect);
                        #[cfg(not(windows))] let result=d.update(rect,pid);
                        match result{
                            Ok(true)=>{ready=true;output(Event::Embedded)},Ok(false)=>{},
                            Err(e)=>{diagnostic=Some(e);if let Ok(mut c)=running.child.lock(){let _=c.kill();let _=c.wait();}break Some(1)}
                        }
                    }
                }
                if embedded&&!ready&&!warned&&started.elapsed()>Duration::from_secs(45){
                    warned=true;output(Event::Waiting{message:"Authentifiez-vous dans la fenêtre TigerVNC (Alt+Tab). Si le bureau reste séparé, utilisez le bouton fenêtre / onglet.".into()});
                }
                thread::sleep(Duration::from_millis(100));
            };
            if let Ok(mut map)=children.lock(){if map.get(&id).is_some_and(|p|Arc::ptr_eq(p,&running)){map.remove(&id);}}
            output(Event::Exit{code,diagnostic});
        });
        Ok(())
    }
    pub fn viewport(&self,id:&str,rect:Viewport)->Result<()>{
        if !rect.valid(){return Err("Zone VNC intégrée invalide".into())}
        let running=self.children.lock().map_err(err)?.get(id).cloned().ok_or("Session VNC fermée")?;
        let viewport=running.viewport.as_ref().ok_or("VNC en fenêtre séparée")?;
        *viewport.lock().map_err(err)?=rect;Ok(())
    }
    pub fn close(&self,id:&str)->Result<()>{
        if let Some(running)=self.children.lock().map_err(err)?.remove(id){
            let mut child=running.child.lock().map_err(err)?;
            if child.try_wait().map_err(err)?.is_none(){child.kill().map_err(err)?;}
            let _=child.wait();
        }
        Ok(())
    }
    pub fn is_empty(&self)->Result<bool>{Ok(self.children.lock().map_err(err)?.is_empty())}
    pub fn close_all(&self){let ids=self.children.lock().map(|m|m.keys().cloned().collect::<Vec<_>>()).unwrap_or_default();for id in ids{let _=self.close(&id);}}
}
#[cfg(test)]
mod tests{
    #[test]fn desktop_identity(){
        assert!(super::desktop_window_title("dev - TigerVNC"));
        assert!(!super::desktop_window_title("VNC authentication"));
        assert!(!super::desktop_window_title("TigerVNC"));
        assert!(super::Options::default().embedded);
    }
    #[test]fn vnc_security_and_port(){
        let mut host:crate::Host=serde_json::from_str(r#"{"id":"v","name":"VNC","address":"desktop.example","username":"","port":5901,"protocol":"vnc"}"#).unwrap();
        let args=super::arguments(&host).unwrap();assert_eq!(args[0],"-SecurityTypes=X509Vnc,X509Plain");assert_eq!(args.last().unwrap(),"desktop.example::5901");
        assert!(args.contains(&"-SendClipboard=0".into()));assert!(args.contains(&"-AcceptClipboard=0".into()));
        host.vnc.clipboard=true;host.vnc.view_only=true;host.vnc.fullscreen=true;
        assert!(super::arguments(&host).unwrap().contains(&"-FullScreen=0".into()));host.vnc.embedded=false;
        let args=super::arguments(&host).unwrap();for flag in ["-SendClipboard=1","-AcceptClipboard=1","-ViewOnly=1","-FullScreen=1"]{assert!(args.contains(&flag.into()));}
        assert_eq!(args[0],"-SecurityTypes=X509Vnc,X509Plain");
        host.address="::1".into();let args=super::arguments(&host).unwrap();assert!(args[0].ends_with(",VncAuth"));assert_eq!(args.last().unwrap(),"[::1]::5901");
        host.quantum_policy="require".into();assert!(super::arguments(&host).is_err());
    }
}
