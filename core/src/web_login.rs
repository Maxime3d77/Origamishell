//! Saved web credential binding and the native, top-level login script.
//! No secret in profile JSON, command responses, events or remote IPC.
use crate::{Host,Result,web_target};
use zeroize::Zeroizing;

pub fn valid_username(username:&str)->bool{
    !username.trim().is_empty()&&username.len()<=200&&!username.chars().any(|c|c.is_control())
}

pub fn same_binding(opened:&Host,saved:&Host)->bool{
    opened.id==saved.id&&opened.protocol=="web"&&saved.protocol=="web"&&
    !opened.credential_id.is_empty()&&opened.credential_id==saved.credential_id&&
    opened.username==saved.username&&opened.web_auto_login==saved.web_auto_login&&
    opened.web_certificate_sha256==saved.web_certificate_sha256&&
    matches!((web_target::target(opened),web_target::target(saved)),(Ok(a),Ok(b)) if a==b)
}

/// The script itself is included at compile time. The only dynamic values
/// are JSON string literals; neither selectors nor code come from the site.
pub fn login_script(host:&Host,password:&str,submit:bool)->Result<Zeroizing<String>>{
    let url=web_target::target(host)?;
    if host.credential_id.is_empty()||!valid_username(&host.username)||password.is_empty()||
        password.len()>16384||password.chars().any(|c|c.is_control())||
        (submit&&!host.web_auto_login){return Err("Association HTTPS au coffre invalide.".into())}
    let args=Zeroizing::new(serde_json::to_string(&(url.origin().ascii_serialization(),host.username.as_str(),password,submit)).map_err(|_|"Préparation du formulaire HTTPS impossible.")?);
    Ok(Zeroizing::new(format!("({})(...{})",include_str!("web_login.js"),&*args)))
}

#[cfg(test)]
mod tests{
    use super::*;
    fn profile()->Host{
        serde_json::from_value(serde_json::json!({"id":"h","name":"iLO","address":"ilo.example.test","port":443,"protocol":"web","username":"admin","credential_id":"vault-id","web_auto_login":true})).unwrap()
    }
    #[test]fn bindings_reject_changed_destination_and_secret(){
        let a=profile();assert!(a.validate().is_ok());assert!(same_binding(&a,&a));
        let mut b=a.clone();b.web_embedded=true;assert!(same_binding(&a,&b));
        for change in 0..7{
            let mut b=a.clone();
            match change{0=>b.address="other.example.test".into(),1=>b.port=8443,2=>b.web_path="/other".into(),3=>b.username="other".into(),4=>b.credential_id="other".into(),5=>b.web_certificate_sha256="a".repeat(64),_=>b.web_auto_login=false}
            assert!(!same_binding(&a,&b));
        }
    }
    #[test]fn script_escapes_values_and_requires_explicit_auto_submit(){
        let mut h=profile();
        let password="quote\"\\'();";
        let script=login_script(&h,password,true).unwrap();
        assert!(script.contains(&serde_json::to_string(password).unwrap()));
        h.web_auto_login=false;assert!(login_script(&h,password,true).is_err());assert!(login_script(&h,password,false).is_ok());
        h.credential_id.clear();assert!(h.validate().is_err());assert!(login_script(&h,password,false).is_err());
    }
}
