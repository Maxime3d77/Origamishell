//! GitHub Releases updater. Downloads are restricted to our repository,
//! verified against the GitHub-generated asset digest, and never run automatically.
use crate::{err,Result};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::{fs::{self,File},io::Read,path::{Path,PathBuf},process::{Command,Stdio},time::Duration,os::unix::fs::{MetadataExt,PermissionsExt}};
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
pub struct UpdateStatus{pub current:String,pub latest:Option<Release>,pub can_install_appimage:bool}
#[derive(Clone,Serialize)]
#[serde(rename_all="camelCase")]
pub struct Progress{pub phase:&'static str,pub bytes:u64,pub total:u64}
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct Installed{pub path:String,pub backup:Option<String>,pub installed:bool,pub kind:String}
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
    let kind=if a.name==format!("OrigamiShell_{v}_amd64.AppImage"){"appimage"}else if a.name==format!("OrigamiShell_{v}_amd64.deb"){"deb"}else{return None};
    if a.size==0||a.size>MAX_ASSET{return None}
    let digest=a.digest.as_ref()?.strip_prefix("sha256:")?;
    if digest.len()!=64||!digest.bytes().all(|c|c.is_ascii_hexdigit()){return None}
    let url=format!("{REPO}/releases/download/{tag}/{}",a.name);
    if a.browser_download_url!=url{return None}
    Some(Asset{name:a.name.clone(),size:a.size,kind:kind.into(),digest:digest.to_ascii_lowercase(),url})
}
fn select(json:&[u8],current:&str)->Result<Option<Release>>{
    if json.len() as u64>MAX_JSON{return Err("Réponse GitHub trop volumineuse".into())}
    let (a,b,c)=version(current).ok_or("Version locale invalide")?;
    let local=(a,b,c,0);
    let all:Vec<GitRelease>=serde_json::from_slice(json).map_err(err)?;
    let mut best=None;
    for r in all.iter().filter(|r|!r.draft){
        let Some((v,order))=tag_version(&r.tag_name) else{continue};
        if r.prerelease!=(order.3==0)||order<=local{continue}
        let assets:Vec<_>=r.assets.iter().filter_map(|a|valid_asset(a,&r.tag_name,v)).collect();
        if assets.is_empty(){continue}
        if best.as_ref().is_none_or(|(old,_)|order>*old){best=Some((order,Release{version:v.into(),tag:r.tag_name.clone(),assets}));}
    }
    Ok(best.map(|(_,r)|r))
}
fn curl()->Command{
    let mut c=Command::new("/usr/bin/curl");
    // Ignore .curlrc. Enforce HTTPS and the system TLS trust store.
    c.args(["-q","--fail","--silent","--show-error","--proto","=https","--proto-redir","=https","--connect-timeout","10","--user-agent","OrigamiShell-Updater"]);
    c
}
fn latest()->Result<Option<Release>>{
    if std::env::consts::ARCH!="x86_64"{return Err("Les paquets GitHub actuels ciblent Linux x86_64".into())}
    let out=curl().args(["--max-time","25","--max-filesize",&MAX_JSON.to_string(),"--header","Accept: application/vnd.github+json","--url",API]).output().map_err(|e|format!("Vérification GitHub impossible (curl requis) : {e}"))?;
    if !out.status.success(){return Err("GitHub indisponible ou limite API atteinte. Réessayez plus tard.".into())}
    select(&out.stdout,CURRENT)
}
fn uid()->Result<u32>{
    let status=fs::read_to_string("/proc/self/status").map_err(err)?;
    status.lines().find(|line|line.starts_with("Uid:")).and_then(|line|line.split_whitespace().nth(2)).and_then(|v|v.parse().ok()).ok_or("UID indisponible".into())
}
fn appimage_magic(path:&Path)->Result<bool>{
    let mut f=File::open(path).map_err(err)?;
    let mut buf=[0;11];f.read_exact(&mut buf).map_err(err)?;
    Ok(&buf[..4]==b"\x7fELF"&&&buf[8..11]==b"AI\x02")
}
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
pub fn check()->Result<UpdateStatus>{
    let latest=latest()?;
    Ok(UpdateStatus{current:CURRENT.into(),latest,can_install_appimage:owned_appimage().is_ok()})
}
fn verify(path:&Path,asset:&Asset)->Result<()>{
    let mut f=File::open(path).map_err(err)?;
    if f.metadata().map_err(err)?.len()!=asset.size{return Err("Taille du téléchargement incorrecte".into())}
    let mut h=Sha256::new();let mut b=[0u8;65536];
    loop{let n=f.read(&mut b).map_err(err)?;if n==0{break}h.update(&b[..n]);}
    if format!("{:x}",h.finalize())!=asset.digest{return Err("Empreinte SHA-256 incorrecte ; fichier refusé".into())}
    if asset.kind=="appimage"&&!appimage_magic(path)?{return Err("Format AppImage invalide".into())}
    if asset.kind=="deb"{let mut f=File::open(path).map_err(err)?;let mut b=[0;8];f.read_exact(&mut b).map_err(err)?;if &b!=b"!<arch>\n"{return Err("Format DEB invalide".into())}}
    Ok(())
}
fn download(asset:&Asset,tmp:&Path,mut progress:impl FnMut(Progress)->bool)->Result<()>{
    let mut child=curl().args(["--location","--max-redirs","4","--max-time","900","--max-filesize",&asset.size.to_string(),"--output"])
        .arg(tmp).arg("--url").arg(&asset.url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(err)?;
    loop{
        let bytes=fs::metadata(tmp).map(|m|m.len()).unwrap_or_default();
        if bytes>asset.size||!progress(Progress{phase:"download",bytes,total:asset.size}){
            let _=child.kill();let _=child.wait();
            return Err("Téléchargement annulé ou taille dépassée".into())
        }
        if let Some(status)=child.try_wait().map_err(err)?{
            if !status.success(){return Err("Téléchargement GitHub interrompu".into())}
            break
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    if !progress(Progress{phase:"verify",bytes:asset.size,total:asset.size}){return Err("Téléchargement annulé".into())}
    verify(tmp,asset)
}
pub fn apply(expected_tag:&str,kind:&str,destination:Option<&Path>,install:bool,progress:impl FnMut(Progress)->bool)->Result<Installed>{
    let release=latest()?.ok_or("Aucune version plus récente disponible")?;
    if release.tag!=expected_tag{return Err("La version GitHub a changé ; vérifiez à nouveau avant de télécharger".into())}
    let asset=release.assets.iter().find(|a|a.kind==kind).ok_or("Paquet GitHub non disponible ou non vérifiable")?;
    let path=if install{
        if kind!="appimage"{return Err("Seule une AppImage personnelle peut être remplacée sans root".into())}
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
    Ok(Installed{path:path.to_string_lossy().into_owned(),backup,installed:install,kind:kind.into()})
}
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
pub fn open_deb(expected_tag:&str,path:&Path)->Result<()>{
    let release=latest()?.ok_or("Aucune version plus récente disponible")?;
    if release.tag!=expected_tag{return Err("La version GitHub a changé ; vérifiez de nouveau le paquet".into())}
    let asset=release.assets.iter().find(|a|a.kind=="deb").ok_or("Paquet DEB non disponible")?;
    if !path.is_absolute()||path.file_name().and_then(|n|n.to_str())!=Some(asset.name.as_str()){return Err("Chemin de paquet invalide".into())}
    verify(path,asset)?;
    Command::new("/usr/bin/xdg-open").arg(path).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(err)?;
    Ok(())
}
#[cfg(test)]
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
        let found=select(&data,"0.4.3").unwrap().unwrap();
        assert_eq!(found.version,"0.4.10");
        assert!(select(&data,"0.4.11").unwrap().is_none());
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
