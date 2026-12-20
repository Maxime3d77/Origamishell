//! HTTPS-only Nextcloud WebDAV snapshot transport. No secrets in command arguments or environment.
use crate::{err,Result};
use serde::{Deserialize,Serialize};
use std::{io::Write, path::Path, process::{Command,Stdio}, time::{SystemTime,UNIX_EPOCH}};
use zeroize::{Zeroize,ZeroizeOnDrop,Zeroizing};
use crate::vault::MAX_BACKUP;

#[derive(Serialize,Deserialize,Zeroize,ZeroizeOnDrop)]
pub struct SavedCredential {pub url:String,pub username:String,pub password:String}
#[derive(Serialize)]
pub struct BackupResult {pub filename:String,pub bytes:u64}
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct RestoreResult {pub folder:String,pub config_dir:String}

pub fn normalize_url(url:&str)->Result<String>{
    let trimmed=url.trim().trim_end_matches('/');
    let rest=trimmed.strip_prefix("https://").ok_or("Une adresse WebDAV HTTPS est requise")?;
    let (authority,path)=rest.split_once('/').ok_or("Indiquez le dossier WebDAV Nextcloud complet")?;
    if authority.is_empty()||authority.contains('@')||trimmed.len()>2048||
        trimmed.chars().any(|c|c.is_control()||c.is_whitespace()||matches!(c,'?'|'#'|'\\'))||
        !format!("/{path}/").contains("/remote.php/dav/files/"){
        return Err("Adresse WebDAV invalide : utilisez le lien HTTPS du dossier Nextcloud (sans identifiant dans l’URL)".into())
    }
    Ok(trimmed.into())
}
fn valid_filename(filename:&str)->bool{
    filename.starts_with("origamishell-")&&filename.ends_with(".osb")&&filename.len()<=100&&filename.bytes().all(|c|c.is_ascii_alphanumeric()||b"-.".contains(&c))&&!filename.contains("..")
}
pub fn validate_credential(credential:&SavedCredential)->Result<()> {
    normalize_url(&credential.url)?;
    if credential.username.is_empty()||credential.username.len()>200||credential.username.contains(':')||credential.username.chars().any(char::is_control)||
        credential.password.is_empty()||credential.password.len()>1024||credential.password.chars().any(char::is_control){
        return Err("Identifiant ou mot de passe d’application Nextcloud invalide".into())
    }
    Ok(())
}
fn auth_config(credential:&SavedCredential)->Result<Zeroizing<Vec<u8>>>{
    validate_credential(credential)?;
    let mut buffer=Zeroizing::new(Vec::new());
    buffer.extend_from_slice(b"user = \"");
    for (i,s) in [credential.username.as_str(),credential.password.as_str()].iter().enumerate(){
        if i==1{buffer.push(b':')}
        for b in s.bytes(){if b==b'"'||b==b'\\'{buffer.push(b'\\')}buffer.push(b)}
    }
    buffer.extend_from_slice(b"\"\n");
    Ok(buffer)
}
fn request(credential:&SavedCredential,filename:&str,upload:Option<&Path>,download:Option<&Path>)->Result<()> {
    if !valid_filename(filename){return Err("Nom de sauvegarde invalide".into())}
    let base=normalize_url(&credential.url)?;
    let url=format!("{base}/{filename}");
    let auth=auth_config(credential)?;
    // No redirects, no .curlrc, HTTPS only, TLS certificate verified by the system.
    let mut curl=Command::new("/usr/bin/curl");
    curl.args(["-q","--config","-","--basic","--silent","--show-error","--globoff","--proto","=https","--proto-redir","=https","--max-redirs","0","--connect-timeout","10","--max-time","120","--max-filesize",&MAX_BACKUP.to_string(),"--write-out","%{http_code}","--url",&url]);
    if let Some(path)=upload{
        curl.args(["--header","If-None-Match: *","--header","Content-Type: application/octet-stream","--upload-file"]).arg(path).args(["--output","/dev/null"]);
    } else if let Some(path)=download{curl.arg("--output").arg(path);}
    else{return Err("Opération WebDAV invalide".into())}
    let mut child=curl.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e|format!("curl indisponible : {e}"))?;
    let result=child.stdin.take().ok_or("Canal WebDAV indisponible").and_then(|mut s|s.write_all(&auth).map_err(|_|"Authentification WebDAV indisponible"));
    if result.is_err(){let _=child.kill();let _=child.wait();return Err("Authentification WebDAV impossible".into())}
    let out=child.wait_with_output().map_err(err)?;
    let code=String::from_utf8_lossy(&out.stdout);
    let status=code.trim().parse::<u16>().unwrap_or(0);
    if out.status.success() && ((upload.is_some() && matches!(status,200|201|204)) || (download.is_some()&&status==200)){return Ok(())}
    Err(match status{
        401|403=>"Nextcloud : accès refusé. Vérifiez le compte et le mot de passe d’application.".into(),
        404|409=>"Nextcloud : dossier ou sauvegarde introuvable. Créez le dossier dans Fichiers et vérifiez son URL WebDAV.".into(),
        412=>"Une sauvegarde du même nom existe déjà ; aucun écrasement demandé.".into(),
        300..=399=>"Nextcloud renvoie une redirection : indiquez l’URL HTTPS définitive du dossier.".into(),
        0=>"Connexion à Nextcloud impossible (réseau, certificat TLS, curl ou délai dépassé).".into(),
        _=>format!("Échec WebDAV (HTTP {status})")
    })
}
pub fn upload(credential:&SavedCredential,bytes:&[u8])->Result<BackupResult>{
    if bytes.len() as u64>MAX_BACKUP{return Err("Sauvegarde trop volumineuse".into())}
    let mut suffix=[0u8;8];getrandom::getrandom(&mut suffix).map_err(err)?;
    let nonce:String=suffix.iter().map(|b|format!("{b:02x}")).collect();
    let time=SystemTime::now().duration_since(UNIX_EPOCH).map_err(err)?.as_secs();
    let filename=format!("origamishell-{time}-{nonce}.osb");
    let mut temp=tempfile::NamedTempFile::new().map_err(err)?;
    temp.write_all(bytes).map_err(err)?;temp.as_file().sync_all().map_err(err)?;
    request(credential,&filename,Some(temp.path()),None)?;
    Ok(BackupResult{filename,bytes:bytes.len() as u64})
}
pub fn download(credential:&SavedCredential,filename:&str)->Result<Vec<u8>>{
    let temp=tempfile::NamedTempFile::new().map_err(err)?;
    request(credential,filename,None,Some(temp.path()))?;
    if std::fs::metadata(temp.path()).map_err(err)?.len()>MAX_BACKUP{return Err("Sauvegarde trop volumineuse".into())}
    std::fs::read(temp.path()).map_err(err)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn validates_webdav_and_filename(){
        assert_eq!(normalize_url("https://cloud.example/remote.php/dav/files/demo/OrigamiShell/").unwrap(),"https://cloud.example/remote.php/dav/files/demo/OrigamiShell");
        assert!(normalize_url("http://cloud.example/remote.php/dav/files/demo").is_err());
        assert!(normalize_url("https://user:pass@cloud.example/remote.php/dav/files/demo").is_err());
        assert!(normalize_url("https://cloud.example/remote.php/dav/files/demo?token=x").is_err());
        assert!(valid_filename("origamishell-12345-abcd.osb"));
        assert!(!valid_filename("../origamishell-123.osb"));
        let c=SavedCredential{url:"https://cloud.example/remote.php/dav/files/demo".into(),username:"demo".into(),password:"pass\"word\\x".into()};
        assert_eq!(auth_config(&c).unwrap().as_slice(),b"user = \"demo:pass\\\"word\\\\x\"\n");
    }
}
