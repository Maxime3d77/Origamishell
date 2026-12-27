//! GitHub Releases updater. Downloads are restricted to our repository,
//! verified against the GitHub-generated asset digest. Installations require explicit user approval.
use crate::{err,Result};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::{fs::{self,File},io::{Read,Write},path::{Path,PathBuf},process::{Command,Stdio},time::{Duration,Instant}};
#[cfg(unix)] use std::os::unix::fs::{MetadataExt,PermissionsExt};
const REPO:&str="https://github.com/Maxime3d77/Origamishell";
const API:&str="https://api.github.com/repos/Maxime3d77/Origamishell/releases?per_page=30";
const MAX_ASSET:u64=500*1024*1024;
const MAX_JSON:u64=2*1024*1024;
pub const CURRENT:&str=env!("CARGO_PKG_VERSION");
#[derive(Deserialize)]
struct GitRelease{tag_name:String,draft:bool,prerelease:bool,assets:Vec<GitAsset>}
#[derive(Deserialize)]
struct GitAsset{name:String,size:u64,digest:Option<String>,browser_download_url:String}
#[derive(Clone,Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct Asset{pub name:String,pub size:u64,pub kind:String,#[serde(skip_serializing)] digest:String,#[serde(skip_serializing)] url:String}
#[derive(Clone,Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct Release{pub version:String,pub tag:String,pub assets:Vec<Asset>}
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct UpdateStatus{pub current:String,pub latest:Option<Release>,pub installation:Installation}
#[derive(Clone,Debug,Serialize,PartialEq,Eq)]
#[serde(rename_all="camelCase")]
pub struct Installation {
    pub kind: &'static str,
    pub method: &'static str,
    pub can_install: bool,
    pub detail: String,
    #[serde(skip_serializing)] path: Option<PathBuf>,
}
#[derive(Clone,Serialize)]
#[serde(rename_all="camelCase")]
pub struct Progress{pub phase:&'static str,pub bytes:u64,pub total:u64}
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct Installed{pub path:String,pub backup:Option<String>,pub installed:bool,pub kind:String,pub message:Option<String>}
fn version(v:&str)->Option<(u32,u32,u32)>{
    let mut fields=v.split('.');
    let mut nums=[0;3];
    for n in &mut nums{
        let field=fields.next()?;
        if field.is_empty()||field.len()>9||!field.bytes().all(|c|c.is_ascii_digit())||field.len()>1&&field.starts_with('0'){return None}
        *n=field.parse().ok()?;
    }
    if fields.next().is_some(){None}else{Some((nums[0],nums[1],nums[2]))}
}
fn tag_version(tag:&str)->Option<(&str,(u32,u32,u32,u8))>{
    let v=tag.strip_prefix('v')?;
    let (v,rank)=match v.strip_suffix("-alpha"){Some(v)=>(v,0),None=>(v,1)};
    let (a,b,c)=version(v)?;
    Some((v,(a,b,c,rank)))
}
fn valid_asset(a:&GitAsset,tag:&str,v:&str)->Option<Asset>{
    let kind=if a.name==format!("OrigamiShell_{v}_amd64.AppImage"){"appimage"}else if a.name==format!("OrigamiShell_{v}_amd64.deb"){"deb"}else if a.name==format!("OrigamiShell_{v}_x64-setup.exe"){"nsis"}else{return None};
    if a.size==0||a.size>MAX_ASSET{return None}
    let digest=a.digest.as_ref()?.strip_prefix("sha256:")?;
    if digest.len()!=64||!digest.bytes().all(|c|c.is_ascii_hexdigit()){return None}
    let url=format!("{REPO}/releases/download/{tag}/{}",a.name);
    if a.browser_download_url!=url{return None}
    Some(Asset{name:a.name.clone(),size:a.size,kind:kind.into(),digest:digest.to_ascii_lowercase(),url})
}
fn select(json:&[u8],current:&str,kind:Option<&str>)->Result<Option<Release>>{
    if json.len() as u64>MAX_JSON{return Err("Réponse GitHub trop volumineuse".into())}
    let (a,b,c)=version(current).ok_or("Version locale invalide")?;
    let local=(a,b,c,0);
    let all:Vec<GitRelease>=serde_json::from_slice(json).map_err(err)?;
    let mut best=None;
    for r in all.iter().filter(|r|!r.draft){
        let Some((v,order))=tag_version(&r.tag_name) else{continue};
        if r.prerelease!=(order.3==0)||order<=local{continue}
        let assets:Vec<_>=r.assets.iter().filter_map(|a|valid_asset(a,&r.tag_name,v)).filter(|a|if cfg!(windows){a.kind=="nsis"}else{a.kind!="nsis"}).collect();
        if assets.is_empty() || kind.is_some_and(|k|!assets.iter().any(|a|a.kind==k)){continue}
        if best.as_ref().is_none_or(|(old,_)|order>*old){best=Some((order,Release{version:v.into(),tag:r.tag_name.clone(),assets}));}
    }
    Ok(best.map(|(_,r)|r))
}
fn latest(kind:Option<&str>)->Result<Option<Release>>{
    if std::env::consts::ARCH!="x86_64"{return Err("Les paquets GitHub actuels ciblent x86_64".into())}
    let client=crate::http::client(false,Duration::from_secs(25),false)?;
    let response=client.get(API).header("Accept","application/vnd.github+json").send().map_err(|e|crate::http::send_error(e,false))?;
    if !response.status().is_success(){return Err("GitHub indisponible ou limite API atteinte. Réessayez plus tard.".into())}
    select(&crate::http::read_bounded(response,MAX_JSON)?,CURRENT,kind)
}
#[cfg(unix)]
fn uid()->Result<u32>{
    let status=fs::read_to_string("/proc/self/status").map_err(err)?;
    status.lines().find(|line|line.starts_with("Uid:")).and_then(|line|line.split_whitespace().nth(2)).and_then(|v|v.parse().ok()).ok_or("UID indisponible".into())
}
fn appimage_magic(path:&Path)->Result<bool>{
    let mut f=File::open(path).map_err(err)?;
    let mut buf=[0;11];f.read_exact(&mut buf).map_err(err)?;
    Ok(&buf[..4]==b"\x7fELF"&&&buf[8..11]==b"AI\x02")
}
#[cfg(unix)]
fn owned_appimage()->Result<PathBuf>{
    let path=PathBuf::from(std::env::var_os("APPIMAGE").ok_or("OrigamiShell n'est pas lancé depuis une AppImage")?);
    if !path.is_absolute(){return Err("Chemin AppImage non absolu".into())}
    let path=fs::canonicalize(&path).map_err(err)?;
    let m=fs::symlink_metadata(&path).map_err(err)?;
    let parent=path.parent().ok_or("Dossier AppImage indisponible")?;
    let p=fs::metadata(parent).map_err(err)?;
    let uid=uid()?;
    if uid==0||!m.is_file()||m.uid()!=uid||m.mode()&0o7000!=0||m.mode()&0o100==0||m.mode()&0o022!=0||p.uid()!=uid||p.mode()&0o022!=0||!appimage_magic(&path)?{
        return Err("Placez votre AppImage dans un dossier personnel accessible uniquement en écriture à votre compte".into())
    }
    Ok(path)
}
const DEB_PACKAGE:&str="origami-shell";
const APT:&str="/usr/bin/apt-get";
const PKEXEC:&str="/usr/bin/pkexec";
const PKCON:&str="/usr/bin/pkcon";
#[cfg(unix)]
fn executable(path:&str)->bool{
    fs::metadata(path).is_ok_and(|m|m.is_file()&&m.mode()&0o111!=0)
}
#[cfg(unix)]
fn package_owner_matches(output:&str,path:&Path)->bool{
    output.lines().any(|line|line.split_once(": ").is_some_and(|(package,file)|
        matches!(package,"origami-shell"|"origami-shell:amd64") && Path::new(file)==path))
}
#[cfg(unix)]
fn installed_deb_version()->Result<String>{
    let out=Command::new("/usr/bin/dpkg-query").args(["-W","-f=${db:Status-Abbrev}\t${Version}","--",DEB_PACKAGE]).output().map_err(err)?;
    if !out.status.success(){return Err("Paquet OrigamiShell non installé".into())}
    parse_deb_status(&String::from_utf8_lossy(&out.stdout))
}
#[cfg(unix)]
fn parse_deb_status(line:&str)->Result<String>{
    let (status,version)=line.split_once('\t').ok_or("État du paquet illisible")?;
    let version=version.trim();
    if status!="ii "||version.is_empty(){return Err("Paquet OrigamiShell non configuré".into())}
    Ok(version.into())
}
#[cfg(unix)]
fn deb_owner(path:&Path)->bool{
    // Match the exact installed executable, not just the presence of APT or the distro name.
    if path!=Path::new("/usr/bin/origamishell"){return false}
    let Ok(out)=Command::new("/usr/bin/dpkg-query").args(["-S","--"]).arg(path).output() else{return false};
    out.status.success() && package_owner_matches(&String::from_utf8_lossy(&out.stdout),path) && installed_deb_version().is_ok()
}
#[cfg(unix)]
pub fn detect_installation()->Installation{
    if std::env::var_os("APPIMAGE").is_some(){
        return match owned_appimage(){
            Ok(path)=>Installation{kind:"appimage",method:"replace",can_install:true,detail:"AppImage personnelle · aucune autorisation administrateur".into(),path:Some(path)},
            Err(e)=>Installation{kind:"appimage",method:"manual",can_install:false,detail:e,path:None},
        };
    }
    if let Ok(path)=std::env::current_exe(){
        if deb_owner(&path){
            let (method,can_install,detail)=if uid()==Ok(0)&&executable(APT){
                ("apt-root",true,"Paquet DEB · installation système")
            }else if executable(PKEXEC)&&executable(APT){
                ("apt",true,"Paquet DEB · autorisation administrateur via le système")
            }else if executable(PKCON){
                ("packagekit",true,"Paquet DEB · installation via PackageKit")
            }else{
                ("manual",false,"Paquet DEB · aucun agent d’installation graphique détecté")
            };
            return Installation{kind:"deb",method,can_install,detail:detail.into(),path:Some(path)}
        }
        // User-built executables and foreign package formats are not silently replaced.
        return Installation{kind:"unknown",method:"manual",can_install:false,detail:"Exécutable non géré par les paquets GitHub actuels".into(),path:None};
    }
    Installation{kind:"unknown",method:"manual",can_install:false,detail:"Type d’installation indéterminé".into(),path:None}
}
pub fn check()->Result<UpdateStatus>{
    let installation=detect_installation();
    let kind=if installation.kind=="unknown"{None}else{Some(installation.kind)};
    let latest=latest(kind)?;
    Ok(UpdateStatus{current:CURRENT.into(),latest,installation})
}
fn verify(path:&Path,asset:&Asset)->Result<()>{
    let mut f=File::open(path).map_err(err)?;
    if f.metadata().map_err(err)?.len()!=asset.size{return Err("Taille du téléchargement incorrecte".into())}
    let mut h=Sha256::new();let mut b=[0u8;65536];
    loop{let n=f.read(&mut b).map_err(err)?;if n==0{break}h.update(&b[..n]);}
    if format!("{:x}",h.finalize())!=asset.digest{return Err("Empreinte SHA-256 incorrecte ; fichier refusé".into())}
    if asset.kind=="appimage"&&!appimage_magic(path)?{return Err("Format AppImage invalide".into())}
    if asset.kind=="deb"{let mut f=File::open(path).map_err(err)?;let mut b=[0;8];f.read_exact(&mut b).map_err(err)?;if &b!=b"!<arch>\n"{return Err("Format DEB invalide".into())}}
    if asset.kind=="nsis"{let mut f=File::open(path).map_err(err)?;let mut b=[0;2];f.read_exact(&mut b).map_err(err)?;if &b!=b"MZ"{return Err("Format EXE invalide".into())}}
    Ok(())
}
fn download(asset:&Asset,tmp:&Path,mut progress:impl FnMut(Progress)->bool)->Result<()>{
    let client=crate::http::client(false,Duration::from_secs(30),true)?;
    let deadline=Instant::now()+Duration::from_secs(900);
    let mut response=client.get(&asset.url).send().map_err(|e|crate::http::send_error(e,false))?;
    if !response.status().is_success()||response.content_length().is_some_and(|n|n!=asset.size){return Err("Réponse de téléchargement GitHub invalide.".into())}
    let mut file=fs::OpenOptions::new().write(true).truncate(true).open(tmp).map_err(err)?;
    let mut buf=[0u8;65536];let mut bytes=0u64;let mut last=Instant::now()-Duration::from_secs(1);
    loop{
        if Instant::now()>deadline{return Err("Délai de téléchargement GitHub dépassé.".into())}
        if last.elapsed()>=Duration::from_millis(150){
            if !progress(Progress{phase:"download",bytes,total:asset.size}){return Err("Téléchargement annulé".into())}
            last=Instant::now();
        }
        let n=response.read(&mut buf).map_err(|_|"Téléchargement GitHub interrompu.")?;
        if n==0{break}
        bytes+=n as u64;
        if bytes>asset.size{return Err("Téléchargement trop volumineux.".into())}
        file.write_all(&buf[..n]).map_err(err)?;
    }
    file.sync_all().map_err(err)?;
    if !progress(Progress{phase:"verify",bytes:asset.size,total:asset.size}){return Err("Téléchargement annulé".into())}
    verify(tmp,asset)
}
#[cfg(unix)]
fn deb_metadata(path:&Path,version:&str)->Result<()>{
    for (field,expected) in [("Package",DEB_PACKAGE),("Version",version),("Architecture","amd64")]{
        let out=Command::new("/usr/bin/dpkg-deb").arg("-f").arg(path).arg(field).output().map_err(err)?;
        if !out.status.success()||String::from_utf8_lossy(&out.stdout).trim()!=expected{
            return Err(format!("Métadonnée DEB incorrecte : {field}"))
        }
    }
    Ok(())
}
#[cfg(unix)]
fn deb_installer(method:&str,path:&Path)->Result<Command>{
    if !path.is_absolute(){return Err("Chemin de paquet invalide".into())}
    let mut command=match method{
        "apt"=>{let mut cmd=Command::new(PKEXEC);cmd.args(["--disable-internal-agent",APT,"--yes","--no-remove","install"]);cmd}
        "apt-root"=>{let mut cmd=Command::new(APT);cmd.args(["--yes","--no-remove","install"]);cmd}
        "packagekit"=>{let mut cmd=Command::new(PKCON);cmd.args(["--noninteractive","--allow-untrusted","install-local"]);cmd}
        _=>return Err("Installation graphique indisponible".into())
    };
    command.arg(path).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    Ok(command)
}
#[cfg(unix)]
fn install_deb(asset:&Asset,release:&Release,installation:&Installation,mut progress:impl FnMut(Progress)->bool)->Result<Installed>{
    let target=installation.path.as_ref().ok_or("Exécutable introuvable")?;
    // Private directory, non-predictable name, no shell interpolation.
    let folder=tempfile::Builder::new().prefix("origami-update-").tempdir_in("/tmp").map_err(err)?;
    fs::set_permissions(folder.path(),fs::Permissions::from_mode(0o700)).map_err(err)?;
    let path=folder.path().join(&asset.name);
    let tmp=tempfile::NamedTempFile::new_in(folder.path()).map_err(err)?;
    download(asset,tmp.path(),&mut progress)?;
    tmp.as_file().sync_all().map_err(err)?;
    tmp.persist_noclobber(&path).map_err(err)?;
    deb_metadata(&path,&release.version)?;
    if detect_installation()!=*installation{return Err("Le type d’installation a changé ; relancez OrigamiShell".into())}
    if !progress(Progress{phase:"install",bytes:asset.size,total:asset.size}){return Err("Installation annulée".into())}
    // apt/PackageKit may prompt via the session's system authentication agent, never our UI.
    let outcome=match deb_installer(installation.method,&path){
        Ok(mut cmd)=>cmd.output(),
        Err(e)=>{
            let _=folder.keep();
            return Ok(Installed{path:path.to_string_lossy().into_owned(),backup:None,installed:false,kind:"deb".into(),message:Some(format!("{e}. Le paquet vérifié est disponible pour une installation manuelle."))})
        }
    };
    // No graphical polkit agent: use the system terminal for sudo authentication.
    // Do not retry an explicit cancellation (126); never collect passwords here.
    let outcome=if installation.method=="apt" && outcome.as_ref().is_ok_and(|o|o.status.code()==Some(127)) && Path::new("/usr/bin/x-terminal-emulator").is_file() && Path::new("/usr/bin/sudo").is_file() {
        verify(&path,asset)?;
        deb_metadata(&path,&release.version)?;
        Command::new("/usr/bin/x-terminal-emulator").args(["-e","/usr/bin/sudo",APT,"--yes","--no-remove","install"]).arg(&path).stdin(Stdio::null()).output()
    }else{outcome};
    let installed=installed_deb_version().is_ok_and(|v|v==release.version);
    if installed {
        return Ok(Installed{path:target.to_string_lossy().into_owned(),backup:None,installed:true,kind:"deb".into(),message:None})
    }
    let message=match outcome {
        Ok(o) if o.status.code()==Some(126)=>"Autorisation administrateur annulée.".into(),
        Ok(o) if o.status.code()==Some(127)=>"Autorisation graphique indisponible ou refusée.".into(),
        Ok(o)=>{
            // Keep a short useful error without dumping unlimited package-manager output to the UI.
            let error=String::from_utf8_lossy(&o.stderr);
            let detail=error.lines().rev().find(|line|!line.trim().is_empty()).unwrap_or("Vérifiez le gestionnaire de paquets.");
            let detail:String=detail.chars().filter(|c|!c.is_control()).take(350).collect();
            format!("Installation non confirmée (code {}). {detail}",o.status.code().unwrap_or(-1))
        }
        Err(e)=>format!("Impossible de démarrer le gestionnaire de paquets : {e}")
    };
    // Retain the already verified file for an explicit retry via the system's package handler.
    let _=folder.keep();
    Ok(Installed{path:path.to_string_lossy().into_owned(),backup:None,installed:false,kind:"deb".into(),message:Some(message)})
}
#[cfg(unix)]
pub fn apply(expected_tag:&str,kind:&str,destination:Option<&Path>,install:bool,progress:impl FnMut(Progress)->bool)->Result<Installed>{
    let release=latest(Some(kind))?.ok_or("Aucune version plus récente disponible")?;
    if release.tag!=expected_tag{return Err("La version GitHub a changé ; vérifiez à nouveau avant de télécharger".into())}
    let asset=release.assets.iter().find(|a|a.kind==kind).ok_or("Paquet GitHub non disponible ou non vérifiable")?;
    let installation=detect_installation();
    if install {
        if installation.kind!=kind || (kind!="deb"&&!installation.can_install){return Err("Installation non compatible avec le format détecté".into())}
        if kind=="deb"{return install_deb(asset,&release,&installation,progress)}
    }
    let path=if install{
        if kind!="appimage"{return Err("Format d’installation non pris en charge".into())}
        owned_appimage()?
    }else{
        let dest=destination.ok_or("Destination requise")?;
        if !dest.is_absolute()||dest.file_name().and_then(|n|n.to_str())!=Some(asset.name.as_str()){
            return Err(format!("Sélectionnez un chemin absolu nommé {}",asset.name))
        }
        if fs::symlink_metadata(dest).is_ok(){return Err("Le fichier de destination existe déjà ; aucun écrasement".into())}
        dest.to_owned()
    };
    let dir=path.parent().ok_or("Dossier de destination indisponible")?;
    let tmp=tempfile::NamedTempFile::new_in(dir).map_err(err)?;
    download(asset,tmp.path(),progress)?;
    if kind=="appimage"{fs::set_permissions(tmp.path(),fs::Permissions::from_mode(0o700)).map_err(err)?;}
    tmp.as_file().sync_all().map_err(err)?;
    if install && owned_appimage()?!=path{return Err("Chemin AppImage modifié ; mise à jour refusée".into())}
    let backup=commit_verified(tmp,&path,install,CURRENT)?;
    Ok(Installed{path:path.to_string_lossy().into_owned(),backup,installed:install,kind:kind.into(),message:None})
}
#[cfg(unix)]
fn commit_verified(tmp:tempfile::NamedTempFile,path:&Path,install:bool,current:&str)->Result<Option<String>>{
    let dir=path.parent().ok_or("Dossier de destination indisponible")?;
    let backup=if install{
        let name=path.file_name().and_then(|n|n.to_str()).ok_or("Nom AppImage invalide")?;
        let backup=dir.join(format!("{name}.previous-{current}"));
        // Ensure the old inode remains available, then atomically replace the pathname.
        fs::hard_link(path,&backup).map_err(|e|format!("Impossible de conserver l'AppImage précédente : {e}"))?;
        if let Err(e)=tmp.persist(path){let _=fs::remove_file(&backup);return Err(err(e))}
        Some(backup.to_string_lossy().into_owned())
    }else{tmp.persist_noclobber(path).map_err(err)?;None};
    // Best-effort sync of the containing directory on filesystems supporting it.
    let _=File::open(dir).and_then(|f|f.sync_all());
    Ok(backup)
}
/// Launch the desktop's normal package handler after rechecking the file.
#[cfg(unix)]
pub fn open_deb(expected_tag:&str,path:&Path)->Result<()>{
    let release=latest(Some("deb"))?.ok_or("Aucune version plus récente disponible")?;
    if release.tag!=expected_tag{return Err("La version GitHub a changé ; vérifiez de nouveau le paquet".into())}
    let asset=release.assets.iter().find(|a|a.kind=="deb").ok_or("Paquet DEB non disponible")?;
    if !path.is_absolute()||path.file_name().and_then(|n|n.to_str())!=Some(asset.name.as_str()){return Err("Chemin de paquet invalide".into())}
    verify(path,asset)?;deb_metadata(path,&release.version)?;
    Command::new("/usr/bin/xdg-open").arg(path).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(err)?;
    Ok(())
}
#[cfg(windows)]
pub fn detect_installation()->Installation{Installation{kind:"nsis",method:"installer",can_install:true,detail:"Windows x64 · installateur utilisateur".into(),path:None}}
#[cfg(windows)]
pub fn apply(expected_tag:&str,kind:&str,destination:Option<&Path>,install:bool,progress:impl FnMut(Progress)->bool)->Result<Installed>{
    if kind!="nsis"{return Err("Installateur Windows requis".into())}
    let release=latest(Some(kind))?.ok_or("Aucune version plus récente disponible")?;
    if release.tag!=expected_tag{return Err("La version GitHub a changé".into())}
    let asset=release.assets.iter().find(|a|a.kind==kind).ok_or("Installateur non disponible")?;
    let folder=if install{Some(tempfile::Builder::new().prefix("origami-update-").tempdir().map_err(err)?)}else{None};
    let path=if let Some(f)=&folder{f.path().join(&asset.name)}else{destination.ok_or("Destination requise")?.to_owned()};
    if !path.is_absolute()||path.file_name().and_then(|n|n.to_str())!=Some(asset.name.as_str()){return Err("Chemin de destination invalide".into())}
    let tmp=tempfile::NamedTempFile::new_in(path.parent().ok_or("Dossier requis")?).map_err(err)?;
    download(asset,tmp.path(),progress)?;tmp.as_file().sync_all().map_err(err)?;
    tmp.persist_noclobber(&path).map_err(err)?;
    if let Some(f)=folder{let _=f.keep();}
    Ok(Installed{path:path.to_string_lossy().into_owned(),backup:None,installed:false,kind:kind.into(),message:None})
}
#[cfg(windows)]
pub fn open_windows(expected_tag:&str,path:&Path)->Result<()>{
    let release=latest(Some("nsis"))?.ok_or("Aucune version plus récente disponible")?;
    if release.tag!=expected_tag{return Err("La version GitHub a changé".into())}
    let asset=release.assets.iter().find(|a|a.kind=="nsis").ok_or("Installateur indisponible")?;
    if !path.is_absolute()||path.file_name().and_then(|n|n.to_str())!=Some(asset.name.as_str()){return Err("Chemin invalide".into())}
    verify(path,asset)?;Command::new(path).spawn().map_err(err)?;Ok(())
}
#[cfg(not(windows))]
pub fn open_windows(_tag:&str,_path:&Path)->Result<()>{Err("Installateur réservé à Windows".into())}
#[cfg(windows)]
pub fn open_deb(_tag:&str,_path:&Path)->Result<()>{Err("Paquet réservé à Linux".into())}
#[cfg(all(test,unix))]
mod tests{
    use super::*;
    #[test]fn select_github_release(){
        fn release(tag:&str,v:&str,draft:bool,hash:&str,url:&str)->serde_json::Value{
            serde_json::json!({"tag_name":tag,"draft":draft,"prerelease":true,"assets":[{"name":format!("OrigamiShell_{v}_amd64.deb"),"size":18,"digest":hash,"browser_download_url":url}]})
        }
        let hash=format!("sha256:{}","a".repeat(64));
        let good=release("v0.4.10-alpha","0.4.10",false,&hash,&format!("{REPO}/releases/download/v0.4.10-alpha/OrigamiShell_0.4.10_amd64.deb"));
        let old=release("v0.4.2-alpha","0.4.2",false,&hash,&format!("{REPO}/releases/download/v0.4.2-alpha/OrigamiShell_0.4.2_amd64.deb"));
        let invalid=release("v9.0.0-alpha","9.0.0",false,&hash,"https://other.invalid/file.deb");
        let draft=release("v8.0.0-alpha","8.0.0",true,&hash,&format!("{REPO}/releases/download/v8.0.0-alpha/OrigamiShell_8.0.0_amd64.deb"));
        let no_hash=release("v7.0.0-alpha","7.0.0",false,"missing",&format!("{REPO}/releases/download/v7.0.0-alpha/OrigamiShell_7.0.0_amd64.deb"));
        let data=serde_json::to_vec(&vec![old,invalid,draft,no_hash,good]).unwrap();
        let found=select(&data,"0.4.3",Some("deb")).unwrap().unwrap();
        assert_eq!(found.version,"0.4.10");
        assert!(select(&data,"0.4.3",Some("appimage")).unwrap().is_none());
        assert!(select(&data,"0.4.11",None).unwrap().is_none());
    }
    #[test]fn deb_ownership_is_exact(){
        let path=Path::new("/usr/bin/origamishell");
        assert!(package_owner_matches("origami-shell: /usr/bin/origamishell\n",path));
        assert!(package_owner_matches("origami-shell:amd64: /usr/bin/origamishell\n",path));
        assert!(!package_owner_matches("other: /usr/bin/origamishell\n",path));
        assert!(!package_owner_matches("origami-shell: /usr/bin/origamishell-old\n",path));
    }
    #[test]fn deb_status_requires_configured_package(){
        assert_eq!(parse_deb_status("ii \t0.4.5").unwrap(),"0.4.5");
        assert!(parse_deb_status("iU \t0.4.5").is_err());
        assert!(parse_deb_status("iiR\t0.4.5").is_err());
    }
    #[test]fn real_deb_metadata_checked(){
        let folder=tempfile::tempdir().unwrap();
        let package=folder.path().join("package");
        fs::create_dir_all(package.join("DEBIAN")).unwrap();
        fs::write(package.join("DEBIAN/control"),
            "Package: origami-shell\nVersion: 0.4.5\nArchitecture: amd64\nMaintainer: Test <test@example.org>\nDescription: Test package\n").unwrap();
        let file=folder.path().join("test.deb");
        assert!(Command::new("/usr/bin/dpkg-deb").args(["--build","--root-owner-group"]).arg(&package).arg(&file).output().unwrap().status.success());
        assert!(deb_metadata(&file,"0.4.5").is_ok());
        assert!(deb_metadata(&file,"0.4.6").is_err());
    }
    #[test]fn installer_command_is_not_a_shell(){
        let path=Path::new("/tmp/package with spaces.deb");
        let command=deb_installer("apt",path).unwrap();
        assert_eq!(command.get_program(),PKEXEC);
        let args:Vec<_>=command.get_args().collect();
        assert_eq!(args,["--disable-internal-agent",APT,"--yes","--no-remove","install","/tmp/package with spaces.deb"]);
        assert!(deb_installer("apt",Path::new("relative.deb")).is_err());
    }
    #[test]fn atomic_replacement_preserves_old_file(){
        let dir=tempfile::tempdir().unwrap();
        let dst=dir.path().join("origami.AppImage");
        fs::write(&dst,b"old").unwrap();
        let tmp=tempfile::NamedTempFile::new_in(dir.path()).unwrap();
        fs::write(tmp.path(),b"new").unwrap();
        let backup=commit_verified(tmp,&dst,true,"0.4.3").unwrap().unwrap();
        assert_eq!(fs::read(&dst).unwrap(),b"new");
        assert_eq!(fs::read(&backup).unwrap(),b"old");
        let tmp=tempfile::NamedTempFile::new_in(dir.path()).unwrap();
        fs::write(tmp.path(),b"other").unwrap();
        assert!(commit_verified(tmp,&dst,false,"0.4.3").is_err());
        assert_eq!(fs::read(&dst).unwrap(),b"new");
    }
    #[test]fn verify_rejects_altered_files(){
        let dir=tempfile::tempdir().unwrap();let path=dir.path().join("test.deb");
        let bytes=b"!<arch>\noriginal";
        fs::write(&path,bytes).unwrap();
        let mut asset=Asset{name:"test.deb".into(),size:bytes.len() as u64,kind:"deb".into(),digest:format!("{:x}",Sha256::digest(bytes)),url:"".into()};
        assert!(verify(&path,&asset).is_ok());
        asset.digest="0".repeat(64);assert!(verify(&path,&asset).is_err());
        asset.size+=1;assert!(verify(&path,&asset).is_err());
    }
}
#[cfg(all(test,windows))]
mod windows_tests{
    use super::*;
    #[test]fn win_selects_only_nsis(){
        let data=serde_json::json!([{"tag_name":"v9.1.0-alpha","draft":false,"prerelease":true,"assets":[
            {"name":"OrigamiShell_9.1.0_x64-setup.exe","size":20,"digest":format!("sha256:{}","a".repeat(64)),"browser_download_url":format!("{REPO}/releases/download/v9.1.0-alpha/OrigamiShell_9.1.0_x64-setup.exe")},
            {"name":"OrigamiShell_9.1.0_amd64.deb","size":20,"digest":format!("sha256:{}","a".repeat(64)),"browser_download_url":format!("{REPO}/releases/download/v9.1.0-alpha/OrigamiShell_9.1.0_amd64.deb")}
        ]}]);
        let release=select(&serde_json::to_vec(&data).unwrap(),"0.7.0",Some("nsis")).unwrap().unwrap();
        assert_eq!(release.assets.len(),1);assert_eq!(release.assets[0].kind,"nsis");
    }
}
