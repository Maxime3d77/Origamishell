//! On-demand and scheduled encrypted bidirectional Nextcloud sync. Separate from snapshots.
//! A strong ETag is required for compare-and-swap; conflicts never resolve silently.
use crate::{cloud::{self,SavedCredential},err,load_config,vault::{Vault,MAX_BACKUP},Result};
use serde::{Deserialize,Serialize};
use std::{io::{Read,Write},path::Path,sync::Mutex,time::Duration};
use zeroize::Zeroizing;
const NAME:&str="origamishell-sync-v1.bin";

#[derive(Deserialize,Serialize,Debug)]
#[serde(rename_all="camelCase")]
pub struct SyncResult {
    pub state:String, pub message:String, pub local_stamp:String, pub remote_etag:String,
    pub recovery:Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all="camelCase")]
pub struct Resolution { pub side:String,pub local_stamp:String,pub remote_etag:String }
#[derive(Deserialize,Serialize)]
struct Baseline { url:String,username:String,stamp:String,etag:String }
struct Head { bytes:Vec<u8>,etag:String }
fn strong_etag(value:&str)->bool{
    value.len()>=2&&value.len()<=256&&value.starts_with('"')&&value.ends_with('"')&&value[1..value.len()-1].bytes().all(|b|b>=0x21&&b<=0x7e&&b!=b'"')
}
fn url(c:&SavedCredential,name:&str)->Result<String>{cloud::validate_credential(c)?;Ok(format!("{}/{}",cloud::normalize_url(&c.url)?,name))}
fn get(c:&SavedCredential)->Result<Option<Head>>{
    let client=crate::http::client(c.quantum_required,Duration::from_secs(120),false)?;
    let response=client.get(url(c,NAME)?).basic_auth(&c.username,Some(&c.password)).send().map_err(|e|crate::http::send_error(e,c.quantum_required))?;
    if response.status().as_u16()==404{return Ok(None)}
    if response.status().as_u16()!=200{return Err(format!("Synchronisation Nextcloud : HTTP {}",response.status().as_u16()))}
    let etag=response.headers().get("etag").and_then(|v|v.to_str().ok()).filter(|v|strong_etag(v)).ok_or("Nextcloud ne fournit pas d’ETag fort : synchronisation refusée.")?.to_owned();
    if response.content_length().is_some_and(|n|n>MAX_BACKUP){return Err("Données de synchronisation trop volumineuses".into())}
    let mut bytes=Vec::new();response.take(MAX_BACKUP+1).read_to_end(&mut bytes).map_err(err)?;
    if bytes.len() as u64>MAX_BACKUP{return Err("Données de synchronisation trop volumineuses".into())}
    Ok(Some(Head{bytes,etag}))
}
fn put(c:&SavedCredential,name:&str,bytes:&[u8],etag:Option<&str>)->Result<()>{
    if bytes.len() as u64>MAX_BACKUP{return Err("Données de synchronisation trop volumineuses".into())}
    let client=crate::http::client(c.quantum_required,Duration::from_secs(120),false)?;
    let request=client.put(url(c,name)?).basic_auth(&c.username,Some(&c.password)).header("Content-Type","application/octet-stream");
    let request=match etag{Some(v) if strong_etag(v)=>request.header("If-Match",v),Some(_)=>return Err("ETag invalide".into()),None=>request.header("If-None-Match","*")};
    let response=request.body(bytes.to_vec()).send().map_err(|e|crate::http::send_error(e,c.quantum_required))?;
    match response.status().as_u16(){
        200|201|204=>Ok(()),
        409|412=>Err("Le fichier Nextcloud a changé pendant la synchronisation. Relancez la comparaison ; aucun écrasement demandé.".into()),
        n=>Err(format!("Écriture Nextcloud : HTTP {n}")),
    }
}
fn read_baseline(path:&Path,c:&SavedCredential)->Option<Baseline>{
    let f=std::fs::File::open(path).ok()?;let mut data=Vec::new();f.take(16385).read_to_end(&mut data).ok()?;
    if data.len()>16384{return None}
    let b:Baseline=serde_json::from_slice(&data).ok()?;
    (b.url==c.url&&b.username==c.username&&strong_etag(&b.etag)).then_some(b)
}
fn save_baseline(path:&Path,c:&SavedCredential,stamp:String,etag:String)->Result<()>{
    let mut f=tempfile::NamedTempFile::new_in(path.parent().ok_or("Dossier local invalide")?).map_err(err)?;
    f.write_all(&serde_json::to_vec(&Baseline{url:c.url.clone(),username:c.username.clone(),stamp,etag}).map_err(err)?).map_err(err)?;
    f.as_file().sync_all().map_err(err)?;f.persist(path).map_err(err)?;
    Ok(())
}
#[derive(Debug,PartialEq)]
enum Action{Push,Pull,Equal,Conflict,Deferred}
fn decide(same:bool,empty:bool,stamp:&str,etag:Option<&str>,base:Option<&Baseline>)->Action{
    if same{return Action::Equal}
    match (etag,base){
        (None,None)=>Action::Push,
        (None,Some(_))=>Action::Conflict,
        (Some(_),None) if empty=>Action::Pull,
        (Some(e),Some(b)) if b.etag==e=>Action::Push,
        (Some(_),Some(b)) if b.stamp==stamp=>Action::Pull,
        _=>Action::Conflict
    }
}
fn restrict_pull(action:Action,allow_pull:bool)->Action{
    if action==Action::Pull&&!allow_pull{Action::Deferred}else{action}
}
pub fn run(config_path:&Path,lock:&Mutex<()>,vault:&Mutex<Vault>,password:String,phrase:String,resolution:Option<Resolution>)->Result<SyncResult>{
    run_impl(config_path,lock,vault,password,phrase,resolution,false,true)
}
/// Background passes may compare and publish snapshots, but never replace the
/// local configuration or lock the vault. A foreground pass must compare again.
pub fn run_automatic(config_path:&Path,lock:&Mutex<()>,vault:&Mutex<Vault>,allow_pull:bool)->Result<SyncResult>{
    run_impl(config_path,lock,vault,String::new(),String::new(),None,true,allow_pull)
}
fn run_impl(config_path:&Path,lock:&Mutex<()>,vault:&Mutex<Vault>,password:String,phrase:String,resolution:Option<Resolution>,automatic:bool,allow_pull:bool)->Result<SyncResult>{
    let mut phrase=Zeroizing::new(phrase);let password=Zeroizing::new(password);
    let (credential,local,stamp,empty)={
        let _lock=lock.lock().map_err(err)?;let config=load_config(config_path)?;
        if config.cloud_mode!="nextcloud"{return Err("La synchronisation nécessite une destination Nextcloud.".into())}
        let mut v=vault.lock().map_err(err)?;
        let url=cloud::normalize_url(&config.cloud_url)?;
        if automatic{
            if config.cloud_sync_minutes==0{return Err("Synchronisation automatique désactivée.".into())}
            phrase=v.sync_phrase(&url,&config.cloud_username)?;
        }
        if phrase.chars().count()<12||phrase.len()>1024{return Err("Choisissez la même phrase de synchronisation (12 caractères minimum) sur chaque poste.".into())}
        let password=if password.is_empty(){v.nextcloud_password_with_touch(&url,&config.cloud_username,!automatic)?.to_string()}else{password.to_string()};
        let c=SavedCredential{url,username:config.cloud_username.clone(),password,quantum_required:config.cloud_quantum_required};
        let (payload,stamp,empty)=v.sync_capture_with_touch(&config,!automatic)?;
        (c,payload,stamp,empty)
    };
    let path=config_path.with_file_name("sync-state-v1.json");
    let baseline=read_baseline(&path,&credential);
    let remote=get(&credential)?;
    let decrypted=remote.as_ref().map(|h|Vault::sync_decrypt(&h.bytes,&phrase)).transpose()?;
    let same=decrypted.as_ref().is_some_and(|d|d.as_slice()==local.as_slice());
    let remote_etag=remote.as_ref().map(|h|h.etag.as_str()).unwrap_or("");
    let mut action=decide(same,empty,&stamp,remote.as_ref().map(|h|h.etag.as_str()),baseline.as_ref());
    let mut recovery=None;
    if let Some(r)=resolution{
        if action!=Action::Conflict||r.local_stamp!=stamp||r.remote_etag!=remote_etag{return Err("La situation a changé ; relancez la comparaison avant de choisir.".into())}
        action=match r.side.as_str(){"local"=>Action::Push,"remote" if remote.is_some()=>Action::Pull,_=>return Err("Choix de résolution invalide".into())};
        if action==Action::Push{
            if let Some(h)=&remote{
                let mut id=[0u8;16];getrandom::getrandom(&mut id).map_err(err)?;
                let name=format!("origamishell-sync-conflict-{}.bin",id.iter().map(|b|format!("{b:02x}")).collect::<String>());
                put(&credential,&name,&h.bytes,None)?;
                recovery=Some(name);
            }
        }
    }
    if action==Action::Conflict{return Ok(SyncResult{state:"conflict".into(),message:if remote.is_some(){"Les deux postes ont des données différentes ou ont changé depuis la dernière synchronisation. Choisissez la version à conserver."}else{"La version distante a disparu. Confirmez sa recréation depuis ce poste."}.into(),local_stamp:stamp,remote_etag:remote_etag.into(),recovery:None})}
    action=restrict_pull(action,allow_pull);
    if action==Action::Deferred{
        return Ok(SyncResult{state:"deferred".into(),message:"Mise à jour Nextcloud disponible : réception différée jusqu’à la fermeture des sessions et dialogues.".into(),local_stamp:stamp,remote_etag:remote_etag.into(),recovery:None});
    }
    // Prepare network operations outside of the local config/vault locks.
    // A background push must not block opening sessions or saving local edits.
    let encrypted=if action==Action::Push{Some(Vault::sync_encrypt(&local,&phrase)?)}else{None};
    let pull_head=if action==Action::Pull{
        let head=get(&credential)?.ok_or("Version distante disparue.")?;
        if head.etag!=remote_etag||head.bytes!=remote.as_ref().ok_or("Version distante absente")?.bytes{return Err("Version distante modifiée ; relancez la comparaison.".into())}
        Some(head)
    }else{None};
    // Recheck local revision, destination and authorization before any mutation.
    // For pushes, remember exactly the snapshot published, not a later edit.
    // A change during PUT remains a local change for the next comparison.
    let applied={
        let _lock=lock.lock().map_err(err)?;let config=load_config(config_path)?;
        if (automatic&&config.cloud_sync_minutes==0)||config.cloud_mode!="nextcloud"||cloud::normalize_url(&config.cloud_url)?!=credential.url||config.cloud_username!=credential.username||config.cloud_quantum_required!=credential.quantum_required{return Err("Destination modifiée ; synchronisation annulée.".into())}
        let mut v=vault.lock().map_err(err)?;
        if v.sync_capture_with_touch(&config,!automatic)?.1!=stamp{return Err("Des modifications locales sont intervenues ; relancez la synchronisation.".into())}
        if automatic{
            if v.sync_phrase(&credential.url,&credential.username)?.as_str()!=phrase.as_str()||
                v.nextcloud_password_with_touch(&credential.url,&credential.username,false)?.as_str()!=credential.password.as_str(){
                return Err("Autorisation modifiée ; synchronisation annulée.".into())
            }
        }
        if action==Action::Pull{
            // The local replacement is performed only while the UI is reserved
            // for a foreground pass, with the local revision still unchanged.
            let (new_stamp,previous)=v.sync_apply_with_touch(config_path,&config,decrypted.as_ref().ok_or("Contenu distant absent")?,!automatic)?;
            Some((new_stamp,previous))
        }else{None}
    };
    let (new_stamp,etag,state,message)=match action{
        Action::Equal=>(stamp,remote_etag.to_owned(),"equal","Données identiques : rien à transférer."),
        Action::Push=>{
            let encrypted=encrypted.ok_or("Contenu local absent")?;
            put(&credential,NAME,&encrypted,remote.as_ref().map(|h|h.etag.as_str()))?;
            let head=get(&credential)?.ok_or("Version publiée introuvable ; relancez la comparaison.")?;
            if head.bytes!=encrypted{return Err("Version distante modifiée après l’envoi ; relancez la comparaison.".into())}
            (stamp,head.etag,"pushed","Données locales chiffrées envoyées sur Nextcloud.")
        }
        Action::Pull=>{
            let (new_stamp,previous)=applied.ok_or("Application locale non effectuée")?;
            recovery=Some(previous.to_string_lossy().into_owned());
            (new_stamp,pull_head.ok_or("Version distante absente")?.etag,"pulled","Données Nextcloud appliquées. Le coffre est verrouillé ; l’état local précédent est conservé.")
        }
        Action::Conflict|Action::Deferred=>unreachable!(),
    };
    let message=match save_baseline(&path,&credential,new_stamp.clone(),etag.clone()){Ok(())=>message.to_string(),Err(e)=>format!("{message} État local non mémorisé : {e}. Relancez une comparaison.")};
    Ok(SyncResult{state:state.into(),message,local_stamp:new_stamp,remote_etag:etag,recovery})
}

// Pure three-way merge. No plaintext baseline is persisted by this helper.
// Conflicting edits (including deletion versus modification) remain explicit.
#[allow(dead_code)]
fn merge_records(base:&[serde_json::Value],local:&[serde_json::Value],remote:&[serde_json::Value])->Result<Option<Vec<serde_json::Value>>>{
    use std::collections::{BTreeMap,BTreeSet};
    fn index(rows:&[serde_json::Value])->Result<BTreeMap<String,&serde_json::Value>>{
        let mut map=BTreeMap::new();
        for row in rows{
            let id=row.get("id").and_then(|v|v.as_str()).filter(|v|!v.is_empty()).ok_or("Identifiant de synchronisation absent")?;
            if map.insert(id.to_owned(),row).is_some(){return Err("Identifiant de synchronisation dupliqué".into())}
        }
        Ok(map)
    }
    let b=index(base)?;let l=index(local)?;let r=index(remote)?;
    let ids=b.keys().chain(l.keys()).chain(r.keys()).collect::<BTreeSet<_>>();
    let mut result=Vec::new();
    for id in ids{
        let (before,left,right)=(b.get(id),l.get(id),r.get(id));
        let chosen=if left==right{left}else if left==before{right}else if right==before{left}else{return Ok(None)};
        if let Some(value)=chosen{result.push((**value).clone());}
    }
    Ok(Some(result))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn three_way_record_merge(){
        use serde_json::json;
        let a=json!({"id":"a","name":"old"});let b=json!({"id":"b","name":"new"});
        let changed=json!({"id":"a","name":"changed"});let other=json!({"id":"a","name":"other"});
        assert_eq!(merge_records(&[a.clone()],&[changed.clone()],&[a.clone(),b.clone()]).unwrap(),Some(vec![changed.clone(),b]));
        assert_eq!(merge_records(&[a.clone()],&[],&[a.clone()]).unwrap(),Some(vec![]));
        assert_eq!(merge_records(&[a.clone()],&[],&[changed.clone()]).unwrap(),None);
        assert_eq!(merge_records(&[a.clone()],&[changed],&[other]).unwrap(),None);
        assert!(merge_records(&[a.clone(),a],&[],&[]).is_err());
    }
    #[test]fn background_never_replaces_local_state(){
        assert_eq!(restrict_pull(Action::Pull,false),Action::Deferred);
        assert_eq!(restrict_pull(Action::Pull,true),Action::Pull);
        assert_eq!(restrict_pull(Action::Push,false),Action::Push);
        assert_eq!(restrict_pull(Action::Equal,false),Action::Equal);
        assert_eq!(restrict_pull(Action::Conflict,false),Action::Conflict);
        let b=Baseline{url:String::new(),username:String::new(),stamp:"published".into(),etag:"\"verified\"".into()};
        // A local edit after capturing/publishing the earlier snapshot is
        // still detected as a push, not accidentally marked synchronized.
        assert_eq!(decide(false,false,"new-edit",Some("\"verified\""),Some(&b)),Action::Push);
        assert_eq!(decide(false,false,"new-edit",Some("\"new-remote\""),Some(&b)),Action::Conflict);
    }
    #[test]fn conditional_and_conflict_decisions(){
        let base=Baseline{url:String::new(),username:String::new(),stamp:"A".into(),etag:"\"1\"".into()};
        assert_eq!(decide(false,false,"A",None,None),Action::Push);
        assert_eq!(decide(false,true,"B",Some("\"2\""),None),Action::Pull);
        assert_eq!(decide(false,false,"B",Some("\"2\""),None),Action::Conflict);
        assert_eq!(decide(false,false,"B",Some("\"1\""),Some(&base)),Action::Push);
        assert_eq!(decide(false,false,"A",Some("\"2\""),Some(&base)),Action::Pull);
        assert_eq!(decide(false,false,"B",Some("\"2\""),Some(&base)),Action::Conflict);
        assert_eq!(decide(false,false,"A",None,Some(&base)),Action::Conflict);
        assert_eq!(decide(true,false,"B",Some("\"2\""),Some(&base)),Action::Equal);
        assert!(strong_etag("\"abc\""));assert!(!strong_etag("W/\"abc\""));assert!(!strong_etag("*"));assert!(!strong_etag("\"a\r\nb\""));
    }
}
