//! HTTPS-only Nextcloud WebDAV snapshot transport. No secrets in command arguments or environment.
use crate::{err,Result};
use serde::{Deserialize,Serialize};
use std::{io::Write, path::Path, process::{Command,Stdio}, time::{SystemTime,UNIX_EPOCH,Instant,Duration}};
use zeroize::{Zeroize,ZeroizeOnDrop,Zeroizing};
use crate::vault::MAX_BACKUP;

#[derive(Serialize,Deserialize,Zeroize,ZeroizeOnDrop)]
pub struct SavedCredential {pub url:String,pub username:String,pub password:String,#[serde(skip)] pub quantum_required:bool}
#[derive(Serialize)]
pub struct BackupResult {pub filename:String,pub bytes:u64,pub removed:usize,pub retention_warning:Option<String>}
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
pub fn valid_filename(filename:&str)->bool{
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
fn pq_tls_backend(version:&str)->bool{
    version.split_whitespace().find_map(|s|s.strip_prefix("OpenSSL/")).is_some_and(|v|{
        let mut parts=v.split('.');let major=parts.next().and_then(|s|s.parse::<u32>().ok());
        let minor=parts.next().and_then(|s|s.parse::<u32>().ok());
        matches!((major,minor),(Some(3),Some(m)) if m>=5)||major.is_some_and(|m|m>3)
    })
}
fn apply_quantum_tls(curl:&mut Command,required:bool)->Result<()>{
    if !required{return Ok(())}
    let version=crate::platform::curl().arg("--version").output().map_err(err)?;
    if !version.status.success()||!pq_tls_backend(&String::from_utf8_lossy(&version.stdout)){
        return Err("Nextcloud post-quantique obligatoire : curl avec OpenSSL 3.5 ou supérieur requis (Schannel et autres moteurs non vérifiés). Aucun repli conventionnel.".into())
    }
    // A fresh curl process, TLS 1.3 exclusively, only the hybrid group; no classical fallback.
    curl.args(["--tlsv1.3","--tls-max","1.3","--curves","X25519MLKEM768"]);
    Ok(())
}
fn request(credential:&SavedCredential,filename:&str,upload:Option<&Path>,download:Option<&Path>)->Result<()> {
    if !valid_filename(filename){return Err("Nom de sauvegarde invalide".into())}
    let base=normalize_url(&credential.url)?;
    let url=format!("{base}/{filename}");
    let auth=auth_config(credential)?;
    // No redirects, no .curlrc, HTTPS only, TLS certificate verified by the system.
    let mut curl=crate::platform::curl();
    curl.args(["-q","--config","-","--basic","--silent","--show-error","--globoff","--proto","=https","--proto-redir","=https","--max-redirs","0","--connect-timeout","10","--max-time","120","--max-filesize",&MAX_BACKUP.to_string(),"--write-out","%{http_code}","--url",&url]);
    apply_quantum_tls(&mut curl,credential.quantum_required)?;
    if let Some(path)=upload{
        curl.args(["--header","If-None-Match: *","--header","Content-Type: application/octet-stream","--upload-file"]).arg(path).args(["--output",crate::platform::null_device()]);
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
fn new_filename()->Result<String>{
    let mut suffix=[0u8;8];getrandom::getrandom(&mut suffix).map_err(err)?;
    let nonce:String=suffix.iter().map(|b|format!("{b:02x}")).collect();
    let time=SystemTime::now().duration_since(UNIX_EPOCH).map_err(err)?.as_secs();
    Ok(format!("origamishell-{time}-{nonce}.osb"))
}
pub fn upload(credential:&SavedCredential,bytes:&[u8])->Result<BackupResult>{
    if bytes.len() as u64>MAX_BACKUP{return Err("Sauvegarde trop volumineuse".into())}
    let filename=new_filename()?;
    let mut temp=tempfile::NamedTempFile::new().map_err(err)?;
    temp.write_all(bytes).map_err(err)?;temp.as_file().sync_all().map_err(err)?;
    request(credential,&filename,Some(temp.path()),None)?;
    Ok(BackupResult{filename,bytes:bytes.len() as u64,removed:0,retention_warning:None})
}
/// A provider-independent synced folder, never the active vault/config files.
pub fn write_folder(folder:&Path,bytes:&[u8])->Result<BackupResult>{
    if !folder.is_absolute()||!folder.is_dir(){return Err("Choisissez un dossier synchronisé existant".into())}
    if bytes.len() as u64>MAX_BACKUP{return Err("Sauvegarde trop volumineuse".into())}
    let filename=new_filename()?;
    let mut tmp=tempfile::NamedTempFile::new_in(folder).map_err(err)?;
    tmp.write_all(bytes).map_err(err)?;tmp.as_file().sync_all().map_err(err)?;
    tmp.persist_noclobber(folder.join(&filename)).map_err(err)?;
    Ok(BackupResult{filename,bytes:bytes.len() as u64,removed:0,retention_warning:None})
}
pub fn read_folder_file(path:&Path)->Result<Vec<u8>>{
    if !path.is_absolute()||path.extension().and_then(|x|x.to_str())!=Some("osb"){return Err("Choisissez une sauvegarde .osb".into())}
    let file=std::fs::File::open(path).map_err(err)?;
    if !file.metadata().map_err(err)?.is_file(){return Err("Fichier de sauvegarde invalide".into())}
    use std::io::Read;
    let mut bytes=Vec::new();file.take(MAX_BACKUP+1).read_to_end(&mut bytes).map_err(err)?;
    if bytes.len() as u64>MAX_BACKUP{return Err("Sauvegarde trop volumineuse".into())}
    Ok(bytes)
}
pub fn download(credential:&SavedCredential,filename:&str)->Result<Vec<u8>>{
    let temp=tempfile::NamedTempFile::new().map_err(err)?;
    request(credential,filename,None,Some(temp.path()))?;
    if std::fs::metadata(temp.path()).map_err(err)?.len()>MAX_BACKUP{return Err("Sauvegarde trop volumineuse".into())}
    std::fs::read(temp.path()).map_err(err)
}
// Nextcloud Login Flow v2. The browser handles SSO/MFA; only the poll token and
// resulting application credential are handled by the native backend.
pub struct LoginFlow{token:Zeroizing<String>,endpoint:String,origin:String,started:Instant,folder_id:Option<u64>}
#[derive(Deserialize)]struct LoginInit{poll:PollInit,login:String}
#[derive(Deserialize)]struct PollInit{token:String,endpoint:String}
#[derive(Deserialize,Zeroize,ZeroizeOnDrop)]
#[serde(rename_all="camelCase")]
struct LoginResult{server:String,login_name:String,app_password:String}
fn origin(url:&str)->Result<String>{
    let rest=url.strip_prefix("https://").ok_or("Une URL HTTPS Nextcloud est requise")?;
    let host=rest.split('/').next().unwrap_or("");
    if url.len()>4096||host.is_empty()||!host.bytes().all(|b|b.is_ascii_alphanumeric()||b".-:[]".contains(&b))||
        url.chars().any(|c|c.is_whitespace()||c.is_control()||matches!(c,'#'|'?'|'\\')){
        return Err("Adresse HTTPS Nextcloud invalide".into())
    }
    Ok(format!("https://{}",host.to_ascii_lowercase()))
}
pub fn normalize_base(base:&str)->Result<String>{
    let value=base.trim().trim_end_matches('/');
    let value=value.split_once("/remote.php/dav/").map(|(root,_)|root).unwrap_or(value);
    origin(value)?;
    Ok(value.into())
}
/// A Files UI link identifies a resource by ID, not by its DAV path.
fn login_target(input:&str)->Result<(String,Option<u64>)>{
    let value=input.trim();
    if value.len()>4096||value.chars().any(|c|c.is_control()||c.is_whitespace()||c=='\\'){return Err("Adresse Nextcloud invalide".into())}
    let path=value.split(['?','#']).next().unwrap_or("").trim_end_matches('/');
    origin(path)?;
    for marker in ["/index.php/apps/files/personal/","/index.php/apps/files/files/","/apps/files/personal/","/apps/files/files/","/index.php/f/","/f/"]{
        if let Some((base,id))=path.split_once(marker){
            let id=id.parse::<u64>().ok().filter(|n|*n>0).ok_or("Le lien Fichiers ne contient pas un identifiant de dossier valide.")?;
            return Ok((normalize_base(base)?,Some(id)))
        }
    }
    for marker in ["/index.php/apps/files","/apps/files"]{
        if let Some((base,rest))=path.split_once(marker){
            if rest.is_empty(){return Ok((normalize_base(base)?,None))}
            return Err("Lien Fichiers non reconnu. Ouvrez le dossier puis copiez son adresse complète.".into())
        }
    }
    if value.contains('?')||value.contains('#'){return Err("Indiquez l’adresse HTTPS du serveur ou un lien de dossier Nextcloud.".into())}
    Ok((normalize_base(path)?,None))
}

fn encode_segment(value:&str)->String{
    let mut out=String::new();
    for b in value.bytes(){if b.is_ascii_alphanumeric()||b"-._~".contains(&b){out.push(b as char)}else{out.push_str(&format!("%{b:02X}"))}}
    out
}
fn curl_small(url:&str,method:&str,input:Option<&[u8]>,auth:Option<&SavedCredential>,ocs:bool,xml:Option<&str>)->Result<(u16,Zeroizing<Vec<u8>>)>{
    curl_bounded(url,method,input,auth,ocs,xml,&[],65536)
}
fn curl_bounded(url:&str,method:&str,input:Option<&[u8]>,auth:Option<&SavedCredential>,ocs:bool,xml:Option<&str>,headers:&[&str],max_size:usize)->Result<(u16,Zeroizing<Vec<u8>>)>{
    if ocs{origin(url.strip_suffix("?format=json").ok_or("Requête OCS invalide")?)?;}else{origin(url)?;}
    let mut curl=crate::platform::curl();
    curl.args(["-q","--silent","--show-error","--globoff","--proto","=https","--proto-redir","=https","--max-redirs","0","--connect-timeout","10","--max-time","25","--max-filesize",&max_size.to_string(),"--user-agent","OrigamiShell","--write-out","%{http_code}","--request",method,"--url",url]);
    apply_quantum_tls(&mut curl,auth.is_some_and(|c|c.quantum_required))?;
    if ocs{curl.args(["--header","OCS-APIRequest: true","--header","Accept: application/json"]);}
    if let Some(body)=xml{curl.args(["--header","Content-Type: application/xml; charset=utf-8","--data-binary",body]);}
    for header in headers{curl.args(["--header",header]);}
    let auth_data=auth.map(auth_config).transpose()?;
    if auth.is_some(){curl.args(["--config","-","--basic"]);}
    if input.is_some(){curl.args(["--data-urlencode","token@-"]);}
    else if method=="POST"{curl.args(["--data",""]);}
    let payload=input.or(auth_data.as_ref().map(|x|x.as_slice()));
    let mut child=curl.stdin(if payload.is_some(){Stdio::piped()}else{Stdio::null()}).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(err)?;
    if let Some(data)=payload{
        if let Some(mut stdin)=child.stdin.take(){if stdin.write_all(data).is_err(){let _=child.kill();let _=child.wait();return Err("Impossible d’envoyer la requête Nextcloud".into())}}
    }
    let output=child.wait_with_output().map_err(err)?;
    let mut bytes=Zeroizing::new(output.stdout);
    if !output.status.success()||bytes.len()<3||bytes.len()>max_size+3{return Err("Connexion Nextcloud impossible (réseau, TLS ou réponse invalide).".into())}
    let end=bytes.len()-3;
    let status=std::str::from_utf8(&bytes[end..]).ok().and_then(|x|x.parse::<u16>().ok()).ok_or("Réponse HTTP invalide")?;
    bytes.truncate(end);
    Ok((status,bytes))
}
fn parse_login(base:&str,body:&[u8])->Result<(LoginFlow,String)>{
    let init:LoginInit=serde_json::from_slice(body).map_err(|_|"Réponse Login Flow Nextcloud invalide")?;
    let expected=origin(base)?;
    if origin(&init.poll.endpoint)?!=expected||origin(&init.login)?!=expected||init.poll.token.is_empty()||init.poll.token.len()>2048||init.poll.token.chars().any(char::is_control){
        return Err("Nextcloud a retourné une autre origine ou un jeton invalide. Indiquez son URL HTTPS publique définitive.".into())
    }
    Ok((LoginFlow{token:Zeroizing::new(init.poll.token),endpoint:init.poll.endpoint,origin:expected,started:Instant::now(),folder_id:None},init.login))
}
pub fn begin_login(base:&str)->Result<LoginFlow>{
    let (base,folder_id)=login_target(base)?;
    let (status,body)=curl_small(&format!("{base}/index.php/login/v2"),"POST",None,None,false,None)?;
    if status!=200{return Err(format!("Impossible d’initier l’autorisation Nextcloud (HTTP {status})."))}
    let (mut flow,login)=parse_login(&base,&body)?;
    flow.folder_id=folder_id;
    crate::platform::open_browser(&login)?;
    
    Ok(flow)
}
fn folder_search_xml(uid:&str,id:u64)->String{
    // UID is URL-encoded, so XML markup cannot be injected into scope.
    format!(r#"<d:searchrequest xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns"><d:basicsearch><d:select><d:prop><oc:fileid/><d:resourcetype/></d:prop></d:select><d:from><d:scope><d:href>/files/{}</d:href><d:depth>infinity</d:depth></d:scope></d:from><d:where><d:eq><d:prop><oc:fileid/></d:prop><d:literal>{}</d:literal></d:eq></d:where><d:orderby/></d:basicsearch></d:searchrequest>"#,encode_segment(uid),id)
}
fn safe_href_segment(segment:&str)->bool{
    let mut decoded=Vec::new();
    let mut i=0;
    let bytes=segment.as_bytes();
    while i<bytes.len(){
        if bytes[i]==b'%'{
            if i+2>=bytes.len(){return false}
            let Some(a)=(bytes[i+1] as char).to_digit(16) else{return false};
            let Some(b)=(bytes[i+2] as char).to_digit(16) else{return false};
            decoded.push((a*16+b) as u8);i+=3;
        }else{decoded.push(bytes[i]);i+=1;}
    }
    !decoded.is_empty()&&decoded.as_slice()!=b"."&&decoded.as_slice()!=b".."&&
        !decoded.iter().any(|b|b.is_ascii_control()||matches!(b,b'/'|b'\\'))&&std::str::from_utf8(&decoded).is_ok()
}
fn resolve_search_folder(server:&str,dav_root:&str,id:u64,xml:&[u8])->Result<String>{
    let xml=std::str::from_utf8(xml).map_err(|_|"Réponse WebDAV illisible")?;
    let doc=roxmltree::Document::parse(xml).map_err(|_|"Réponse WebDAV XML invalide")?;
    let dav="DAV:";
    let oc="http://owncloud.org/ns";
    let root=doc.root_element();
    if !root.has_tag_name((dav,"multistatus")){return Err("Réponse WebDAV inattendue".into())}
    let expected_origin=origin(server)?;
    let mut found=Vec::new();
    for response in root.children().filter(|n|n.has_tag_name((dav,"response"))){
        let matching_collection=response.children().filter(|n|n.has_tag_name((dav,"propstat"))).any(|stat|{
            let ok=stat.children().find(|n|n.has_tag_name((dav,"status"))).and_then(|n|n.text())
                .and_then(|s|s.split_ascii_whitespace().nth(1))==Some("200");
            let Some(prop)=stat.children().find(|n|n.has_tag_name((dav,"prop"))) else{return false};
            let correct_id=prop.children().find(|n|n.has_tag_name((oc,"fileid"))).and_then(|n|n.text()).and_then(|s|s.trim().parse::<u64>().ok())==Some(id);
            let folder=prop.children().find(|n|n.has_tag_name((dav,"resourcetype"))).is_some_and(|n|n.children().any(|c|c.has_tag_name((dav,"collection"))));
            ok&&correct_id&&folder
        });
        if !matching_collection{continue}
        let href=response.children().find(|n|n.has_tag_name((dav,"href"))).and_then(|n|n.text()).ok_or("Chemin WebDAV absent")?.trim();
        let uri=if href.starts_with('/')&&!href.starts_with("//"){format!("{expected_origin}{href}")}else{href.to_owned()};
        if origin(&uri)?!=expected_origin{return Err("Le dossier retourné appartient à une autre origine.".into())}
        let url=normalize_url(&uri)?;
        let suffix=url.strip_prefix(dav_root).and_then(|p|p.strip_prefix('/')).ok_or("Le dossier retourné est hors de votre espace personnel.")?;
        if !suffix.split('/').all(safe_href_segment){return Err("Chemin du dossier WebDAV invalide".into())}
        found.push(url);
    }
    found.sort();found.dedup();
    if found.len()!=1{return Err(format!("Impossible d’identifier un dossier unique pour le lien {id}. Vérifiez que le lien pointe vers un dossier accessible."))}
    Ok(found.remove(0))
}

/// Retention only ever considers our exact generated snapshot name format.
fn archive_stamp(name:&str)->Option<u64>{
    let value=name.strip_prefix("origamishell-")?.strip_suffix(".osb")?;
    let (time,nonce)=value.split_once('-')?;
    if time.is_empty()||time.len()>20||!time.bytes().all(|b|b.is_ascii_digit())||nonce.len()!=16||
        !nonce.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')){return None}
    time.parse().ok()
}
#[derive(Clone,Debug,Serialize)]
pub struct ArchiveVersion{
    pub filename:String,pub timestamp:u64,
    #[serde(skip)] etag:Option<String>,
}
fn sorted_versions(mut versions:Vec<ArchiveVersion>)->Vec<ArchiveVersion>{
    versions.sort_by(|a,b|b.timestamp.cmp(&a.timestamp).then_with(||b.filename.cmp(&a.filename)));
    versions.dedup_by(|a,b|a.filename==b.filename);versions
}
pub fn list_folder_versions(folder:&Path)->Result<Vec<ArchiveVersion>>{
    if !folder.is_absolute()||!folder.is_dir(){return Err("Choisissez un dossier de sauvegarde existant".into())}
    let mut result=Vec::new();
    for entry in std::fs::read_dir(folder).map_err(err)?{
        let entry=entry.map_err(err)?;
        let name=entry.file_name();
        let Some(filename)=name.to_str() else{continue};
        let Some(timestamp)=archive_stamp(filename) else{continue};
        if entry.file_type().map_err(err)?.is_file(){result.push(ArchiveVersion{filename:filename.into(),timestamp,etag:None});}
    }
    Ok(sorted_versions(result))
}
fn valid_etag(value:&str)->bool{
    value.len()>=2&&value.len()<=256&&value.starts_with('"')&&value.ends_with('"')&&
        value[1..value.len()-1].bytes().all(|b|b.is_ascii_graphic()&&b!=b'"')
}
fn parse_dav_versions(base:&str,xml:&[u8])->Result<Vec<ArchiveVersion>>{
    let doc=roxmltree::Document::parse(std::str::from_utf8(xml).map_err(|_|"Réponse WebDAV illisible")?).map_err(|_|"Liste WebDAV XML invalide")?;
    let dav="DAV:";
    let root=doc.root_element();
    if !root.has_tag_name((dav,"multistatus")){return Err("Liste WebDAV inattendue".into())}
    let base=normalize_url(base)?;
    let expected_origin=origin(&base)?;
    let mut result=Vec::new();
    for response in root.children().filter(|n|n.has_tag_name((dav,"response"))){
        let Some(href)=response.children().find(|n|n.has_tag_name((dav,"href"))).and_then(|n|n.text()) else{continue};
        let href=href.trim();
        let uri=if href.starts_with('/')&&!href.starts_with("//"){format!("{expected_origin}{href}")}else{href.to_owned()};
        let Some(filename)=uri.strip_prefix(&base).and_then(|s|s.strip_prefix('/')) else{continue};
        // Exact immediate child only: no subdirectories, encoded aliases, or arbitrary path.
        let Some(timestamp)=archive_stamp(filename) else{continue};
        let mut file=false;let mut etag=None;
        for stat in response.children().filter(|n|n.has_tag_name((dav,"propstat"))){
            let ok=stat.children().find(|n|n.has_tag_name((dav,"status"))).and_then(|n|n.text()).and_then(|s|s.split_ascii_whitespace().nth(1))==Some("200");
            if !ok{continue}
            let Some(prop)=stat.children().find(|n|n.has_tag_name((dav,"prop"))) else{continue};
            if let Some(typ)=prop.children().find(|n|n.has_tag_name((dav,"resourcetype"))){
                // Only an empty resource type is accepted; collections may be deleted recursively.
                file=!typ.children().any(|n|n.is_element());
            }
            if let Some(tag)=prop.children().find(|n|n.has_tag_name((dav,"getetag"))).and_then(|n|n.text()).filter(|s|valid_etag(s)){etag=Some(tag.to_owned());}
        }
        if file{result.push(ArchiveVersion{filename:filename.into(),timestamp,etag});}
    }
    Ok(sorted_versions(result))
}
pub fn list_webdav_versions(credential:&SavedCredential)->Result<Vec<ArchiveVersion>>{
    let base=normalize_url(&credential.url)?;
    let query=r#"<d:propfind xmlns:d="DAV:"><d:prop><d:resourcetype/><d:getetag/></d:prop></d:propfind>"#;
    let (status,response)=curl_bounded(&format!("{base}/"),"PROPFIND",None,Some(credential),false,Some(query),&["Depth: 1"],4*1024*1024)?;
    if status!=207{return Err(format!("Impossible de lister les versions (HTTP {status})"))}
    parse_dav_versions(&base,&response)
}
/// Protect the just-written file even if clocks disagree between clients.
fn expiration_candidates(versions:Vec<ArchiveVersion>,keep:u16,new:&str)->Result<Vec<ArchiveVersion>>{
    if keep==0||versions.len()<=usize::from(keep){return Ok(vec![])}
    if !versions.iter().any(|v|v.filename==new){return Err("La nouvelle sauvegarde n’apparaît pas encore dans la liste. Rotation différée.".into())}
    let mut remaining=usize::from(keep)-1;
    let mut expired=Vec::new();
    for version in sorted_versions(versions){
        if version.filename==new{continue}
        if remaining>0{remaining-=1;}else{expired.push(version);}
    }
    // Oldest first.
    expired.reverse();Ok(expired)
}
pub fn prune_folder(folder:&Path,keep:u16,new:&str)->Result<usize>{
    if keep==0{return Ok(0)}
    let expired=expiration_candidates(list_folder_versions(folder)?,keep,new)?;
    let mut removed=0;
    for version in expired{
        let path=folder.join(&version.filename);
        let meta=std::fs::symlink_metadata(&path).map_err(err)?;
        if !meta.file_type().is_file(){return Err("Une archive a changé de type ; rotation interrompue.".into())}
        std::fs::remove_file(path).map_err(err)?;removed+=1;
    }
    Ok(removed)
}
pub fn prune_webdav(credential:&SavedCredential,keep:u16,new:&str)->Result<usize>{
    if keep==0{return Ok(0)}
    let base=normalize_url(&credential.url)?;
    let expired=expiration_candidates(list_webdav_versions(credential)?,keep,new)?;
    // Refuse the entire rotation if any candidate lacks a strong ETag.
    if expired.iter().any(|v|v.etag.is_none()){return Err("Certaines archives ne peuvent pas être vérifiées ; aucune suppression effectuée.".into())}
    let mut removed=0;
    for version in expired{
        let tag=version.etag.as_ref().ok_or("Archive sans ETag")?;
        let header=format!("If-Match: {tag}");
        let url=format!("{base}/{}",version.filename);
        let (status,_)=curl_bounded(&url,"DELETE",None,Some(credential),false,None,&[&header],65536)?;
        if !matches!(status,200|204|404){return Err(format!("Rotation interrompue (HTTP {status}) après {removed} suppression(s)."))}
        if status!=404{removed+=1;}
    }
    Ok(removed)
}
pub fn poll_login(flow:&LoginFlow)->Result<Option<SavedCredential>>{
    if flow.started.elapsed()>=Duration::from_secs(20*60){return Err("Autorisation Nextcloud expirée ; recommencez.".into())}
    let (status,body)=curl_small(&flow.endpoint,"POST",Some(flow.token.as_bytes()),None,false,None)?;
    if status==404{return Ok(None)}
    if status!=200{return Err(format!("Autorisation Nextcloud refusée (HTTP {status})."))}
    let result:LoginResult=serde_json::from_slice(&body).map_err(|_|"Réponse d’autorisation Nextcloud invalide")?;
    let server=normalize_base(&result.server)?;
    if origin(&server)?!=flow.origin{return Err("Le serveur autorisé a changé d’origine ; jeton refusé".into())}
    let mut credential=SavedCredential{url:format!("{server}/remote.php/dav/files/{}",encode_segment(&result.login_name)),username:result.login_name.clone(),password:result.app_password.clone(),quantum_required:false};
    validate_credential(&credential)?;
    // The login name can be an email address. Resolve the real WebDAV user id.
    // Explicit JSON response for the profile endpoint; never add a query to WebDAV credentials.
    let uid_url=format!("{server}/ocs/v2.php/cloud/user?format=json");
    let (status,body)=curl_small(&uid_url,"GET",None,Some(&credential),true,None)?;
    if status!=200{return Err(format!("Impossible d’identifier le dossier WebDAV (HTTP {status})."))}
    let data:serde_json::Value=serde_json::from_slice(&body).map_err(|_|"Réponse du profil Nextcloud invalide")?;
    let uid=data.pointer("/ocs/data/id").and_then(|v|v.as_str()).filter(|v|!v.is_empty()&&v.len()<=200).ok_or("Identifiant WebDAV Nextcloud absent")?;
    let dav_root=format!("{server}/remote.php/dav/files/{}",encode_segment(uid));
    if let Some(id)=flow.folder_id{
        let body=folder_search_xml(uid,id);
        let (status,response)=curl_small(&format!("{server}/remote.php/dav/"),"SEARCH",None,Some(&credential),false,Some(&body))?;
        if status!=207{return Err(format!("Impossible de retrouver le dossier Nextcloud ({id}, HTTP {status}). Vérifiez que vous y avez accès."))}
        credential.url=resolve_search_folder(&server,&dav_root,id,&response)?;
    }else{
        credential.url=format!("{dav_root}/OrigamiShell");
        let (status,_)=curl_small(&credential.url,"MKCOL",None,Some(&credential),false,None)?;
        if !matches!(status,201|405){return Err(format!("Création du dossier OrigamiShell refusée (HTTP {status}). Créez-le dans Nextcloud Fichiers."))}
    }
    Ok(Some(credential))
}

#[cfg(all(test,unix))]
mod tests{
    use super::*;
    #[test]fn local_rotation_preserves_new_and_unrelated_entries(){
        use std::{fs,os::unix::fs::symlink};
        let folder=tempfile::tempdir().unwrap();
        let names=["origamishell-100-1111111111111111.osb","origamishell-200-2222222222222222.osb","origamishell-300-3333333333333333.osb","origamishell-400-4444444444444444.osb"];
        for n in names{fs::write(folder.path().join(n),b"test").unwrap();}
        fs::write(folder.path().join("notes.osb"),b"keep").unwrap();
        fs::write(folder.path().join("origamishell-800-custom.osb"),b"keep").unwrap();
        fs::create_dir(folder.path().join("origamishell-500-5555555555555555.osb")).unwrap();
        symlink(folder.path().join("notes.osb"),folder.path().join("origamishell-600-6666666666666666.osb")).unwrap();
        assert_eq!(prune_folder(folder.path(),0,names[0]).unwrap(),0);
        // The newest upload can have an older wall-clock timestamp.
        assert_eq!(prune_folder(folder.path(),2,names[0]).unwrap(),2);
        let remaining=list_folder_versions(folder.path()).unwrap();
        assert_eq!(remaining.iter().map(|x|x.filename.as_str()).collect::<Vec<_>>(),vec![names[3],names[0]]);
        assert!(folder.path().join("notes.osb").exists());
        assert!(folder.path().join("origamishell-800-custom.osb").exists());
        assert!(folder.path().join("origamishell-500-5555555555555555.osb").is_dir());
        assert!(fs::symlink_metadata(folder.path().join("origamishell-600-6666666666666666.osb")).unwrap().file_type().is_symlink());
        assert!(prune_folder(folder.path(),1,"not-present").is_err());
    }
    #[test]fn webdav_listing_only_accepts_direct_regular_archives(){
        let base="https://cloud.example/remote.php/dav/files/demo/backups";
        let parent="/remote.php/dav/files/demo/backups";
        let make=|path:&str,resource:&str,etag:&str|format!(r#"<d:response><d:href>{path}</d:href><d:propstat><d:prop><d:resourcetype>{resource}</d:resourcetype><d:getetag>{etag}</d:getetag></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>"#);
        let good="origamishell-100-1111111111111111.osb";
        let mut xml=String::from(r#"<d:multistatus xmlns:d="DAV:">"#);
        xml.push_str(&make(&format!("{parent}/{good}"),"","&quot;123abc&quot;"));
        xml.push_str(&make(&format!("{parent}/origamishell-200-2222222222222222.osb"),"<d:collection/>","&quot;abc&quot;"));
        xml.push_str(&make(&format!("{parent}/other/origamishell-300-3333333333333333.osb"),"","&quot;abc&quot;"));
        xml.push_str(&make("https://evil.example/remote.php/dav/files/demo/backups/origamishell-400-4444444444444444.osb","","&quot;abc&quot;"));
        xml.push_str(&make(&format!("{parent}/notes.osb"),"","&quot;abc&quot;"));
        xml.push_str("</d:multistatus>");
        let list=parse_dav_versions(base,xml.as_bytes()).unwrap();
        assert_eq!(list.len(),1);assert_eq!(list[0].filename,good);assert_eq!(list[0].etag.as_deref(),Some("\"123abc\""));
        assert!(!valid_etag("W/\"x\""));assert!(!valid_etag("\"a\nb\""));
    }
    #[test]fn accepts_nextcloud_browser_folder_links(){
        assert_eq!(login_target("https://cloud.example/apps/files/personal/12345").unwrap(),("https://cloud.example".into(),Some(12345)));
        assert_eq!(login_target("https://cloud.example/nextcloud/index.php/apps/files/files/42?dir=%2FTest").unwrap(),("https://cloud.example/nextcloud".into(),Some(42)));
        assert_eq!(login_target("https://cloud.example").unwrap(),("https://cloud.example".into(),None));
        assert!(login_target("https://cloud.example/apps/files/personal/not-a-folder").is_err());
        assert!(login_target("https://user@cloud.example/apps/files/personal/42").is_err());
        assert!(login_target("http://cloud.example/apps/files/personal/42").is_err());
    }
    fn search_response(href:&str,id:u64,resource:&str,status:&str)->String{
        format!(r#"<d:multistatus xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns"><d:response><d:href>{href}</d:href><d:propstat><d:prop><oc:fileid>{id}</oc:fileid><d:resourcetype>{resource}</d:resourcetype></d:prop><d:status>HTTP/1.1 {status}</d:status></d:propstat></d:response></d:multistatus>"#)
    }
    #[test]fn resolves_folder_id_to_its_scoped_dav_path(){
        let server="https://cloud.example/nextcloud";
        let root="https://cloud.example/nextcloud/remote.php/dav/files/admin";
        let path="/nextcloud/remote.php/dav/files/admin/Backup%20SSH";
        let xml=search_response(path,12345,"<d:collection/>","200 OK");
        assert_eq!(resolve_search_folder(server,root,12345,xml.as_bytes()).unwrap(),format!("{root}/Backup%20SSH"));
        for bad in [
            search_response(path,12346,"<d:collection/>","200 OK"),
            search_response(path,12345,"","200 OK"),
            search_response(path,12345,"<d:collection/>","404 Not Found"),
            search_response("https://evil.example/nextcloud/remote.php/dav/files/admin/backup",12345,"<d:collection/>","200 OK"),
            search_response("/nextcloud/remote.php/dav/files/other/backup",12345,"<d:collection/>","200 OK"),
            search_response("/nextcloud/remote.php/dav/files/admin/%2E%2E/backup",12345,"<d:collection/>","200 OK"),
            search_response("/nextcloud/remote.php/dav/files/admin/%2Fbackup",12345,"<d:collection/>","200 OK"),
        ]{assert!(resolve_search_folder(server,root,12345,bad.as_bytes()).is_err());}
        assert!(folder_search_xml("admin",12345).contains("<d:literal>12345</d:literal>"));
    }
    #[test]fn folder_backup_roundtrip(){
        let folder=tempfile::tempdir().unwrap();
        let data=b"encrypted test bytes";
        let a=write_folder(folder.path(),data).unwrap();
        let b=write_folder(folder.path(),data).unwrap();
        assert_ne!(a.filename,b.filename);
        assert_eq!(read_folder_file(&folder.path().join(a.filename)).unwrap(),data);
        assert!(read_folder_file(&folder.path().join("not-a-backup.txt")).is_err());
    }
    #[test]fn login_flow_validates_origin(){
        let valid=br#"{"poll":{"token":"opaque","endpoint":"https://cloud.example/index.php/login/v2/poll"},"login":"https://cloud.example/index.php/login/v2/flow/opaque"}"#;
        assert!(parse_login("https://cloud.example",valid).is_ok());
        let invalid=br#"{"poll":{"token":"opaque","endpoint":"https://evil.example/poll"},"login":"https://cloud.example/login"}"#;
        assert!(parse_login("https://cloud.example",invalid).is_err());
        assert_eq!(encode_segment("a+b@e.fr"),"a%2Bb%40e.fr");
        assert!(origin("https://user@cloud.example").is_err());
    }
    #[test]fn validates_webdav_and_filename(){
        assert_eq!(normalize_url("https://cloud.example/remote.php/dav/files/demo/OrigamiShell/").unwrap(),"https://cloud.example/remote.php/dav/files/demo/OrigamiShell");
        assert!(normalize_url("http://cloud.example/remote.php/dav/files/demo").is_err());
        assert!(normalize_url("https://user:pass@cloud.example/remote.php/dav/files/demo").is_err());
        assert!(normalize_url("https://cloud.example/remote.php/dav/files/demo?token=x").is_err());
        assert!(valid_filename("origamishell-12345-abcd.osb"));
        assert!(!valid_filename("../origamishell-123.osb"));
        let c=SavedCredential{url:"https://cloud.example/remote.php/dav/files/demo".into(),username:"demo".into(),password:"pass\"word\\x".into(),quantum_required:false};
        assert_eq!(auth_config(&c).unwrap().as_slice(),b"user = \"demo:pass\\\"word\\\\x\"\n");
    }
}

#[cfg(test)]
mod pq_tests{
    use super::*;
    #[test]fn rejects_unverified_tls_backends(){
        assert!(!pq_tls_backend("curl 8.18 Schannel"));
        assert!(!pq_tls_backend("curl 8.18 OpenSSL/3.4.2"));
        assert!(pq_tls_backend("curl 8.18 OpenSSL/3.5.0"));
    }
}
