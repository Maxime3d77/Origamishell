//! Windows OpenSSH authentication is interactive in the initial Windows release.
//! Never send a password automatically into a PTY prompt or store a clear key.
use crate::{Host,Result};
use portable_pty::CommandBuilder;
use zeroize::Zeroizing;
pub enum Credential { Password(Zeroizing<String>), Key(Zeroizing<String>), ProtectedKey(Zeroizing<String>,Zeroizing<String>) }
pub(crate) struct PreparedAuth;
impl PreparedAuth{
    pub(crate) fn prepare(_host:&Host,_credential:Credential)->Result<Self>{Err("Windows : authentification SSH manuelle. Sélectionnez une clé locale ou saisissez le mot de passe dans le terminal.".into())}
    pub(crate) fn configure(&self,_cmd:&mut CommandBuilder){}
}
pub fn askpass_exit_code()->Option<i32>{None}
