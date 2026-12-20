//! Small OS boundary: never fall back to an arbitrary executable on PATH.
use std::{fs, path::{Path,PathBuf}, process::Command, io};
#[cfg(unix)] use std::os::unix::fs::{OpenOptionsExt,PermissionsExt};
pub fn home()->Option<PathBuf>{std::env::var_os(if cfg!(windows){"USERPROFILE"}else{"HOME"}).map(PathBuf::from).filter(|p|p.is_absolute())}
#[cfg(windows)] pub fn system32()->PathBuf{std::env::var_os("SystemRoot").map(PathBuf::from).filter(|p|p.is_absolute()).unwrap_or_else(||PathBuf::from(r"C:\Windows")).join("System32")}
pub fn ssh_tool(name:&str)->PathBuf{
    #[cfg(windows)] {system32().join("OpenSSH").join(format!("{name}.exe"))}
    #[cfg(not(windows))] {Path::new("/usr/bin").join(name)}
}
pub fn curl()->Command{
    #[cfg(windows)] {use std::os::windows::process::CommandExt;let mut c=Command::new(system32().join("curl.exe"));c.creation_flags(0x08000000);c}
    #[cfg(not(windows))] {Command::new("/usr/bin/curl")}
}
pub fn null_device()->&'static str{if cfg!(windows){"NUL"}else{"/dev/null"}}
pub fn private_dir(path:&Path)->io::Result<()>{
    #[cfg(unix)] {fs::set_permissions(path,fs::Permissions::from_mode(0o700))}
    // Windows data lives in the current user's profile, inheriting its ACL.
    // The vault and cloud snapshots are encrypted before being written.
    #[cfg(windows)] {if fs::metadata(path)?.is_dir(){Ok(())}else{Err(io::Error::new(io::ErrorKind::InvalidInput,"Dossier requis"))}}
}
pub fn private_open(path:&Path)->io::Result<fs::File>{
    let mut op=fs::OpenOptions::new();op.write(true).create_new(true);
    #[cfg(unix)] op.mode(0o600);
    op.open(path)
}
pub async fn private_async_open(path:&Path)->io::Result<tokio::fs::File>{
    let mut op=tokio::fs::OpenOptions::new();op.write(true).create_new(true);
    #[cfg(unix)] op.mode(0o600);
    op.open(path).await
}
pub async fn private_mkdir(path:&Path)->io::Result<()>{
    let mut b=tokio::fs::DirBuilder::new();
    #[cfg(unix)] b.mode(0o700);
    b.create(path).await
}
pub fn sync_dir(path:&Path)->io::Result<()>{
    #[cfg(unix)] {fs::File::open(path)?.sync_all()}
    #[cfg(windows)] {let _=path;Ok(())} // Windows does not permit opening a directory through std::File.
}
pub fn local_permissions(meta:&fs::Metadata)->Option<String>{
    #[cfg(unix)] {Some(format!("{:04o}",meta.permissions().mode()&0o7777))}
    #[cfg(windows)] {let _=meta;None}
}
// Windows remote names must not become drive paths, device paths or alternate data streams.
#[cfg(windows)]
pub fn safe_local_name(name:&str)->bool{
    if name.is_empty()||name.contains(['\\', '/', ':','*','?','"','<','>','|'])||name.chars().any(|c|c.is_control())||name.ends_with(['.',' ']){return false}
    let first=name.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    !matches!(first.as_str(),"CON"|"PRN"|"AUX"|"NUL"|"CONIN$"|"CONOUT$") &&
    !["COM","LPT"].iter().any(|p|first.strip_prefix(p).is_some_and(|n|matches!(n,"0"|"1"|"2"|"3"|"4"|"5"|"6"|"7"|"8"|"9"|"¹"|"²"|"³")))
}
pub fn validate_local_path(p:&Path)->crate::Result<()>{
    if !p.is_absolute(){return Err("Chemin local absolu requis".into())}
    #[cfg(windows)] {
        use std::path::{Component,Prefix};
        let mut components=p.components();
        if !matches!(components.next(),Some(Component::Prefix(prefix)) if matches!(prefix.kind(),Prefix::Disk(_)|Prefix::UNC(_,_)|Prefix::VerbatimDisk(_)|Prefix::VerbatimUNC(_,_))){return Err("Chemin Windows invalide".into())}
        for c in components{
            match c{
                Component::RootDir=>{},
                Component::Normal(n) if n.to_str().is_some_and(safe_local_name)=>{},
                _=>return Err("Nom de fichier Windows non pris en charge".into())
            }
        }
    }
    Ok(())
}
pub fn local_reparse_point(m:&fs::Metadata)->bool{
    #[cfg(windows)] {use std::os::windows::fs::MetadataExt;m.file_attributes()&0x400!=0}
    #[cfg(not(windows))] {m.file_type().is_symlink()}
}
pub fn local_path_string(path:&Path)->crate::Result<String>{
    let s=crate::remote::path_string(path)?;
    #[cfg(windows)] {
        let s=if let Some(rest)=s.strip_prefix(r"\\?\UNC\"){format!("//{rest}")}else if let Some(rest)=s.strip_prefix(r"\\?\"){rest.to_owned()}else{s};
        Ok(s.replace('\\',"/"))
    }
    #[cfg(not(windows))] {Ok(s)}
}
pub fn open_browser(url:&str)->crate::Result<()>{
    #[cfg(windows)] {use std::os::windows::ffi::OsStrExt;let url:Vec<u16>=std::ffi::OsStr::new(url).encode_wide().chain(Some(0)).collect();let result=unsafe{windows_sys::Win32::UI::Shell::ShellExecuteW(std::ptr::null_mut(),std::ptr::null(),url.as_ptr(),std::ptr::null(),std::ptr::null(),1)};if result as usize>32{Ok(())}else{Err("Navigateur système indisponible".into())}}
    #[cfg(not(windows))] {Command::new("/usr/bin/xdg-open").arg(url).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().map(|mut child|{std::thread::spawn(move||{let _=child.wait();});}).map_err(crate::err)}
}
#[cfg(all(test,windows))]
mod tests{
    use super::*;
    #[test]fn windows_paths(){
        for n in ["NUL","COM1.txt","LPT²","a:b","a\\b","a."]{assert!(!safe_local_name(n));}
        assert!(safe_local_name("normal.txt"));
        assert!(validate_local_path(Path::new(r"C:\Users\demo\file.txt")).is_ok());
        assert!(validate_local_path(Path::new(r"\\.\PhysicalDrive0")).is_err());
    }
}
