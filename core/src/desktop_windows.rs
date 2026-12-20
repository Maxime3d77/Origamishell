//! Per-user Windows startup entry, no administrator privileges.
use crate::{err,Result};
use std::path::PathBuf;
use winreg::{RegKey,enums::{HKEY_CURRENT_USER,KEY_READ,KEY_WRITE}};
const KEY:&str=r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME:&str="OrigamiShell";
pub fn launch_path()->Result<PathBuf>{let p=std::env::current_exe().map_err(err)?;if p.is_absolute()&&p.is_file(){Ok(p)}else{Err("Exécutable introuvable".into())}}
fn command()->Result<String>{let p=launch_path()?;let s=p.to_str().ok_or("Chemin de lancement invalide")?;if s.contains('"')||s.chars().any(|c|c.is_control()){return Err("Chemin de lancement invalide".into())}Ok(format!("\"{s}\""))}
pub fn autostart_enabled()->Result<bool>{
    let h=RegKey::predef(HKEY_CURRENT_USER);
    match h.open_subkey_with_flags(KEY,KEY_READ){
        Ok(k)=>match k.get_value::<String,_>(NAME){Ok(v)=>Ok(v==command()?),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(false),Err(e)=>Err(err(e))},
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(false),Err(e)=>Err(err(e))
    }
}
pub fn autostart_set(enabled:bool)->Result<bool>{
    let h=RegKey::predef(HKEY_CURRENT_USER);
    let (k,_)=h.create_subkey_with_flags(KEY,KEY_READ|KEY_WRITE).map_err(err)?;
    if enabled{k.set_value(NAME,&command()?).map_err(err)?;}else if let Err(e)=k.delete_value(NAME){if e.kind()!=std::io::ErrorKind::NotFound{return Err(err(e));}}
    Ok(enabled)
}
