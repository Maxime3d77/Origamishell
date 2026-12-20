//! Use the current user's Windows Credential Manager, not a local cleartext file.
use crate::{err,Result};
use zeroize::Zeroizing;
fn entry(id:&str)->Result<keyring::Entry>{
    if id.len()!=64||!id.bytes().all(|b|b.is_ascii_hexdigit()){return Err("Identifiant du trousseau invalide".into())}
    keyring::Entry::new("OrigamiShell",id).map_err(err)
}
pub fn available()->bool{true}
pub fn store(id:&str,key:&[u8])->Result<()>{entry(id)?.set_secret(key).map_err(err)}
pub fn lookup(id:&str)->Result<Zeroizing<Vec<u8>>>{Ok(Zeroizing::new(entry(id)?.get_secret().map_err(err)?))}
pub fn clear(id:&str)->Result<()>{match entry(id)?.delete_credential(){Ok(())|Err(keyring::Error::NoEntry)=>Ok(()),Err(e)=>Err(err(e))}}
