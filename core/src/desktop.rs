//! XDG desktop autostart, only the user's managed entry.
use crate::{err, Result};
use std::{fs, path::{Path,PathBuf}, io::Write};
const NAME:&str="fr.origamishell.desktop";
const MARKER:&str="X-OrigamiShell-Managed=true";
fn config_home()->Result<PathBuf>{
    if let Some(p)=std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p|p.is_absolute()){return Ok(p)}
    let home=std::env::var_os("HOME").map(PathBuf::from).filter(|p|p.is_absolute()).ok_or("Dossier personnel indisponible")?;
    Ok(home.join(".config"))
}
pub fn launch_path()->Result<PathBuf>{
    let p=match std::env::var_os("APPIMAGE"){Some(p)=>PathBuf::from(p),None=>std::env::current_exe().map_err(err)?};
    if !p.is_absolute(){return Err("Chemin de lancement non absolu".into())}
    let path=fs::canonicalize(p).map_err(err)?;
    if path.starts_with("/tmp")||path.starts_with("/var/tmp")||!path.is_file(){return Err("Placez OrigamiShell dans un dossier permanent avant d'activer le démarrage automatique".into())}
    Ok(path)
}
fn exec_quote(p:&Path)->Result<String>{
    let path=p.to_str().ok_or("Chemin de lancement non UTF-8")?;
    // Desktop Entry string escaping first, then Exec quoting; percent field codes must be doubled.
    if path.chars().any(|c|c.is_control()){return Err("Chemin de lancement invalide".into())}
    let mut out=String::from("\"");
    for c in path.chars(){
        match c{
            '\\'=>out.push_str("\\\\\\\\"), // four literal backslashes in a .desktop Exec value
            '"'|'$'|'`'=>{out.push_str("\\\\");out.push(c);}
            '%'=>out.push_str("%%"),
            _=>out.push(c),
        }
    }
    out.push('"');Ok(out)
}
fn entry(dir:&Path)->PathBuf{dir.join(NAME)}
fn managed(p:&Path)->Result<bool>{
    match fs::symlink_metadata(p){
        Ok(m)=>{
            if !m.is_file()||m.len()>16384{return Err("Entrée de démarrage existante non gérée par OrigamiShell".into())}
            let text=fs::read_to_string(p).map_err(err)?;
            if !text.lines().any(|l|l==MARKER){return Err("Entrée de démarrage existante non gérée par OrigamiShell".into())}
            Ok(true)
        }
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(false),
        Err(e)=>Err(err(e)),
    }
}
pub fn autostart_enabled()->Result<bool>{managed(&entry(&config_home()?.join("autostart")))}
pub fn autostart_set(enabled:bool)->Result<bool>{
    let dir=config_home()?.join("autostart");
    if enabled {set_in(&dir,true,Some(&launch_path()?))}else{set_in(&dir,false,None)}
}
fn set_in(dir:&Path,enabled:bool,exe:Option<&Path>)->Result<bool>{
    let path=entry(dir);
    let exists=managed(&path)?;
    if !enabled{if exists{fs::remove_file(&path).map_err(err)?;}return Ok(false)}
    let exe=exe.ok_or("Chemin de lancement indisponible")?;
    if !exe.is_absolute(){return Err("Chemin absolu requis".into())}
    let exec=exec_quote(exe)?;
    fs::create_dir_all(dir).map_err(err)?;
    let mut temp=tempfile::NamedTempFile::new_in(dir).map_err(err)?;
    write!(temp,"[Desktop Entry]\nType=Application\nName=OrigamiShell\nComment=Gestionnaire SSH et SFTP\nExec={exec}\nIcon=origamishell\nStartupWMClass=origamishell\nTerminal=false\n{MARKER}\nX-GNOME-Autostart-enabled=true\n").map_err(err)?;
    temp.as_file().sync_all().map_err(err)?;
    if exists{temp.persist(&path).map_err(err)?;}else{temp.persist_noclobber(&path).map_err(err)?;}
    Ok(true)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn xdg_entry_lifecycle(){
        let dir=tempfile::tempdir().unwrap();
        let launch=Path::new("/home/user/Apps/Origami Shell 100%.AppImage");
        assert!(set_in(dir.path(),true,Some(launch)).unwrap());
        let text=fs::read_to_string(entry(dir.path())).unwrap();
        assert!(text.contains("Exec=\"/home/user/Apps/Origami Shell 100%%.AppImage\""));
        assert!(managed(&entry(dir.path())).unwrap());
        assert!(!set_in(dir.path(),false,None).unwrap());
        assert!(!entry(dir.path()).exists());
        fs::write(entry(dir.path()),"unmanaged").unwrap();
        assert!(set_in(dir.path(),true,Some(launch)).is_err());
        assert!(set_in(dir.path(),false,None).is_err());
        assert_eq!(fs::read_to_string(entry(dir.path())).unwrap(),"unmanaged");
    }
}
