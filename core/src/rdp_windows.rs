//! Native Windows RDP. Vault passwords are protected by user-scoped DPAPI before handing off to mstsc.
use crate::{Host,Result,err,rdp_embed::Viewport};
use serde::Serialize;
use std::{collections::HashMap,process::{Child,Command},sync::{Arc,Mutex},io::Write,time::Duration};
use zeroize::Zeroizing;
pub use crate::rdp_options::RdpOptions;
pub fn manual_password(password:String)->Zeroizing<String>{Zeroizing::new(password)}
pub fn engine_info()->Option<String>{crate::platform::system32().join("mstsc.exe").is_file().then(||"Bureau à distance Windows · mstsc".into())}
#[derive(Clone, Debug, Serialize)]
#[serde(tag="type",rename_all="lowercase")]
pub enum RdpEvent{Exit{code:Option<i32>,diagnostic:Option<String>},Embedded,Waiting{message:String},Separate{message:String}}
struct Running{child:Mutex<Child>,viewport:Option<Mutex<Viewport>>}
type Handle=Arc<Running>;
#[derive(Default,Clone)]
pub struct RdpSessions{children:Arc<Mutex<HashMap<String,Handle>>>}
fn profile(h:&Host,encrypted:Option<&str>)->Result<String>{
    h.validate()?;
    crate::quantum::require_rdp_supported(&h.quantum_policy)?;
    if h.protocol!="rdp"{return Err("Profil RDP requis".into())}
    let o=&h.rdp;
    if o.view_mode=="embedded"&&(o.fullscreen||o.multimon){return Err("Le RDP intégré ne peut pas utiliser le plein écran ou plusieurs écrans.".into())}
    if !o.share_folder.is_empty(){return Err("Le partage de dossier RDP n’est pas encore pris en charge sous Windows. Videz ce champ.".into())}
    if o.security=="tls"{return Err("Sous Windows, choisissez NLA ou Automatique.".into())}
    let address=if h.address.contains(':'){format!("[{}]",h.address)}else{h.address.clone()};
    let user=if o.domain.is_empty()||h.username.contains(['\\','@']){h.username.clone()}else{format!(r"{}\{}",o.domain,h.username)};
    if user.chars().any(|c|c.is_control()){return Err("Utilisateur RDP invalide".into())}
    let mut profile=format!("full address:s:{address}:{}\r\nusername:s:{user}\r\nscreen mode id:i:{}\r\ndesktopwidth:i:{}\r\ndesktopheight:i:{}\r\nredirectclipboard:i:{}\r\naudiomode:i:{}\r\naudiocapturemode:i:{}\r\nuse multimon:i:{}\r\nauthentication level:i:{}\r\nenablecredsspsupport:i:{}\r\nnegotiate security layer:i:{}\r\nprompt for credentials:i:{}\r\nredirectprinters:i:0\r\nredirectcomports:i:0\r\nredirectsmartcards:i:0\r\nautoreconnection enabled:i:{}\r\nsmart sizing:i:{}\r\n",
        h.port,if o.fullscreen||o.multimon{2}else{1},o.width,o.height,o.clipboard as u8,if o.audio{0}else{2},o.microphone as u8,o.multimon as u8,match o.certificate.as_str(){"ignore"=>0,"tofu"=>2,_=>1},(o.security!="rdp") as u8,(o.security!="rdp") as u8,encrypted.is_none() as u8,o.auto_reconnect as u8,(o.smart_sizing&&!o.dynamic_resolution&&!o.multimon) as u8);
    use std::fmt::Write as _;
    let drives=o.share_drives.split(',').filter(|v|!v.is_empty()).map(|v|format!("{v}:\\;")).collect::<String>();
    let _=write!(profile,"drivestoredirect:s:{drives}\r\n");
    let _=write!(profile,"dynamic resolution:i:{}\r\ncompression:i:{}\r\ndisable wallpaper:i:{}\r\n", (o.dynamic_resolution&&!o.multimon) as u8,o.compression as u8,(!o.wallpaper) as u8);
    if o.color_depth!=0{let _=write!(profile,"session bpp:i:{}\r\n",o.color_depth);}
    if o.multimon&&!o.monitors.is_empty(){let _=write!(profile,"selectedmonitors:s:{}\r\n",o.monitors);}
    let network=match o.network.as_str(){"modem"=>1,"broadband-low"=>2,"broadband"=>4,"broadband-high"=>4,"wan"=>5,"lan"=>6,_=>7};
    let _=write!(profile,"connection type:i:{network}\r\nnetworkautodetect:i:{}\r\nbandwidthautodetect:i:{}\r\n",(network==7) as u8,(network==7) as u8);
    if let Some(hex)=encrypted{profile.push_str("password 51:b:");profile.push_str(hex);profile.push_str("\r\n");}
    Ok(profile)
}
fn encrypt_password(password:&str)->Result<Zeroizing<String>>{
    use windows_sys::Win32::{Foundation::LocalFree,Security::Cryptography::{CryptProtectData,CRYPT_INTEGER_BLOB,CRYPTPROTECT_UI_FORBIDDEN}};
    use std::{fmt::Write as _,ptr};
    if password.len()>16*1024 || password.contains('\0'){return Err("Mot de passe RDP invalide".into())}
    let mut plain=Zeroizing::new(password.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>());
    let input=CRYPT_INTEGER_BLOB{cbData:plain.len() as u32,pbData:plain.as_mut_ptr()};
    let mut output=CRYPT_INTEGER_BLOB{cbData:0,pbData:ptr::null_mut()};
    // DPAPI is scoped to the logged-in user (never CRYPTPROTECT_LOCAL_MACHINE).
    let ok=unsafe{CryptProtectData(&input,ptr::null(),ptr::null(),ptr::null(),ptr::null(),CRYPTPROTECT_UI_FORBIDDEN,&mut output)};
    drop(plain);
    if ok==0{return Err(format!("Chiffrement Windows du mot de passe impossible : {}",std::io::Error::last_os_error()))}
    if output.pbData.is_null(){return Err("Chiffrement Windows : résultat vide".into())}
    let mut hex=Zeroizing::new(String::new());
    unsafe{
        for b in std::slice::from_raw_parts(output.pbData,output.cbData as usize){let _=write!(hex,"{b:02X}");}
        LocalFree(output.pbData.cast());
    }
    Ok(hex)
}
impl RdpSessions{
    pub fn open_with_parent(&self,id:String,host:Host,password:Zeroizing<String>,viewport:Option<Viewport>,parent:Option<usize>,output:impl Fn(RdpEvent)+Send+'static)->Result<()>{
        host.validate()?;
        crate::quantum::require_rdp_supported(&host.quantum_policy)?;
        if id.is_empty()||id.len()>100{return Err("Session RDP invalide.".into())}
        let embedded=host.rdp.view_mode=="embedded";
        if embedded && (!viewport.is_some_and(|r|r.valid())||parent.is_none()){return Err("Zone RDP intégrée invalide.".into())}
        if !embedded&&viewport.is_some(){return Err("Le profil n’est pas en mode intégré.".into())}
        let encrypted=if host.credential_id.is_empty(){None}else{
            if password.is_empty(){return Err("Mot de passe RDP vide dans le coffre".into())}
            Some(encrypt_password(&password)?)
        };
        drop(password);
        let text=profile(&host,encrypted.as_deref().map(|s|s.as_str()))?;
        let exe=crate::platform::system32().join("mstsc.exe");
        if !exe.is_file(){return Err("Client Bureau à distance Windows introuvable".into())}
        let mut map=self.children.lock().map_err(err)?;
        if map.contains_key(&id){return Err("Session RDP déjà ouverte".into())}
        let dir=tempfile::Builder::new().prefix("origami-rdp-").tempdir().map_err(err)?;
        let path=dir.path().join("session.rdp");
        let mut file=crate::platform::private_open(&path).map_err(err)?;
        file.write_all(&[0xff,0xfe]).map_err(err)?;
        for c in text.encode_utf16(){file.write_all(&c.to_le_bytes()).map_err(err)?} file.sync_all().map_err(err)?;drop(file);
        let mut cmd=Command::new(exe);cmd.arg(&path);if encrypted.is_none(){cmd.arg("/prompt");}if host.rdp.admin_session{cmd.arg("/admin");}
        let child=cmd.spawn().map_err(err)?;let pid=child.id();
        let running=Arc::new(Running{child:Mutex::new(child),viewport:viewport.map(Mutex::new)});
        map.insert(id.clone(),running.clone());drop(map);
        let children=self.children.clone();
        std::thread::spawn(move||{
            let _dir=dir;
            let diagnostic=Some("Client Bureau à distance Windows fermé.".to_string());
            let separate=|e:String|output(RdpEvent::Separate{message:format!("{e} La session continue dans la fenêtre Windows. Utilisez Alt+Tab pour la retrouver.")});
            let mut display=if embedded{
                match crate::rdp_embed::RdpDesktop::new(parent.unwrap_or_default(),pid){
                    Ok(e)=>Some(e),
                    Err(e)=>{separate(e);None}
                }
            }else{None};
            let mut started=std::time::Instant::now();let mut warned=false;let mut attached=false;
            let code=loop{
                let status=running.child.lock().ok().and_then(|mut c|c.try_wait().ok());
                match status{Some(Some(s))=>break s.code(),None=>break None,_=>{}}
                if let (Some(desktop),Some(viewport))=(&mut display,&running.viewport){
                    let rect=viewport.lock().ok().map(|r|*r);
                    if let Some(rect)=rect{
                        match desktop.update(rect){
                            Ok(true)=>{attached=true;output(RdpEvent::Embedded)},
                            Ok(false) if attached && !desktop.attached()=>{
                                attached=false;warned=false;started=std::time::Instant::now();
                                output(RdpEvent::Waiting{message:"Windows a fermé la fenêtre intégrée. En attente du nouveau bureau…".into()});
                            },
                            Ok(false)=>{},
                            Err(e)=>{
                                // Restore this same mstsc window. Never kill a working
                                // connection or submit credentials again on layout errors.
                                drop(display.take());
                                separate(e);
                            }
                        }
                    }
                }
                if display.is_some()&&!attached&&!warned&&started.elapsed()>Duration::from_secs(15){
                    warned=true;output(RdpEvent::Waiting{message:"Bureau toujours en attente. Vérifiez les invites Windows avec Alt+Tab ou essayez en fenêtre séparée.".into()});
                }
                std::thread::sleep(Duration::from_millis(100));
            };
            if let Ok(mut m)=children.lock(){if m.get(&id).is_some_and(|c|Arc::ptr_eq(c,&running)){m.remove(&id);}}
            output(RdpEvent::Exit{code,diagnostic});
        });Ok(())
    }
    pub fn viewport(&self,id:&str,rect:Viewport)->Result<()>{
        if !rect.valid(){return Err("Zone RDP intégrée invalide.".into())}
        let running=self.children.lock().map_err(err)?.get(id).cloned().ok_or("Session RDP fermée.")?;
        let viewport=running.viewport.as_ref().ok_or("La session RDP utilise une fenêtre séparée.")?;
        *viewport.lock().map_err(err)?=rect;Ok(())
    }
    pub fn send_shortcut(&self,id:&str,shortcut:&str)->Result<()> {
        use windows_sys::{core::BOOL,Win32::{Foundation::{HWND,LPARAM},UI::{WindowsAndMessaging::*,Input::KeyboardAndMouse::*}}};
        struct Search{pid:u32,window:HWND}
        unsafe extern "system" fn find(hwnd:HWND,param:LPARAM)->BOOL{
            let s=unsafe{&mut *(param as *mut Search)};let mut pid=0;
            if unsafe{IsWindowVisible(hwnd)!=0&&GetWindowThreadProcessId(hwnd,&mut pid)!=0&&pid==s.pid}{
                let mut class=[0u16;128];let n=unsafe{GetClassNameW(hwnd,class.as_mut_ptr(),class.len() as i32)};
                if n>0&&String::from_utf16_lossy(&class[..n as usize]).eq_ignore_ascii_case("TscShellContainerClass"){s.window=hwnd;return 0;}
            }1
        }
        let running=self.children.lock().map_err(err)?.get(id).cloned().ok_or("Session RDP inactive.")?;
        let pid=running.child.lock().map_err(err)?.id();let mut search=Search{pid,window:std::ptr::null_mut()};
        unsafe{EnumWindows(Some(find),(&mut search as *mut Search) as LPARAM);}
        if search.window.is_null(){return Err("Fenêtre Bureau à distance introuvable.".into())}
        let keys:&[u16]=match shortcut {"ctrl-alt-end"=>&[VK_CONTROL,VK_MENU,VK_END],"ctrl-shift-esc"=>&[VK_CONTROL,VK_SHIFT,VK_ESCAPE],"ctrl-alt-tab"=>&[VK_CONTROL,VK_MENU,VK_TAB],"ctrl-alt-break"=>&[VK_CONTROL,VK_MENU,VK_CANCEL],"ctrl-esc"=>&[VK_CONTROL,VK_ESCAPE],_=>return Err("Raccourci RDP non autorisé.".into())};
        unsafe{SetForegroundWindow(search.window);SetFocus(search.window);std::thread::sleep(Duration::from_millis(80));for key in keys{keybd_event(*key as u8,0,0,0);}for key in keys.iter().rev(){keybd_event(*key as u8,0,KEYEVENTF_KEYUP,0);}}
        Ok(())
    }
    pub fn close(&self,id:&str)->Result<()>{if let Some(c)=self.children.lock().map_err(err)?.remove(id){let mut c=c.child.lock().map_err(err)?;let _=c.kill();}Ok(())}
    pub fn close_all(&self){if let Ok(mut m)=self.children.lock(){for (_,c) in m.drain(){if let Ok(mut c)=c.child.lock(){let _=c.kill();}}}}
    pub fn is_empty(&self)->Result<bool>{Ok(self.children.lock().map_err(err)?.is_empty())}
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn encrypted_profile_and_manual_profile(){
        let mut h=crate::Host {id:"test".into(), name:"Test".into(), address:"rdp.example.test".into(), username:"alice".into(),port:3389,group:String::new(),identity:String::new(),environment:String::new(),favorite:false,terminal_theme:String::new(),credential_id:"vault-id".into(),protocol:"rdp".into(),rdp:RdpOptions::default(),vnc:crate::vnc::Options::default(),web_path:String::new(),web_embedded:false,web_certificate_sha256:String::new(),web_auto_login:false,icon:String::new(),tmux:false,quantum_policy:"prefer".into()};
        h.rdp.domain="EXAMPLE".into();
        let secret="tést-密碼-🔑";
        let encrypted=encrypt_password(secret).unwrap();
        assert!(encrypted.len()>secret.len()*2);
        let text=profile(&h,Some(&encrypted)).unwrap();
        assert!(text.contains("username:s:EXAMPLE\\alice\r\n"));
        assert!(text.contains("prompt for credentials:i:0\r\n"));
        assert!(text.contains("authentication level:i:1\r\n"));
        assert!(text.contains("dynamic resolution:i:1\r\n"));
        assert!(text.contains("smart sizing:i:0\r\n"));
        assert!(text.contains("drivestoredirect:s:\r\n"));
        assert!(text.contains("redirectclipboard:i:1\r\n"));
        h.rdp.clipboard=false;
        let disabled=profile(&h,None).unwrap();
        assert!(disabled.contains("redirectclipboard:i:0\r\n"));
        assert!(disabled.contains("drivestoredirect:s:\r\n"));
        h.rdp.clipboard=true;
        h.rdp.share_drives="D,E".into();
        assert!(profile(&h,None).unwrap().contains("drivestoredirect:s:D:\\;E:\\;\r\n"));
        h.rdp.share_drives="*".into();
        assert!(profile(&h,None).is_err());
        h.rdp.share_drives.clear();
        assert!(!text.contains(secret));
        assert!(text.contains("password 51:b:"));
        let manual=profile(&h,None).unwrap();
        assert!(manual.contains("prompt for credentials:i:1\r\n"));
        assert!(!manual.contains("password 51:b:"));
        // Test actual DPAPI round trip including UTF-16LE Unicode.
        use windows_sys::Win32::{Foundation::LocalFree,Security::Cryptography::{CryptUnprotectData,CRYPT_INTEGER_BLOB,CRYPTPROTECT_UI_FORBIDDEN}};
        let mut blob=encrypted.as_bytes().chunks_exact(2).map(|p|u8::from_str_radix(std::str::from_utf8(p).unwrap(),16).unwrap()).collect::<Vec<_>>();
        let input=CRYPT_INTEGER_BLOB{cbData:blob.len() as u32,pbData:blob.as_mut_ptr()};
        let mut recovered=CRYPT_INTEGER_BLOB{cbData:0,pbData:std::ptr::null_mut()};
        let ok=unsafe{CryptUnprotectData(&input,std::ptr::null_mut(),std::ptr::null(),std::ptr::null(),std::ptr::null(),CRYPTPROTECT_UI_FORBIDDEN,&mut recovered)};
        assert_ne!(ok,0);
        let bytes=unsafe{let bytes=Zeroizing::new(std::slice::from_raw_parts(recovered.pbData,recovered.cbData as usize).to_vec()); std::slice::from_raw_parts_mut(recovered.pbData,recovered.cbData as usize).fill(0); LocalFree(recovered.pbData.cast());bytes};
        assert_eq!(&*bytes,&secret.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>());
    }
}
