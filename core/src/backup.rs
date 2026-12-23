//! Versioned backups; single process-wide upload/rotation gate and persisted successful stamp.
//! The background path never refreshes vault inactivity time or asks for credentials.
use crate::{cloud::{self, ArchiveVersion, BackupResult, SavedCredential}, err, load_config, vault::Vault, Config, Result};
use serde::{Deserialize,Serialize};
use std::{io::Write,path::{Path,PathBuf},sync::{Arc,Mutex,MutexGuard},time::{Duration,Instant,SystemTime,UNIX_EPOCH}};
use zeroize::Zeroizing;
const DEBOUNCE:Duration=Duration::from_secs(8);
const RETRY:Duration=Duration::from_secs(60);

#[derive(Clone,Debug,Eq,PartialEq)]
enum Target{Folder(String),Nextcloud(String,String)}
impl Target{
    fn from_config(config:&Config)->Result<Self>{
        if config.cloud_mode=="folder"{
            if !Path::new(&config.cloud_folder).is_absolute(){return Err("Choisissez un dossier de sauvegarde.".into())}
            Ok(Self::Folder(config.cloud_folder.clone()))
        }else{
            let url=cloud::normalize_url(&config.cloud_url).map_err(|_|"Autorisez d’abord Nextcloud.")?;
            if config.cloud_username.trim().is_empty(){return Err("Autorisez d’abord Nextcloud.".into())}
            Ok(Self::Nextcloud(url,config.cloud_username.clone()))
        }
    }
}
#[derive(Clone,Serialize,Deserialize)]
struct Completed{stamp:String,filename:String,time:u64,removed:usize,warning:Option<String>}
#[derive(Clone,Serialize)]
pub struct BackupStatus{pub state:String,pub message:String,pub last_filename:Option<String>,pub last_time:Option<u64>,pub removed:usize,pub warning:Option<String>}
struct Runtime{last:Option<Completed>,state:String,message:String,observed:Option<(String,Instant)>,retry_at:Option<Instant>}
pub struct BackupService{
    config_path:PathBuf,config_lock:Arc<Mutex<()>>,vault:Arc<Mutex<Vault>>,
    gate:Mutex<()>,runtime:Mutex<Runtime>,
}
impl BackupService{
    pub fn new(config_path:PathBuf,config_lock:Arc<Mutex<()>>,vault:Arc<Mutex<Vault>>)->Self{
        let last=std::fs::metadata(config_path.with_file_name("backup-state.json")).ok().filter(|m|m.len()<=16384)
            .and_then(|_|std::fs::read(config_path.with_file_name("backup-state.json")).ok()).and_then(|b|serde_json::from_slice(&b).ok());
        Self{config_path,config_lock,vault,gate:Mutex::new(()),runtime:Mutex::new(Runtime{last,state:"idle".into(),message:"Vérification des sauvegardes…".into(),observed:None,retry_at:None})}
    }
    pub fn start(self:&Arc<Self>){
        let weak=Arc::downgrade(self);
        std::thread::spawn(move||loop{
            std::thread::sleep(Duration::from_secs(3));
            let Some(service)=weak.upgrade() else{break};
            if let Err(e)=service.tick(){service.set_status("error",&e);}
        });
    }
    pub fn operation_guard(&self)->Result<MutexGuard<'_,()>>{self.gate.try_lock().map_err(|_|"Une sauvegarde est déjà en cours. Réessayez après sa fin.".into())}
    pub fn status(&self)->Result<BackupStatus>{
        let r=self.runtime.lock().map_err(err)?;
        Ok(BackupStatus{state:r.state.clone(),message:r.message.clone(),last_filename:r.last.as_ref().map(|x|x.filename.clone()),last_time:r.last.as_ref().map(|x|x.time),removed:r.last.as_ref().map(|x|x.removed).unwrap_or(0),warning:r.last.as_ref().and_then(|x|x.warning.clone())})
    }
    fn set_status(&self,state:&str,message:&str){
        if let Ok(mut r)=self.runtime.lock(){r.state=state.into();r.message=message.into();}
    }
    fn write_completed(&self,last:&Completed)->Result<()>{
        let dir=self.config_path.parent().ok_or("Dossier de configuration introuvable")?;
        let mut f=tempfile::NamedTempFile::new_in(dir).map_err(err)?;
        f.write_all(&serde_json::to_vec(last).map_err(err)?).map_err(err)?;
        f.as_file().sync_all().map_err(err)?;
        f.persist(self.config_path.with_file_name("backup-state.json")).map_err(err)?;
        Ok(())
    }
    fn config(&self)->Result<Config>{
        let _guard=self.config_lock.lock().map_err(err)?;
        load_config(&self.config_path)
    }
    fn execute(&self,expected:Option<Target>,password:Zeroizing<String>,remember:bool,automatic:bool,expected_stamp:Option<&str>)->Result<Option<BackupResult>>{
        let (config,target,credential,data,stamp)={
            let _guard=self.config_lock.lock().map_err(err)?;
            let config=load_config(&self.config_path)?;
            let target=Target::from_config(&config)?;
            if automatic&&!config.cloud_auto_backup{return Ok(None)}
            if expected.as_ref().is_some_and(|x|x!=&target){return Err("La destination a changé. Vérifiez les paramètres de sauvegarde.".into())}
            let mut vault=self.vault.lock().map_err(err)?;
            if automatic&&expected_stamp.is_some_and(|s|vault.backup_stamp(&config).ok().as_deref()!=Some(s)){return Ok(None)}
            let credential=match &target{
                Target::Folder(_)=>None,
                Target::Nextcloud(url,username)=>{
                    let supplied=!password.is_empty();
                    let value=if supplied{password.to_string()}else{vault.nextcloud_password_with_touch(url,username,!automatic)?.to_string()};
                    let c=SavedCredential{url:url.clone(),username:username.clone(),password:value,quantum_required:config.cloud_quantum_required};
                    cloud::validate_credential(&c)?;
                    if remember&&supplied{vault.remember_nextcloud(&c)?;}
                    Some(c)
                }
            };
            let (data,stamp)=vault.snapshot_stamped(&config,!automatic)?;
            (config,target,credential,data,stamp)
        };
        self.set_status("running",if automatic{"Sauvegarde automatique en cours…"}else{"Sauvegarde manuelle en cours…"});
        let mut result=match &target{
            Target::Folder(folder)=>cloud::write_folder(Path::new(folder),&data)?,
            Target::Nextcloud(..)=>cloud::upload(credential.as_ref().ok_or("Compte Nextcloud absent")?,&data)?,
        };
        // Retention is only attempted after a successful new upload. Check that the
        // destination and opt-in count have not changed during the upload.
        if config.cloud_keep_versions>0{
            match self.config(){
                Ok(current) if current.cloud_keep_versions==config.cloud_keep_versions&&current.cloud_quantum_required==config.cloud_quantum_required&&Target::from_config(&current).ok().as_ref()==Some(&target)=>{
                    // Verify the exact newly written encrypted bytes before deleting anything.
                    let verified=match &target{
                        Target::Folder(folder)=>cloud::read_folder_file(&Path::new(folder).join(&result.filename)),
                        Target::Nextcloud(..)=>cloud::download(credential.as_ref().ok_or("Compte Nextcloud absent")?,&result.filename),
                    };
                    match verified{
                        Ok(bytes) if bytes==data=>{
                            // The user may have changed the retention policy during readback.
                            if self.config().ok().is_some_and(|c|c.cloud_keep_versions==config.cloud_keep_versions&&c.cloud_quantum_required==config.cloud_quantum_required&&Target::from_config(&c).ok().as_ref()==Some(&target)){
                                let pruned=match &target{
                                    Target::Folder(folder)=>cloud::prune_folder(Path::new(folder),config.cloud_keep_versions,&result.filename),
                                    Target::Nextcloud(..)=>cloud::prune_webdav(credential.as_ref().ok_or("Compte Nextcloud absent")?,config.cloud_keep_versions,&result.filename),
                                };
                                match pruned{Ok(n)=>result.removed=n,Err(e)=>result.retention_warning=Some(e)}
                            }else{result.retention_warning=Some("Rétention modifiée pendant la vérification ; aucune rotation.".into());}
                        }
                        Ok(_)=>result.retention_warning=Some("La nouvelle archive ne correspond pas à la copie locale ; aucune suppression.".into()),
                        Err(e)=>result.retention_warning=Some(format!("Vérification de la nouvelle archive impossible ; aucune suppression : {e}")),
                    }
                }
                _=>result.retention_warning=Some("Paramètres modifiés pendant la sauvegarde ; rotation ignorée.".into()),
            }
        }
        let mut last=Completed{stamp,filename:result.filename.clone(),time:SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs(),removed:result.removed,warning:result.retention_warning.clone()};
        if let Err(e)=self.write_completed(&last){
            let warning=format!("Sauvegarde créée, état local non mémorisé : {e}");
            result.retention_warning=Some(match result.retention_warning.take(){Some(old)=>format!("{old} ; {warning}"),None=>warning});
            last.warning=result.retention_warning.clone();
        }
        let mut r=self.runtime.lock().map_err(err)?;
        r.last=Some(last);r.retry_at=None;r.observed=None;r.state="saved".into();
        r.message=if automatic{"Sauvegarde automatique terminée."}else{"Sauvegarde manuelle terminée."}.into();
        Ok(Some(result))
    }
    pub fn manual_folder(&self,folder:String)->Result<BackupResult>{
        let _guard=self.operation_guard()?;
        let result=self.execute(Some(Target::Folder(folder)),Zeroizing::new(String::new()),false,false,None).and_then(|r|r.ok_or("Sauvegarde annulée".into()));
        if let Err(e)=&result{self.set_status("error",e);}
        result
    }
    pub fn manual_nextcloud(&self,url:String,username:String,password:String,remember:bool)->Result<BackupResult>{
        let expected=Target::Nextcloud(cloud::normalize_url(&url)?,username);
        let _guard=self.operation_guard()?;
        let result=self.execute(Some(expected),Zeroizing::new(password),remember,false,None).and_then(|r|r.ok_or("Sauvegarde annulée".into()));
        if let Err(e)=&result{self.set_status("error",e);}
        result
    }
    pub fn list(&self,password:String)->Result<Vec<ArchiveVersion>>{
        let config=self.config()?;
        match Target::from_config(&config)?{
            Target::Folder(path)=>cloud::list_folder_versions(Path::new(&path)),
            Target::Nextcloud(url,username)=>{
                let password=if password.is_empty(){self.vault.lock().map_err(err)?.nextcloud_password(&url,&username)?.to_string()}else{password};
                cloud::list_webdav_versions(&SavedCredential{url,username,password,quantum_required:config.cloud_quantum_required})
            }
        }
    }
    fn tick(&self)->Result<()>{
        let Ok(_gate)=self.operation_guard() else{return Ok(())};
        let (config,stamp,unlocked)={
            let _guard=self.config_lock.lock().map_err(err)?;
            let config=load_config(&self.config_path)?;
            if !config.cloud_auto_backup{
                let mut r=self.runtime.lock().map_err(err)?;r.observed=None;r.retry_at=None;
                r.state="disabled".into();r.message="Sauvegarde automatique désactivée.".into();
                return Ok(())
            }
            if let Err(e)=Target::from_config(&config){self.set_status("waiting",&e);return Ok(())}
            let mut vault=self.vault.lock().map_err(err)?;
            let status=vault.status();
            if !status.exists{self.set_status("waiting","Créez un coffre pour activer les sauvegardes.");return Ok(())}
            (config.clone(),vault.backup_stamp(&config)?,status.unlocked)
        };
        let now=Instant::now();
        {
            let mut r=self.runtime.lock().map_err(err)?;
            if r.last.as_ref().is_some_and(|last|last.stamp==stamp){
                r.observed=None;r.retry_at=None;
                r.state="saved".into();r.message="Toutes les modifications sont sauvegardées.".into();return Ok(())
            }
            if r.observed.as_ref().map(|(old,_)|old.as_str())!=Some(stamp.as_str()){
                r.observed=Some((stamp.clone(),now));r.retry_at=None;
            }
            if !unlocked{r.state="waiting".into();r.message="Modifications en attente : déverrouillez le coffre.".into();return Ok(())}
            if r.retry_at.is_some_and(|t|t>now){return Ok(())}
            if r.observed.as_ref().is_some_and(|(_,since)|now.duration_since(*since)<DEBOUNCE){
                r.state="pending".into();r.message="Modifications détectées, sauvegarde automatique imminente.".into();return Ok(())
            }
        }
        // Capture again under both locks; if something changed, debounce its new stamp.
        if config.cloud_auto_backup{
            if let Err(e)=self.execute(None,Zeroizing::new(String::new()),false,true,Some(&stamp)){
                let mut r=self.runtime.lock().map_err(err)?;
                r.retry_at=Some(Instant::now()+RETRY);r.state="error".into();
                r.message=format!("Sauvegarde automatique en attente de réessai : {e}");
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    fn ready(service:&BackupService){
        let mut r=service.runtime.lock().unwrap();
        if let Some((_,since))=r.observed.as_mut(){*since=Instant::now()-DEBOUNCE;}
    }
    #[test]
    fn auto_debounce_lock_retention_and_restart(){
        let folder=tempfile::tempdir().unwrap();
        let backups=folder.path().join("backups");std::fs::create_dir(&backups).unwrap();
        let config_path=folder.path().join("config.json");
        let mut config=Config::default();
        config.cloud_mode="folder".into();config.cloud_folder=backups.to_string_lossy().into_owned();
        config.cloud_auto_backup=true;config.cloud_keep_versions=2;
        crate::save_config(&config_path,&config).unwrap();
        let lock=Arc::new(Mutex::new(()));
        let vault=Arc::new(Mutex::new(Vault::new(folder.path().join("vault.json"))));
        let pass="testing password long enough";
        vault.lock().unwrap().create(pass.to_string()).unwrap();
        let service=BackupService::new(config_path.clone(),lock.clone(),vault.clone());
        service.tick().unwrap();
        assert_eq!(service.status().unwrap().state,"pending");
        assert!(cloud::list_folder_versions(&backups).unwrap().is_empty());
        ready(&service);service.tick().unwrap();
        assert_eq!(cloud::list_folder_versions(&backups).unwrap().len(),1);
        let first=service.status().unwrap().last_filename.unwrap();
        service.tick().unwrap();assert_eq!(cloud::list_folder_versions(&backups).unwrap().len(),1);
        // A locked vault never bypasses lock or writes a new backup.
        config.theme="graphite".into();crate::save_config(&config_path,&config).unwrap();
        vault.lock().unwrap().lock();
        service.tick().unwrap();assert_eq!(service.status().unwrap().state,"waiting");
        assert_eq!(cloud::list_folder_versions(&backups).unwrap().len(),1);
        vault.lock().unwrap().unlock(pass.to_string()).unwrap();
        ready(&service);service.tick().unwrap();
        assert_eq!(cloud::list_folder_versions(&backups).unwrap().len(),2);
        assert!(backups.join(&first).exists());
        vault.lock().unwrap().put(crate::vault::Secret{id:"test".into(),label:"Test".into(),username:"demo".into(),kind:"password".into(),value:"example-secret".into(),passphrase:String::new()}).unwrap();
        service.tick().unwrap();ready(&service);service.tick().unwrap();
        assert_eq!(cloud::list_folder_versions(&backups).unwrap().len(),2);
        assert_eq!(service.status().unwrap().removed,1);
        let newest=service.status().unwrap().last_filename.unwrap();
        assert!(backups.join(&newest).exists());
        let service=BackupService::new(config_path,lock,vault);
        service.tick().unwrap();
        assert_eq!(service.status().unwrap().last_filename.as_deref(),Some(newest.as_str()));
        assert_eq!(cloud::list_folder_versions(&backups).unwrap().len(),2);
        assert_eq!(service.status().unwrap().state,"saved");
    }
}
