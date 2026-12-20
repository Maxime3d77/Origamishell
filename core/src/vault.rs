//! Versioned, authenticated local vault. Never use as a shared writable database.
use crate::{err, Result};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::{engine::general_purpose::STANDARD, Engine};
use chacha20poly1305::{aead::{Aead, Payload}, KeyInit, XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions}, io::Write, os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf}, time::{Duration, Instant},
};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};
const AAD: &[u8] = b"OrigamiShell local vault v1";
const IDLE: Duration = Duration::from_secs(300);
const MAX_FILE: u64 = 16 * 1024 * 1024;
#[derive(Serialize, Deserialize)]
struct Envelope { version: u8, salt: String, nonce: String, ciphertext: String }
#[derive(Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct Secret {
    pub id: String, pub label: String, pub username: String, pub kind: String, pub value: String
}
#[derive(Serialize)]
pub struct SecretInfo { pub id: String, pub label: String, pub username: String, pub kind: String }
#[derive(Serialize)]
pub struct VaultStatus { pub exists: bool, pub unlocked: bool }
struct Unlocked {
    key: Zeroizing<[u8; 32]>, salt: [u8; 16], records: Vec<Secret>, at: Instant, revision: Vec<u8>,
}
pub struct Vault { path: PathBuf, unlocked: Option<Unlocked> }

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
fn open_vault(bytes:&[u8],password:&str) -> Result<Unlocked> {
    let env:Envelope=serde_json::from_slice(bytes).map_err(|_|"Format du coffre invalide")?;
    if env.version!=1{return Err("Version du coffre non prise en charge".into())}
    let salt=decode::<16>(&env.salt)?;
    let nonce=decode::<24>(&env.nonce)?;
    let encrypted=STANDARD.decode(env.ciphertext).map_err(err)?;
    let key=derive(password,&salt)?;
    let plain=Zeroizing::new(cipher(&key).decrypt(XNonce::from_slice(&nonce),Payload{msg:&encrypted,aad:AAD}).map_err(|_|"Mot de passe incorrect ou coffre endommagé")?);
    let records:Vec<Secret>=serde_json::from_slice(&plain).map_err(|_|"Contenu du coffre invalide")?;
    for record in &records { validate(record)?; }
    Ok(Unlocked{key,salt,records,at:Instant::now(),revision:bytes.to_vec()})
}
fn read_checked(path:&Path)->Result<Vec<u8>>{
    if fs::metadata(path).map_err(err)?.len()>MAX_FILE{return Err("Coffre trop volumineux".into())}
    fs::read(path).map_err(err)
}
fn atomic_write(path:&Path,bytes:&[u8],first:bool)->Result<()> {
    let dir=path.parent().ok_or("Chemin invalide")?;
    fs::create_dir_all(dir).map_err(err)?;
    fs::set_permissions(dir,fs::Permissions::from_mode(0o700)).map_err(err)?;
    let temp=dir.join(format!(".vault-{}-{}.tmp",std::process::id(),STANDARD.encode(random::<12>()?).replace('/',"_")));
    let result=(||{
        let mut f=OpenOptions::new().create_new(true).write(true).mode(0o600).open(&temp).map_err(err)?;
        f.write_all(bytes).map_err(err)?;f.sync_all().map_err(err)?;drop(f);
        if first{fs::hard_link(&temp,path).map_err(err)?;fs::remove_file(&temp).map_err(err)?;}else{fs::rename(&temp,path).map_err(err)?;}
        fs::File::open(dir).and_then(|d|d.sync_all()).map_err(err)?;Ok(())
    })();
    if result.is_err(){let _=fs::remove_file(temp);}
    result
}
fn validate(entry:&Secret)->Result<()>{
    if entry.id.is_empty() || entry.id.len()>100 || entry.label.trim().is_empty() || entry.label.len()>200 || entry.username.len()>200 || entry.value.is_empty() || entry.value.len()>1024*1024 || !matches!(entry.kind.as_str(),"password"|"ssh-key"|"note"){
        return Err("Entrée de coffre invalide".into());
    }
    if entry.kind=="password" && entry.value.chars().any(|c|c.is_control()){return Err("Caractères de contrôle interdits dans un mot de passe à insérer".into())}
    Ok(())
}
impl Vault {
    pub fn new(path:PathBuf)->Self{Self{path,unlocked:None}}
    pub fn expire(&mut self){if self.unlocked.as_ref().is_some_and(|v|v.at.elapsed()>=IDLE){self.lock();}}
    pub fn status(&mut self)->VaultStatus{self.expire();VaultStatus{exists:self.path.exists(),unlocked:self.unlocked.is_some()}}
    pub fn lock(&mut self){self.unlocked=None;}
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
        Ok(self.access()?.records.iter().map(|r|SecretInfo{id:r.id.clone(),label:r.label.clone(),username:r.username.clone(),kind:r.kind.clone()}).collect())
    }
    pub fn reveal(&mut self,id:&str)->Result<String>{self.access()?.records.iter().find(|r|r.id==id).map(|r|r.value.clone()).ok_or("Entrée introuvable".into())}
    pub fn password(&mut self,id:&str)->Result<Zeroizing<String>>{
        self.access()?.records.iter().find(|r|r.id==id&&r.kind=="password").map(|r|Zeroizing::new(r.value.clone())).ok_or("Mot de passe introuvable".into())
    }
    pub fn ssh_credential(&mut self,id:&str,username:&str)->Result<crate::auth::Credential>{
        let record=self.access()?.records.iter().find(|r|r.id==id).ok_or("Compte du coffre introuvable : modifiez la connexion")?;
        if !record.username.is_empty() && record.username!=username {return Err("L’utilisateur SSH ne correspond pas au compte du coffre".into())}
        match record.kind.as_str(){
            "password"=>Ok(crate::auth::Credential::Password(Zeroizing::new(record.value.clone()))),
            "ssh-key"=>Ok(crate::auth::Credential::Key(Zeroizing::new(record.value.clone()))),
            _=>Err("Ce secret n’est pas un compte SSH".into())
        }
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
    use super::*;
    #[test]fn vault_roundtrip_and_tamper(){
        let folder=std::env::temp_dir().join(format!("origami-vault-{}",std::process::id()));let path=folder.join("vault.json");
        let mut v=Vault::new(path.clone());
        v.create("phrase secrète très longue".into()).unwrap();
        v.put(Secret{id:"1".into(),label:"prod".into(),username:"root".into(),kind:"password".into(),value:"secret-test-123".into()}).unwrap();
        assert_eq!(v.password("1").unwrap().as_str(),"secret-test-123");
        assert!(matches!(v.ssh_credential("1","root").unwrap(),crate::auth::Credential::Password(_)));
        assert!(v.ssh_credential("1","other").is_err());
        assert!(v.ssh_credential("missing","root").is_err());
        let raw=fs::read(&path).unwrap();assert!(!String::from_utf8_lossy(&raw).contains("secret-test-123"));assert_eq!(fs::metadata(&path).unwrap().permissions().mode()&0o777,0o600);
        v.lock();assert!(v.list().is_err());assert!(v.ssh_credential("1","root").is_err());assert!(v.unlock("wrong".into()).is_err());
        v.unlock("phrase secrète très longue".into()).unwrap();assert_eq!(v.reveal("1").unwrap(),"secret-test-123");
        v.remove("1").unwrap();assert!(v.list().unwrap().is_empty());v.lock();
        let mut env:Envelope=serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();let mut ct=STANDARD.decode(&env.ciphertext).unwrap();ct[0]^=1;env.ciphertext=STANDARD.encode(ct);fs::write(&path,serde_json::to_vec(&env).unwrap()).unwrap();
        assert!(v.unlock("phrase secrète très longue".into()).is_err());fs::remove_dir_all(folder).unwrap();
    }
}
