//! Vault authentication uses the native encrypted SSH transport on Windows.
use crate::{Host,Result};
use portable_pty::CommandBuilder;
use zeroize::Zeroizing;
pub enum Credential { Password(Zeroizing<String>), Key(Zeroizing<String>), ProtectedKey(Zeroizing<String>,Zeroizing<String>), Agent, KeyboardInteractive }
pub(crate) struct PreparedAuth;
impl PreparedAuth{
    pub(crate) fn prepare(_host:&Host,_credential:Credential)->Result<Self>{Err("Le transport SSH natif est requis pour les comptes du coffre sous Windows.".into())}
    pub(crate) fn configure(&self,_cmd:&mut CommandBuilder){}
}
pub fn askpass_exit_code()->Option<i32>{None}
