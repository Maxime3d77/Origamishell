//! Policy for hybrid key establishment; this is not post-quantum authentication.
use crate::Result;
pub const HYBRID_KEX:&[&str]=&["mlkem768x25519-sha256","mlkem768nistp256-sha256","mlkem1024nistp384-sha384","sntrup761x25519-sha512","sntrup761x25519-sha512@openssh.com"];
pub fn valid_policy(policy:&str)->bool{matches!(policy,"prefer"|"require")}
pub fn is_hybrid(name:&str)->bool{HYBRID_KEX.contains(&name)}
fn option_for(policy:&str,supported:&str)->Result<Option<String>>{
    if !valid_policy(policy){return Err("Politique post-quantique invalide".into())}
    let names:Vec<_>=HYBRID_KEX.iter().filter(|n|supported.lines().any(|s|s.trim()==**n)).copied().collect();
    if names.is_empty(){return if policy=="require"{Err("Le client OpenSSH ne prend en charge aucun échange hybride post-quantique. Mettez-le à jour ou utilisez le moteur natif avec un compte du coffre.".into())}else{Ok(None)}}
    Ok(Some(format!("KexAlgorithms={}{}",if policy=="prefer"{"^"}else{""},names.join(","))))
}
pub(crate) fn openssh_option(policy:&str)->Result<Option<String>>{
    let mut cmd=std::process::Command::new(crate::platform::ssh_tool("ssh"));
    #[cfg(windows)] {use std::os::windows::process::CommandExt;cmd.creation_flags(0x08000000);}
    match cmd.args(["-Q","kex"]).output(){
        Ok(o) if o.status.success()=>option_for(policy,&String::from_utf8_lossy(&o.stdout)),
        _=>option_for(policy,"")
    }
}
pub fn require_rdp_supported(policy:&str)->Result<()>{
    if policy=="require"{return Err("RDP bloqué : le moteur RDP actuel ne permet pas de garantir un échange post-quantique. Choisissez Préférer pour autoriser le mode conventionnel.".into())}
    Ok(())
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn no_silent_fallback(){
        let supported="curve25519-sha256\nsntrup761x25519-sha512@openssh.com\nmlkem768x25519-sha256\n";
        assert_eq!(option_for("require",supported).unwrap().unwrap(),"KexAlgorithms=mlkem768x25519-sha256,sntrup761x25519-sha512@openssh.com");
        assert!(option_for("prefer",supported).unwrap().unwrap().starts_with("KexAlgorithms=^"));
        assert!(option_for("require","curve25519-sha256").is_err());
        assert_eq!(option_for("prefer","curve25519-sha256").unwrap(),None);
        assert!(require_rdp_supported("require").is_err());
    }
}
