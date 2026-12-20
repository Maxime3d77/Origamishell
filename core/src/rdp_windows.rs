//! Native Windows RDP. Credentials are entered in the Windows client, never on a command line.
use crate::{Host,Result,err,rdp_embed::Viewport};
use serde::Serialize;
use std::{collections::HashMap,process::{Child,Command},sync::{Arc,Mutex},io::Write,time::Duration};
use zeroize::Zeroizing;
pub use crate::rdp_options::RdpOptions;
pub fn manual_password(password:String)->Zeroizing<String>{Zeroizing::new(password)}
pub fn engine_info()->Option<String>{crate::platform::system32().join("mstsc.exe").is_file().then(||"Bureau à distance Windows · mstsc".into())}
#[derive(Clone, Debug, Serialize)]
#[serde(tag="type",rename_all="lowercase")]
pub enum RdpEvent{Exit{code:Option<i32>,diagnostic:Option<String>}}
type Handle=Arc<Mutex<Child>>;
#[derive(Default,Clone)]
pub struct RdpSessions{children:Arc<Mutex<HashMap<String,Handle>>>}
fn profile(h:&Host)->Result<String>{
    h.validate()?;
    if h.protocol!="rdp"{return Err("Profil RDP requis".into())}
    let o=&h.rdp;
    if !o.share_folder.is_empty(){return Err("Le partage de dossier RDP n’est pas encore pris en charge sous Windows. Videz ce champ.".into())}
    if o.security=="tls"{return Err("Sous Windows, choisissez NLA ou Automatique.".into())}
    let address=if h.address.contains(':'){format!("[{}]",h.address)}else{h.address.clone()};
    let user=if o.domain.is_empty(){h.username.clone()}else{format!(r"{}\{}",o.domain,h.username)};
    if user.chars().any(|c|c.is_control()){return Err("Utilisateur RDP invalide".into())}
    Ok(format!("full address:s:{address}:{}\r\nusername:s:{user}\r\nscreen mode id:i:{}\r\ndesktopwidth:i:{}\r\ndesktopheight:i:{}\r\nredirectclipboard:i:{}\r\naudiomode:i:{}\r\naudiocapturemode:i:{}\r\nuse multimon:i:{}\r\nauthentication level:i:{}\r\nenablecredsspsupport:i:1\r\nprompt for credentials:i:1\r\nredirectprinters:i:0\r\ndrivestoredirect:s:\r\nredirectcomports:i:0\r\nredirectsmartcards:i:0\r\nautoreconnection enabled:i:{}\r\nsmart sizing:i:{}\r\n",
        h.port,if o.fullscreen||o.multimon{2}else{1},o.width,o.height,o.clipboard as u8,if o.audio{0}else{2},o.microphone as u8,o.multimon as u8,match o.certificate.as_str(){"ignore"=>0,"tofu"=>2,_=>1},o.auto_reconnect as u8,(o.smart_sizing||o.dynamic_resolution) as u8))
}
impl RdpSessions{
    pub fn open(&self,id:String,host:Host,_password:Zeroizing<String>,_viewport:Option<Viewport>,output:impl Fn(RdpEvent)+Send+'static)->Result<()>{
        let text=profile(&host)?;
        let exe=crate::platform::system32().join("mstsc.exe");
        if !exe.is_file(){return Err("Client Bureau à distance Windows introuvable".into())}
        let mut map=self.children.lock().map_err(err)?;
        if map.contains_key(&id){return Err("Session RDP déjà ouverte".into())}
        let dir=tempfile::Builder::new().prefix("origami-rdp-").tempdir().map_err(err)?;
        let path=dir.path().join("session.rdp");
        let mut file=crate::platform::private_open(&path).map_err(err)?;
        file.write_all(&[0xff,0xfe]).map_err(err)?;
        for c in text.encode_utf16(){file.write_all(&c.to_le_bytes()).map_err(err)?} file.sync_all().map_err(err)?;drop(file);
        let mut cmd=Command::new(exe);cmd.arg(&path).arg("/prompt");if host.rdp.admin_session{cmd.arg("/admin");}
        let child=Arc::new(Mutex::new(cmd.spawn().map_err(err)?));map.insert(id.clone(),child.clone());drop(map);
        let children=self.children.clone();
        std::thread::spawn(move||{let _dir=dir;let code=loop{let status=child.lock().ok().and_then(|mut c|c.try_wait().ok());match status{Some(Some(s))=>break s.code(),None=>break None,_=>std::thread::sleep(Duration::from_millis(250))}};if let Ok(mut m)=children.lock(){if m.get(&id).is_some_and(|c|Arc::ptr_eq(c,&child)){m.remove(&id);}}
            output(RdpEvent::Exit{code,diagnostic:Some("Client Bureau à distance Windows fermé.".into())});
        });Ok(())
    }
    pub fn viewport(&self,_id:&str,_rect:Viewport)->Result<()>{Err("Le RDP intégré n’est pas disponible sous Windows.".into())}
    pub fn close(&self,id:&str)->Result<()>{if let Some(c)=self.children.lock().map_err(err)?.remove(id){let mut c=c.lock().map_err(err)?;let _=c.kill();}Ok(())}
    pub fn close_all(&self){if let Ok(mut m)=self.children.lock(){for (_,c) in m.drain(){if let Ok(mut c)=c.lock(){let _=c.kill();}}}}
    pub fn is_empty(&self)->Result<bool>{Ok(self.children.lock().map_err(err)?.is_empty())}
}
