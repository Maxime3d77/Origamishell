//! Versioned, authenticated local vault. Never use as a shared writable database.
use crate::{err, Result, platform};
#[cfg(unix)] use std::os::unix::fs::PermissionsExt;
use argon2::{Algorithm, Argon2, Params, Version};
use base64::{engine::general_purpose::STANDARD, Engine};
use chacha20poly1305::{aead::{Aead, Payload}, KeyInit, XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions}, io::Write,
    path::{Path, PathBuf}, time::{Duration, Instant},
};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};
const AAD: &[u8] = b"OrigamiShell local vault v1";
const BACKUP_AAD: &[u8] = b"OrigamiShell encrypted snapshot v1";
pub const MAX_BACKUP: u64 = 40 * 1024 * 1024;
const MAX_FILE: u64 = 16 * 1024 * 1024;
#[derive(Serialize, Deserialize)]
struct Envelope { version: u8, salt: String, nonce: String, ciphertext: String }
#[derive(Clone, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct Secret {
    pub id: String, pub label: String, pub username: String, pub kind: String, pub value: String,
    #[serde(default,skip_serializing_if="String::is_empty")] pub passphrase: String,
}
#[derive(Serialize)]
pub struct SecretInfo { pub id: String, pub label: String, pub username: String, pub kind: String, pub has_passphrase: bool }
#[derive(Serialize)]
pub struct VaultStatus { pub exists: bool, pub unlocked: bool, pub idle_minutes: u16, pub remembered:bool, pub keyring_available:bool }
struct Unlocked {
    key: Zeroizing<[u8; 32]>, salt: [u8; 16], records: Vec<Secret>, at: Instant, revision: Vec<u8>,
}
pub struct PreparedRestore {
    pub folder:PathBuf,
    config:crate::Config,
    vault:Vec<u8>,
}
pub struct Vault { path: PathBuf, unlocked: Option<Unlocked>, idle_minutes: u16 }

fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes=[0;N]; getrandom::getrandom(&mut bytes).map_err(err)?; Ok(bytes)
}
fn derive(password: &str, salt: &[u8;16]) -> Result<Zeroizing<[u8;32]>> {
    let params=Params::new(65536,3,1,Some(32)).map_err(err)?;
    let argon=Argon2::new(Algorithm::Argon2id,Version::V0x13,params);
    let mut key=Zeroizing::new([0u8;32]);
    argon.hash_password_into(password.as_bytes(),salt,&mut *key).map_err(err)?;
    Ok(key)
}
fn cipher(key: &[u8;32]) -> XChaCha20Poly1305 { XChaCha20Poly1305::new(key.into()) }
fn decode<const N:usize>(encoded: &str) -> Result<[u8;N]> {
    STANDARD.decode(encoded).map_err(err)?.try_into().map_err(|_|"Format du coffre invalide".into())
}
fn encode_vault(key: &[u8;32],salt:&[u8;16], records:&[Secret]) -> Result<Vec<u8>> {
    let nonce=random::<24>()?;
    let plain=Zeroizing::new(serde_json::to_vec(records).map_err(err)?);
    let encrypted=cipher(key).encrypt(XNonce::from_slice(&nonce),Payload{msg:&plain,aad:AAD}).map_err(|_|"Chiffrement impossible")?;
    let bytes=serde_json::to_vec(&Envelope{version:1,salt:STANDARD.encode(salt),nonce:STANDARD.encode(nonce),ciphertext:STANDARD.encode(encrypted)}).map_err(err)?;
    if bytes.len() as u64>MAX_FILE {return Err("Coffre trop volumineux".into())}
    Ok(bytes)
}
fn open_vault_with_key(bytes:&[u8],key:Zeroizing<[u8;32]>) -> Result<Unlocked> {
    let env:Envelope=serde_json::from_slice(bytes).map_err(|_|"Format du coffre invalide")?;
    if env.version!=1{return Err("Version du coffre non prise en charge".into())}
    let salt=decode::<16>(&env.salt)?;
    let nonce=decode::<24>(&env.nonce)?;
    let encrypted=STANDARD.decode(env.ciphertext).map_err(err)?;
    let plain=Zeroizing::new(cipher(&key).decrypt(XNonce::from_slice(&nonce),Payload{msg:&encrypted,aad:AAD}).map_err(|_|"Mot de passe incorrect ou coffre endommagé")?);
    let records:Vec<Secret>=serde_json::from_slice(&plain).map_err(|_|"Contenu du coffre invalide")?;
    for record in &records { validate(record)?; }
    Ok(Unlocked{key,salt,records,at:Instant::now(),revision:bytes.to_vec()})
}
fn open_vault(bytes:&[u8],password:&str) -> Result<Unlocked> {
    let env:Envelope=serde_json::from_slice(bytes).map_err(|_|"Format du coffre invalide")?;
    if env.version!=1{return Err("Version du coffre non prise en charge".into())}
    let salt=decode::<16>(&env.salt)?;
    open_vault_with_key(bytes,derive(password,&salt)?)
}
fn read_checked(path:&Path)->Result<Vec<u8>>{
    if fs::metadata(path).map_err(err)?.len()>MAX_FILE{return Err("Coffre trop volumineux".into())}
    fs::read(path).map_err(err)
}
fn atomic_write(path:&Path,bytes:&[u8],first:bool)->Result<()> {
    let dir=path.parent().ok_or("Chemin invalide")?;
    fs::create_dir_all(dir).map_err(err)?;
    platform::private_dir(dir).map_err(err)?;
    let temp=dir.join(format!(".vault-{}-{}.tmp",std::process::id(),STANDARD.encode(random::<12>()?).replace('/',"_")));
    let result=(||{
        let mut f=platform::private_open(&temp).map_err(err)?;
        f.write_all(bytes).map_err(err)?;f.sync_all().map_err(err)?;drop(f);
        if first{fs::hard_link(&temp,path).map_err(err)?;fs::remove_file(&temp).map_err(err)?;}else{fs::rename(&temp,path).map_err(err)?;}
        platform::sync_dir(dir).map_err(err)?;Ok(())
    })();
    if result.is_err(){let _=fs::remove_file(temp);}
    result
}
fn validate(entry:&Secret)->Result<()>{
    if entry.id.is_empty() || entry.id.len()>100 || entry.label.trim().is_empty() || entry.label.len()>200 || entry.username.len()>200 || entry.value.is_empty() || entry.value.len()>1024*1024 || !matches!(entry.kind.as_str(),"password"|"ssh-key"|"note"|"nextcloud"){
        return Err("Entrée de coffre invalide".into());
    }
    if (!entry.passphrase.is_empty() && entry.kind!="ssh-key") || entry.passphrase.len()>4096 || entry.passphrase.contains('\0') {return Err("Phrase secrète de clé invalide".into())}
    if entry.kind=="password" && entry.value.chars().any(|c|c.is_control()){return Err("Caractères de contrôle interdits dans un mot de passe à insérer".into())}
    Ok(())
}
const SYNC_AAD:&[u8]=b"OrigamiShell portable sync v1";
#[derive(Serialize,Deserialize)]
struct SyncPayload {
    hosts:Vec<crate::Host>,workspaces:Vec<crate::Workspace>,snippets:Vec<crate::Snippet>,
    custom_themes:Vec<crate::CustomTheme>,secrets:Vec<Secret>,
}
impl SyncPayload {
    fn from_local(config:&crate::Config,records:&[Secret])->Self{
        let mut hosts=config.hosts.clone();
        for h in &mut hosts{
            // Device-specific paths and local resource redirection are never sent.
            h.identity.clear();h.rdp.share_folder.clear();h.rdp.share_drives.clear();h.rdp.monitors.clear();
        }
        Self{hosts,workspaces:config.workspaces.clone(),snippets:config.snippets.clone(),
            custom_themes:config.custom_themes.clone(),secrets:records.iter().filter(|s|s.kind!="nextcloud"&&s.id!="origami-nextcloud-v1").cloned().collect()}
    }
    fn validate(&self)->Result<()>{
        let mut cfg=crate::Config::default();
        cfg.hosts=self.hosts.clone();cfg.workspaces=self.workspaces.clone();cfg.snippets=self.snippets.clone();cfg.custom_themes=self.custom_themes.clone();cfg.validate()?;
        if self.hosts.iter().any(|h|!h.identity.is_empty()||!h.rdp.share_folder.is_empty()||!h.rdp.share_drives.is_empty()||!h.rdp.monitors.is_empty()){return Err("Chemin propre à un poste dans la synchronisation".into())}
        let mut ids=std::collections::HashSet::new();
        if self.secrets.len()>10_000{return Err("Trop d’entrées dans le coffre synchronisé".into())}
        for s in &self.secrets{
            validate(s)?;
            if s.kind=="nextcloud"||s.id=="origami-nextcloud-v1"||!ids.insert(&s.id){return Err("Entrée de coffre synchronisé invalide".into())}
        }
        Ok(())
    }
    fn empty(&self)->bool{self.hosts.is_empty()&&self.workspaces.is_empty()&&self.snippets.is_empty()&&self.custom_themes.is_empty()&&self.secrets.is_empty()}
}
fn sync_stamp(key:&[u8;32],plain:&[u8])->String{
    use sha2::{Digest,Sha256};
    // A local, keyed change detector (not a remote authentication token). Length framing
    // prevents extension; the AEAD below authenticates the actual remote payload.
    let mut h=Sha256::new();h.update(b"OrigamiShell sync local revision v1");h.update(key);h.update((plain.len() as u64).to_le_bytes());h.update(plain);
    format!("{:x}",h.finalize())
}
impl Vault {
    pub fn new(path:PathBuf)->Self{Self{path,unlocked:None,idle_minutes:30}}
    pub fn set_idle_minutes(&mut self,minutes:u16)->Result<()> {
        if !matches!(minutes,0|5|15|30|60){return Err("Délai de verrouillage invalide".into())}
        self.idle_minutes=minutes;self.expire();Ok(())
    }
    pub fn expire(&mut self){if self.idle_minutes!=0 && self.unlocked.as_ref().is_some_and(|v|v.at.elapsed()>=Duration::from_secs(u64::from(self.idle_minutes)*60)){self.lock();}}
    pub fn status(&mut self)->VaultStatus{self.expire();VaultStatus{exists:self.path.exists(),unlocked:self.unlocked.is_some(),idle_minutes:self.idle_minutes,remembered:self.keyring_marker().exists(),keyring_available:crate::keyring::available()}}
    pub fn lock(&mut self){self.unlocked=None;}
    // Per-device opt-in marker; never included in a cloud snapshot. Contains only an identifier.
    fn keyring_marker(&self)->PathBuf{self.path.with_file_name("vault-keyring.enabled")}
    fn keyring_id(&self,salt:&[u8;16])->String{
        use sha2::{Digest,Sha256};
        let mut h=Sha256::new();h.update(b"OrigamiShell OS keyring v1");h.update(self.path.as_os_str().as_encoded_bytes());h.update(salt);
        format!("{:x}",h.finalize())
    }
    fn marker_id(&self)->Result<Option<String>>{
        let path=self.keyring_marker();
        match fs::metadata(&path){
            Ok(m) if m.len()<=64=>{
                let id=fs::read_to_string(path).map_err(err)?;
                if id.len()==64&&id.bytes().all(|b|b.is_ascii_hexdigit()){Ok(Some(id))}else{Err("Marqueur du trousseau invalide".into())}
            }
            Ok(_)=>Err("Marqueur du trousseau invalide".into()),
            Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),
            Err(e)=>Err(err(e))
        }
    }
    pub fn remember_in_keyring(&mut self,enabled:bool)->Result<()> {
        let marker=self.keyring_marker();
        let previous=self.marker_id()?;
        if !enabled{
            // Disable the automatic access locally even if the external keyring
            // cannot be reached; never claim that a stale key was erased.
            if let Some(id)=previous{
                fs::remove_file(marker).map_err(err)?;
                if crate::keyring::clear(&id).is_err(){return Err("Déverrouillage automatique désactivé. Suppression de la clé impossible : retirez l’entrée OrigamiShell dans votre trousseau système.".into())}
            }
            return Ok(())
        }
        let (salt,key)={let data=self.access()?;(data.salt,Zeroizing::new(STANDARD.encode(&*data.key)))};
        let id=self.keyring_id(&salt);
        if let Some(previous)=previous.as_ref(){if previous!=&id{let _=crate::keyring::clear(previous);}}
        crate::keyring::store(&id,key.as_bytes())?;
        if let Err(e)=atomic_write(&marker,id.as_bytes(),false){let _=crate::keyring::clear(&id);return Err(e)}
        Ok(())
    }
    /// Only call at application startup. Manual/idle lock never reopens automatically.
    pub fn unlock_from_keyring(&mut self)->Result<bool>{
        if self.unlocked.is_some(){return Ok(true)}
        let Some(id)=self.marker_id()? else{return Ok(false)};
        let bytes=read_checked(&self.path)?;
        let env:Envelope=serde_json::from_slice(&bytes).map_err(err)?;
        let salt=decode::<16>(&env.salt)?;
        if id!=self.keyring_id(&salt){return Ok(false)}
        let value=crate::keyring::lookup(&id)?;
        let encoded=std::str::from_utf8(&value).map_err(|_|"Clé du trousseau invalide")?.trim();
        let key=Zeroizing::new(decode::<32>(encoded)?);
        self.unlocked=Some(open_vault_with_key(&bytes,key)?);
        Ok(true)
    }
    pub fn create(&mut self,password:String)->Result<()>{
        let password=Zeroizing::new(password);
        if self.path.exists(){return Err("Le coffre existe déjà".into())}
        if password.chars().count()<12||password.len()>1024{return Err("Choisissez une phrase secrète de 12 caractères minimum".into())}
        let salt=random::<16>()?;let key=derive(&password,&salt)?;
        let bytes=encode_vault(&key,&salt,&[])?;
        atomic_write(&self.path,&bytes,true)?;
        self.unlocked=Some(Unlocked{key,salt,records:vec![],at:Instant::now(),revision:bytes});
        Ok(())
    }
    pub fn unlock(&mut self,password:String)->Result<()>{
        let password=Zeroizing::new(password);
        if password.len()>1024{return Err("Phrase secrète trop longue".into())}
        // Any unlock attempt replaces the previous unlocked state.
        self.lock();
        self.unlocked=Some(open_vault(&read_checked(&self.path)?,&password)?);
        Ok(())
    }
    fn access(&mut self)->Result<&mut Unlocked>{
        self.expire();
        let data=self.unlocked.as_mut().ok_or("Coffre verrouillé")?;
        data.at=Instant::now();Ok(data)
    }
    pub fn list(&mut self)->Result<Vec<SecretInfo>>{
        Ok(self.access()?.records.iter().filter(|r|r.kind!="nextcloud").map(|r|SecretInfo{id:r.id.clone(),label:r.label.clone(),username:r.username.clone(),kind:r.kind.clone(),has_passphrase:!r.passphrase.is_empty()}).collect())
    }
    pub fn reveal(&mut self,id:&str)->Result<String>{self.access()?.records.iter().find(|r|r.id==id).map(|r|r.value.clone()).ok_or("Entrée introuvable".into())}
    pub fn key_passphrase(&mut self,id:&str)->Result<String>{self.access()?.records.iter().find(|r|r.id==id&&r.kind=="ssh-key").map(|r|r.passphrase.clone()).ok_or("Clé introuvable".into())}
    pub fn password(&mut self,id:&str)->Result<Zeroizing<String>>{
        self.access()?.records.iter().find(|r|r.id==id&&r.kind=="password").map(|r|Zeroizing::new(r.value.clone())).ok_or("Mot de passe introuvable".into())
    }
    pub fn ssh_credential(&mut self,id:&str,username:&str)->Result<crate::auth::Credential>{
        let record=self.access()?.records.iter().find(|r|r.id==id).ok_or("Compte du coffre introuvable : modifiez la connexion")?;
        if !record.username.is_empty() && record.username!=username {return Err("L’utilisateur SSH ne correspond pas au compte du coffre".into())}
        match record.kind.as_str(){
            "password"=>Ok(crate::auth::Credential::Password(Zeroizing::new(record.value.clone()))),
            "ssh-key" if !record.passphrase.is_empty()=>Ok(crate::auth::Credential::ProtectedKey(Zeroizing::new(record.value.clone()),Zeroizing::new(record.passphrase.clone()))),
            "ssh-key"=>Ok(crate::auth::Credential::Key(Zeroizing::new(record.value.clone()))),
            _=>Err("Ce secret n’est pas un compte SSH".into())
        }
    }
    pub fn rdp_password(&mut self, id: &str, username: &str) -> Result<Zeroizing<String>> {
        let record = self.access()?.records.iter().find(|r| r.id == id).ok_or("Compte du coffre introuvable")?;
        if record.kind != "password" || (!record.username.is_empty() && record.username != username) {
            return Err("Le compte du coffre doit être un mot de passe correspondant à l’utilisateur RDP".into());
        }
        Ok(Zeroizing::new(record.value.clone()))
    }
    pub fn web_password(&mut self,id:&str,username:&str)->Result<Zeroizing<String>>{
        let record=self.access()?.records.iter().find(|r|r.id==id).ok_or("Compte HTTPS du coffre introuvable.")?;
        if record.kind!="password"||(!record.username.is_empty()&&record.username!=username)||
            !crate::web_login::valid_username(username)||record.value.len()>16384{
            return Err("Le compte HTTPS doit correspondre à un mot de passe du coffre et à l’utilisateur du profil.".into())
        }
        Ok(Zeroizing::new(record.value.clone()))
    }
    pub(crate) fn sync_capture(&mut self,config:&crate::Config)->Result<(Zeroizing<Vec<u8>>,String,bool)>{
        self.sync_capture_with_touch(config,true)
    }
    pub(crate) fn sync_capture_with_touch(&mut self,config:&crate::Config,touch:bool)->Result<(Zeroizing<Vec<u8>>,String,bool)>{
        let path=self.path.clone();self.expire();
        let data=self.unlocked.as_mut().ok_or("Coffre verrouillé")?;
        if touch{data.at=Instant::now();}
        if read_checked(&path)?!=data.revision{return Err("Coffre modifié par un autre processus".into())}
        let payload=SyncPayload::from_local(config,&data.records);payload.validate()?;
        let plain=Zeroizing::new(serde_json::to_vec(&payload).map_err(err)?);
        if plain.len()>24*1024*1024{return Err("Données de synchronisation trop volumineuses".into())}
        let stamp=sync_stamp(&data.key,&plain);
        Ok((plain,stamp,payload.empty()))
    }
    pub(crate) fn sync_encrypt(plain:&[u8],phrase:&str)->Result<Vec<u8>>{
        let salt=random::<16>()?;let nonce=random::<24>()?;let key=derive(phrase,&salt)?;
        let encrypted=cipher(&key).encrypt(XNonce::from_slice(&nonce),Payload{msg:plain,aad:SYNC_AAD}).map_err(|_|"Chiffrement de synchronisation impossible")?;
        let bytes=serde_json::to_vec(&Envelope{version:1,salt:STANDARD.encode(salt),nonce:STANDARD.encode(nonce),ciphertext:STANDARD.encode(encrypted)}).map_err(err)?;
        if bytes.len() as u64>MAX_BACKUP{return Err("Données de synchronisation trop volumineuses".into())}
        Ok(bytes)
    }
    pub(crate) fn sync_decrypt(bytes:&[u8],phrase:&str)->Result<Zeroizing<Vec<u8>>>{
        if bytes.len() as u64>MAX_BACKUP{return Err("Données de synchronisation trop volumineuses".into())}
        let env:Envelope=serde_json::from_slice(bytes).map_err(|_|"Format de synchronisation invalide")?;
        if env.version!=1{return Err("Version de synchronisation non prise en charge".into())}
        let key=derive(phrase,&decode::<16>(&env.salt)?)?;
        let nonce=decode::<24>(&env.nonce)?;let encrypted=STANDARD.decode(env.ciphertext).map_err(err)?;
        let plain=Zeroizing::new(cipher(&key).decrypt(XNonce::from_slice(&nonce),Payload{msg:&encrypted,aad:SYNC_AAD}).map_err(|_|"Phrase de synchronisation incorrecte ou données altérées")?);
        if plain.len()>24*1024*1024{return Err("Données de synchronisation trop volumineuses".into())}
        let payload:SyncPayload=serde_json::from_slice(&plain).map_err(|_|"Contenu synchronisé invalide")?;payload.validate()?;
        Ok(Zeroizing::new(serde_json::to_vec(&payload).map_err(err)?))
    }
    pub(crate) fn sync_apply(&mut self,config_path:&Path,config:&crate::Config,plain:&[u8])->Result<(String,PathBuf)>{
        self.sync_apply_with_touch(config_path,config,plain,true)
    }
    pub(crate) fn sync_apply_with_touch(&mut self,config_path:&Path,config:&crate::Config,plain:&[u8],touch:bool)->Result<(String,PathBuf)>{
        let payload:SyncPayload=serde_json::from_slice(plain).map_err(err)?;payload.validate()?;
        let mut next=config.clone();next.hosts=payload.hosts;next.workspaces=payload.workspaces;next.snippets=payload.snippets;next.custom_themes=payload.custom_themes;
        for h in &mut next.hosts{
            if let Some(old)=config.hosts.iter().find(|old|old.id==h.id&&old.address==h.address&&old.port==h.port&&old.username==h.username&&old.protocol==h.protocol){
                if h.credential_id.is_empty(){h.identity=old.identity.clone();}
                h.rdp.share_folder=old.rdp.share_folder.clone();h.rdp.share_drives=old.rdp.share_drives.clone();h.rdp.monitors=old.rdp.monitors.clone();
            }
        }
        next.validate()?;
        let path=self.path.clone();self.expire();let data=self.unlocked.as_mut().ok_or("Coffre verrouillé")?;
        if touch{data.at=Instant::now();}
        if read_checked(&path)?!=data.revision{return Err("Le coffre local a changé".into())}
        let mut records=payload.secrets;
        records.extend(data.records.iter().filter(|s|s.kind=="nextcloud"||s.id=="origami-nextcloud-v1").cloned());
        let next_vault=encode_vault(&data.key,&data.salt,&records)?;
        let stamp=sync_stamp(&data.key,plain);
        let prepared=PreparedRestore{folder:config_path.parent().ok_or("Dossier local invalide")?.to_owned(),config:next,vault:next_vault};
        let previous=self.apply_restore(config_path,&prepared)?;
        Ok((stamp,previous))
    }
    /// Local stamp over the complete persisted configuration and encrypted vault.
    fn stamp(config:&crate::Config,revision:&[u8])->Result<String>{
        use sha2::{Digest,Sha256};
        let config=serde_json::to_vec(config).map_err(err)?;
        let mut h=Sha256::new();h.update(b"OrigamiShell snapshot revision v1");
        h.update((config.len() as u64).to_le_bytes());h.update(config);h.update(revision);
        Ok(format!("{:x}",h.finalize()))
    }
    pub fn backup_stamp(&self,config:&crate::Config)->Result<String>{Self::stamp(config,&read_checked(&self.path)?)}
    /// Encrypt configuration and the existing encrypted vault as one snapshot.
    pub fn snapshot(&mut self,config:&crate::Config)->Result<Vec<u8>>{self.snapshot_stamped(config,true).map(|(data,_)|data)}
    pub fn snapshot_stamped(&mut self,config:&crate::Config,touch:bool)->Result<(Vec<u8>,String)>{
        config.validate()?;
        let path=self.path.clone();
        self.expire();
        let data=self.unlocked.as_mut().ok_or("Coffre verrouillé")?;
        if touch{data.at=Instant::now();}
        if read_checked(&path)?!=data.revision{return Err("Coffre modifié par un autre processus".into())}
        let stamp=Self::stamp(config,&data.revision)?;
        let nonce=random::<24>()?;
        let plain=Zeroizing::new(serde_json::to_vec(&(config,STANDARD.encode(&data.revision))).map_err(err)?);
        let encrypted=cipher(&data.key).encrypt(XNonce::from_slice(&nonce),Payload{msg:&plain,aad:BACKUP_AAD}).map_err(|_|"Chiffrement de la sauvegarde impossible")?;
        let bytes=serde_json::to_vec(&Envelope{version:1,salt:STANDARD.encode(data.salt),nonce:STANDARD.encode(nonce),ciphertext:STANDARD.encode(encrypted)}).map_err(err)?;
        if bytes.len() as u64>MAX_BACKUP{return Err("Sauvegarde trop volumineuse".into())}
        Ok((bytes,stamp))
    }
    pub fn nextcloud_password(&mut self,url:&str,username:&str)->Result<Zeroizing<String>> {self.nextcloud_password_with_touch(url,username,true)}
    pub fn nextcloud_password_with_touch(&mut self,url:&str,username:&str,touch:bool)->Result<Zeroizing<String>> {
        self.expire();
        let data=self.unlocked.as_mut().ok_or("Coffre verrouillé")?;
        if touch{data.at=Instant::now();}
        let r=data.records.iter().find(|r|r.id=="origami-nextcloud-v1"&&r.kind=="nextcloud").ok_or("Mot de passe d’application Nextcloud non enregistré")?;
        let data:crate::cloud::SavedCredential=serde_json::from_str(&r.value).map_err(|_|"Identifiant Nextcloud invalide")?;
        if data.url!=url || data.username!=username{return Err("L’adresse ou le compte Nextcloud a changé ; saisissez son mot de passe d’application".into())}
        Ok(Zeroizing::new(data.password.clone()))
    }
    pub fn remember_nextcloud(&mut self,credential:&crate::cloud::SavedCredential)->Result<()> {
        self.put(Secret{id:"origami-nextcloud-v1".into(),label:"Nextcloud".into(),username:credential.username.clone(),kind:"nextcloud".into(),value:serde_json::to_string(credential).map_err(err)?,passphrase:String::new()})
    }
    /// Per-device, encrypted record; excluded from portable sync by the nextcloud kind.
    pub fn remember_sync_phrase(&mut self,url:&str,username:&str,phrase:String)->Result<()> {
        let phrase=Zeroizing::new(phrase);
        if phrase.chars().count()<12||phrase.len()>1024{return Err("Phrase de synchronisation invalide (12 caractères minimum).".into())}
        let url=crate::cloud::normalize_url(url)?;
        self.nextcloud_password(&url,username)?;
        let value=serde_json::to_string(&(url,&*phrase)).map_err(err)?;
        self.put(Secret{id:"origami-nextcloud-sync-v1".into(),label:"Synchronisation Nextcloud (locale)".into(),username:username.into(),kind:"nextcloud".into(),value,passphrase:String::new()})
    }
    pub fn sync_phrase(&mut self,url:&str,username:&str)->Result<Zeroizing<String>> {
        self.expire();
        let data=self.unlocked.as_ref().ok_or("Coffre verrouillé")?;
        let r=data.records.iter().find(|r|r.id=="origami-nextcloud-sync-v1"&&r.kind=="nextcloud").ok_or("Configurez la phrase de synchronisation automatique.")?;
        let (stored,phrase):(String,String)=serde_json::from_str(&r.value).map_err(|_|"Phrase de synchronisation locale invalide")?;
        let phrase=Zeroizing::new(phrase);
        if stored!=crate::cloud::normalize_url(url)?||r.username!=username{return Err("Destination Nextcloud modifiée ; reconfigurez la synchronisation automatique.".into())}
        Ok(phrase)
    }
    /// Decrypt and validate the snapshot, returning configuration plus the original vault envelope.
    pub fn decode_snapshot(bytes:&[u8],password:String)->Result<(crate::Config,Vec<u8>)> {
        let password=Zeroizing::new(password);
        if bytes.len() as u64>MAX_BACKUP||password.len()>1024{return Err("Sauvegarde ou phrase secrète trop volumineuse".into())}
        let env:Envelope=serde_json::from_slice(bytes).map_err(|_|"Format de sauvegarde invalide")?;
        if env.version!=1{return Err("Version de sauvegarde inconnue".into())}
        let salt=decode::<16>(&env.salt)?;let nonce=decode::<24>(&env.nonce)?;
        let key=derive(&password,&salt)?;
        let encrypted=STANDARD.decode(env.ciphertext).map_err(err)?;
        let plain=Zeroizing::new(cipher(&key).decrypt(XNonce::from_slice(&nonce),Payload{msg:&encrypted,aad:BACKUP_AAD}).map_err(|_|"Mot de passe maître incorrect ou sauvegarde altérée")?);
        let (config,vault):(crate::Config,String)=serde_json::from_slice(&plain).map_err(|_|"Contenu de sauvegarde invalide")?;
        config.validate()?;
        let vault=STANDARD.decode(vault).map_err(err)?;
        if vault.len() as u64>MAX_FILE{return Err("Coffre sauvegardé trop volumineux".into())}
        let _=open_vault(&vault,&password)?;
        Ok((config,vault))
    }
    /// Restore into a separate private folder; never overwrite the live files here.
    pub fn restore_to_folder(bytes:&[u8],password:String,config_dir:&Path)->Result<PreparedRestore>{
        let (config,vault)=Self::decode_snapshot(bytes,password)?;
        fs::create_dir_all(config_dir).map_err(err)?;
        let folder=tempfile::Builder::new().prefix("restauration-origami-").tempdir_in(config_dir).map_err(err)?;
        platform::private_dir(folder.path()).map_err(err)?;
        crate::save_config(&folder.path().join("config.json"),&config)?;
        atomic_write(&folder.path().join("vault.json"),&vault,true)?;
        Ok(PreparedRestore{folder:folder.keep(),config,vault})
    }
    /// Preserve the live files before atomically replacing each file. In case the
    /// second replacement fails, attempt rollback; the recovery folder is retained.
    pub fn apply_restore(&mut self,config_path:&Path,prepared:&PreparedRestore)->Result<PathBuf>{
        let dir=config_path.parent().ok_or("Dossier de configuration introuvable")?;
        if self.path.parent()!=Some(dir){return Err("Chemins de restauration incohérents".into())}
        prepared.config.validate()?;
        // The prepared bytes were decrypted and validated in restore_to_folder.
        let prior=tempfile::Builder::new().prefix("avant-restauration-").tempdir_in(dir).map_err(err)?;
        platform::private_dir(prior.path()).map_err(err)?;
        if fs::metadata(config_path).is_ok_and(|m|m.len()>8*1024*1024){return Err("Configuration locale trop volumineuse ; sauvegardez-la manuellement avant restauration".into())}
        let old_config=match fs::read(config_path){Ok(v)=>Some(v),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>None,Err(e)=>return Err(err(e))};
        let old_vault=match read_checked(&self.path){Ok(v)=>Some(v),Err(_) if !self.path.exists()=>None,Err(e)=>return Err(e)};
        if let Some(bytes)=&old_config{atomic_write(&prior.path().join("config.json"),bytes,true)?;}
        if let Some(bytes)=&old_vault{atomic_write(&prior.path().join("vault.json"),bytes,true)?;}
        let recovery=prior.keep();
        let config_bytes=serde_json::to_vec_pretty(&prepared.config).map_err(err)?;
        let result=(||->Result<()>{
            atomic_write(config_path,&config_bytes,false)?;
            atomic_write(&self.path,&prepared.vault,false)?;
            Ok(())
        })();
        if let Err(e)=result{
            let rollback=|path:&Path,old:Option<&Vec<u8>>|->Result<()>{
                if let Some(bytes)=old{atomic_write(path,bytes,false)}
                else if path.exists(){fs::remove_file(path).map_err(err)}else{Ok(())}
            };
            let a=rollback(config_path,old_config.as_ref());let b=rollback(&self.path,old_vault.as_ref());
            self.lock();
            return Err(format!("Restauration échouée : {e}. Copie précédente : {}. {}",recovery.display(),
                if a.is_ok()&&b.is_ok(){"État précédent rétabli."}else{"Rétablissez les fichiers depuis la copie précédente."}))
        }
        self.lock();self.set_idle_minutes(prepared.config.vault_idle_minutes)?;
        Ok(recovery)
    }
    fn commit(path:&Path,data:&mut Unlocked)->Result<()>{
        if read_checked(path)?!=data.revision{return Err("Coffre modifié par un autre processus : verrouillez puis rechargez-le".into())}
        let bytes=encode_vault(&data.key,&data.salt,&data.records)?;
        atomic_write(path,&bytes,false)?;data.revision=bytes;Ok(())
    }
    pub fn put(&mut self,entry:Secret)->Result<()>{
        validate(&entry)?;let path=self.path.clone();let data=self.access()?;
        let i=data.records.iter().position(|r|r.id==entry.id);
        let old=if let Some(i)=i{Some(std::mem::replace(&mut data.records[i],entry))}else{data.records.push(entry);None};
        if let Err(e)=Self::commit(&path,data){
            if let Some(i)=i{data.records[i]=old.expect("ancienne entrée");}else{data.records.pop();}
            return Err(e);
        }Ok(())
    }
    pub fn remove(&mut self,id:&str)->Result<()>{
        let path=self.path.clone();let data=self.access()?;
        let i=data.records.iter().position(|r|r.id==id).ok_or("Entrée introuvable")?;
        let old=data.records.remove(i);
        if let Err(e)=Self::commit(&path,data){data.records.insert(i,old);return Err(e)}Ok(())
    }
}
#[cfg(test)]
mod tests{
    #[test]fn automatic_sync_phrase_is_local_and_does_not_extend_idle() {
        let dir=tempfile::tempdir().unwrap();
        let mut v=Vault::new(dir.path().join("vault.json"));
        v.create("long test master phrase".into()).unwrap();
        let url="https://cloud.example/remote.php/dav/files/demo/folder";
        let cred=crate::cloud::SavedCredential{url:url.into(),username:"demo".into(),password:"device-password".into(),quantum_required:false};
        v.remember_nextcloud(&cred).unwrap();
        let config=crate::Config::default();
        let before=v.sync_capture(&config).unwrap().1;
        v.remember_sync_phrase(url,"demo","long portable sync phrase".into()).unwrap();
        let at=v.unlocked.as_ref().unwrap().at;
        assert_eq!(v.sync_phrase(url,"demo").unwrap().as_str(),"long portable sync phrase");
        assert!(v.sync_phrase(url,"other").is_err());
        assert_eq!(v.sync_capture_with_touch(&config,false).unwrap().1,before);
        assert_eq!(v.unlocked.as_ref().unwrap().at,at);
        assert!(v.list().unwrap().is_empty());
        v.lock();assert!(v.sync_phrase(url,"demo").is_err());
        v.unlock("long test master phrase".into()).unwrap();
        assert_eq!(v.sync_phrase(url,"demo").unwrap().as_str(),"long portable sync phrase");
    }
    #[test]fn sync_preserves_device_credentials_and_rejects_wrong_phrase(){
        let a=tempfile::tempdir().unwrap();let b=tempfile::tempdir().unwrap();
        let mut va=super::Vault::new(a.path().join("vault.json"));let mut vb=super::Vault::new(b.path().join("vault.json"));
        va.create("local vault password A".into()).unwrap();vb.create("local vault password B".into()).unwrap();
        let mut ca=crate::Config::default();ca.snippets.push(crate::Snippet{id:"s".into(),name:"Status".into(),command:"uptime".into()});
        let cb=crate::Config::default();let path=b.path().join("config.json");crate::save_config(&path,&cb).unwrap();
        va.put(super::Secret{id:"demo".into(),label:"Example".into(),username:"demo".into(),kind:"password".into(),value:"demo-secret-A".into(),passphrase:String::new()}).unwrap();
        let cred=crate::cloud::SavedCredential{url:"https://cloud.example/remote.php/dav/files/demo/folder".into(),username:"demo".into(),password:"device-B".into(),quantum_required:false};vb.remember_nextcloud(&cred).unwrap();
        let (payload,_,_)=va.sync_capture(&ca).unwrap();
        let bytes=super::Vault::sync_encrypt(&payload,"shared sync phrase 123").unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("demo-secret-A"));
        assert!(super::Vault::sync_decrypt(&bytes,"wrong phrase").is_err());
        let decoded=super::Vault::sync_decrypt(&bytes,"shared sync phrase 123").unwrap();
        let (stamp,prior)=vb.sync_apply(&path,&cb,&decoded).unwrap();assert!(prior.join("vault.json").is_file());assert!(!vb.status().unlocked);
        vb.unlock("local vault password B".into()).unwrap();
        assert_eq!(vb.reveal("demo").unwrap(),"demo-secret-A");assert_eq!(vb.nextcloud_password(&cred.url,&cred.username).unwrap().as_str(),"device-B");
        let synced=crate::load_config(&path).unwrap();assert_eq!(synced.snippets[0].command,"uptime");
        assert_eq!(vb.sync_capture(&synced).unwrap().1,stamp);
    }
    #[test]fn passphrase_is_encrypted_and_legacy_entries_load(){
        let legacy:Secret=serde_json::from_str(r#"{"id":"old","label":"Legacy","username":"","kind":"ssh-key","value":"key"}"#).unwrap();
        assert!(legacy.passphrase.is_empty());
        let secret=Secret{id:"new".into(),label:"Protected".into(),username:"user".into(),kind:"ssh-key".into(),value:"key".into(),passphrase:"unique-phrase-123".into()};
        let key=[42u8;32];let salt=[21u8;16];let bytes=encode_vault(&key,&salt,&[secret]).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("unique-phrase-123"));
        let opened=open_vault_with_key(&bytes,Zeroizing::new(key)).unwrap();
        assert_eq!(opened.records[0].passphrase,"unique-phrase-123");
    }
    #[test]fn derived_key_opens_authenticated_vault(){
        let key=Zeroizing::new([42u8;32]);
        let salt=[1u8;16];let bytes=encode_vault(&key,&salt,&[]).unwrap();
        assert!(open_vault_with_key(&bytes,Zeroizing::new([42u8;32])).is_ok());
        assert!(open_vault_with_key(&bytes,Zeroizing::new([43u8;32])).is_err());
    }

    use super::*;
    #[test]fn selectable_lock_and_snapshot(){
        let dir=tempfile::tempdir().unwrap();let path=dir.path().join("vault.json");
        let mut v=Vault::new(path);
        assert!(v.set_idle_minutes(42).is_err());
        v.create("test maître sauvegarde".into()).unwrap();
        v.set_idle_minutes(0).unwrap();
        v.unlocked.as_mut().unwrap().at=Instant::now()-Duration::from_secs(86400);
        assert!(v.status().unlocked);
        v.set_idle_minutes(5).unwrap();assert!(!v.status().unlocked);
        v.unlock("test maître sauvegarde".into()).unwrap();
        let cred=crate::cloud::SavedCredential{url:"https://cloud.example/remote.php/dav/files/demo".into(),username:"demo".into(),password:"app-test-secret".into(),quantum_required:false};
        v.remember_nextcloud(&cred).unwrap();
        assert_eq!(v.nextcloud_password(&cred.url,&cred.username).unwrap().as_str(),"app-test-secret");
        assert!(v.nextcloud_password("https://other.example/remote.php/dav/files/demo",&cred.username).is_err());
        assert!(v.list().unwrap().is_empty());
        let mut config=crate::Config::default();config.cloud_url=cred.url.clone();config.cloud_username=cred.username.clone();
        let previous_activity=Instant::now()-Duration::from_secs(60);
        v.unlocked.as_mut().unwrap().at=previous_activity;
        assert_eq!(v.nextcloud_password_with_touch(&cred.url,&cred.username,false).unwrap().as_str(),"app-test-secret");
        let (backup,stamp)=v.snapshot_stamped(&config,false).unwrap();
        assert_eq!(v.unlocked.as_ref().unwrap().at,previous_activity);
        assert_eq!(v.backup_stamp(&config).unwrap(),stamp);
        assert!(!String::from_utf8_lossy(&backup).contains("cloud.example"));
        assert!(!String::from_utf8_lossy(&backup).contains("app-test-secret"));
        let (restored,envelope)=Vault::decode_snapshot(&backup,"test maître sauvegarde".into()).unwrap();
        assert_eq!(restored.cloud_url,config.cloud_url);
        assert!(open_vault(&envelope,"test maître sauvegarde").is_ok());
        let config_path=dir.path().join("config.json");
        let mut old=crate::Config::default();old.cloud_username="ancien".into();
        crate::save_config(&config_path,&old).unwrap();
        let prepared=Vault::restore_to_folder(&backup,"test maître sauvegarde".into(),dir.path()).unwrap();
        let previous=v.apply_restore(&config_path,&prepared).unwrap();
        assert_eq!(crate::load_config(&config_path).unwrap().cloud_username,"demo");
        assert_eq!(crate::load_config(&previous.join("config.json")).unwrap().cloud_username,"ancien");
        assert!(previous.join("vault.json").exists());
        assert!(!v.status().unlocked);
        assert!(Vault::decode_snapshot(&backup,"wrong".into()).is_err());
        let mut env:Envelope=serde_json::from_slice(&backup).unwrap();let mut ct=STANDARD.decode(env.ciphertext).unwrap();ct[0]^=1;env.ciphertext=STANDARD.encode(ct);
        assert!(Vault::decode_snapshot(&serde_json::to_vec(&env).unwrap(),"test maître sauvegarde".into()).is_err());
    }
    #[test]fn web_password_checks_kind_username_and_lock(){
        let dir=tempfile::tempdir().unwrap();
        let mut vault=Vault::new(dir.path().join("vault.json"));
        vault.create("master test phrase for web".into()).unwrap();
        vault.put(Secret{id:"pw".into(),label:"device".into(),username:"admin".into(),kind:"password".into(),value:"fake-device-password".into(),passphrase:String::new()}).unwrap();
        vault.put(Secret{id:"note".into(),label:"note".into(),username:"admin".into(),kind:"note".into(),value:"not-a-password".into(),passphrase:String::new()}).unwrap();
        assert_eq!(vault.web_password("pw","admin").unwrap().as_str(),"fake-device-password");
        assert!(vault.web_password("pw","other").is_err());
        assert!(vault.web_password("note","admin").is_err());
        assert!(vault.web_password("pw","").is_err());
        vault.lock();assert!(vault.web_password("pw","admin").is_err());
    }
    #[test]fn vault_roundtrip_and_tamper(){
        let folder=std::env::temp_dir().join(format!("origami-vault-{}",std::process::id()));let path=folder.join("vault.json");
        let mut v=Vault::new(path.clone());
        v.create("phrase secrète très longue".into()).unwrap();
        v.put(Secret{id:"1".into(),label:"prod".into(),username:"root".into(),kind:"password".into(),value:"secret-test-123".into(),passphrase:String::new()}).unwrap();
        assert_eq!(v.password("1").unwrap().as_str(),"secret-test-123");
        assert!(matches!(v.ssh_credential("1","root").unwrap(),crate::auth::Credential::Password(_)));
        assert!(v.ssh_credential("1","other").is_err());
        assert!(v.ssh_credential("missing","root").is_err());
        let raw=fs::read(&path).unwrap();assert!(!String::from_utf8_lossy(&raw).contains("secret-test-123"));#[cfg(unix)] assert_eq!(fs::metadata(&path).unwrap().permissions().mode()&0o777,0o600);
        v.lock();assert!(v.list().is_err());assert!(v.ssh_credential("1","root").is_err());assert!(v.unlock("wrong".into()).is_err());
        v.unlock("phrase secrète très longue".into()).unwrap();assert_eq!(v.reveal("1").unwrap(),"secret-test-123");
        v.remove("1").unwrap();assert!(v.list().unwrap().is_empty());v.lock();
        let mut env:Envelope=serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();let mut ct=STANDARD.decode(&env.ciphertext).unwrap();ct[0]^=1;env.ciphertext=STANDARD.encode(ct);fs::write(&path,serde_json::to_vec(&env).unwrap()).unwrap();
        assert!(v.unlock("phrase secrète très longue".into()).is_err());fs::remove_dir_all(folder).unwrap();
    }
}
