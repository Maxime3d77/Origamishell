//! HTTPS-only administration targets. URL construction and navigation policy
//! are shared by the desktop webview and system-browser fallback.
use crate::{Host,Result};
use reqwest::Url;
use base64::{engine::general_purpose::STANDARD,Engine};
use sha2::{Digest,Sha256};

pub fn https_target(address:&str,port:u16,path:&str)->Result<Url>{
    if port==0||address.is_empty()||address.len()>253||address.starts_with('-')||
        !address.bytes().all(|c|c.is_ascii_alphanumeric()||b".-_:".contains(&c)){
        return Err("Adresse web invalide (DNS, IPv4 ou IPv6 attendu).".into())
    }
    let authority=if address.contains(':'){
        let ip=address.parse::<std::net::Ipv6Addr>().map_err(|_|"Adresse IPv6 invalide.")?;
        format!("[{ip}]")
    }else{address.to_owned()};
    let mut url=Url::parse(&format!("https://{authority}:{port}/")).map_err(|_|"Adresse HTTPS invalide.")?;
    // Never target Tauri's virtual application, IPC or asset origins.
    let domain=url.host_str().ok_or("Hôte web absent.")?.trim_end_matches('.').to_ascii_lowercase();
    if matches!(domain.as_str(),"tauri.localhost"|"ipc.localhost"|"asset.localhost"){
        return Err("Adresse interne OrigamiShell réservée.".into())
    }
    if path.len()>2048||(!path.is_empty()&&(!path.starts_with('/')||path.starts_with("//")))||
        path.chars().any(|c|c.is_control()||matches!(c,'\\'|'?'|'#')){
        return Err("Chemin web invalide : chemin absolu sans paramètres ni fragment.".into())
    }
    url.set_path(if path.is_empty(){"/"}else{path});
    Ok(url)
}
pub fn target(host:&Host)->Result<Url>{
    host.validate()?;
    if host.protocol!="web"{return Err("Profil d’administration web requis.".into())}
    if host.quantum_policy=="require"{return Err("L’échange post-quantique du navigateur ne peut pas être vérifié.".into())}
    https_target(&host.address,host.port,&host.web_path)
}
pub fn allows_navigation(initial:&Url,next:&Url)->bool{
    next.scheme()=="https"&&next.username().is_empty()&&next.password().is_none()&&initial.origin()==next.origin()
}
/// Canonical representation stored in the profile. Empty means strict TLS.
pub fn valid_certificate_sha256(pin:&str)->bool{
    pin.len()==64&&pin.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))
}

/// Hash only the leaf DER provided by the native TLS engine, never an
/// arbitrary response, a certificate chain, or user-supplied page content.
pub fn certificate_sha256_from_pem(pem:&str)->Option<String>{
    if pem.len()>262_144{return None}
    let body=pem.trim().strip_prefix("-----BEGIN CERTIFICATE-----")?
        .strip_suffix("-----END CERTIFICATE-----")?;
    let encoded:String=body.chars().filter(|c|!c.is_ascii_whitespace()).collect();
    let der=STANDARD.decode(encoded).ok()?;
    if der.is_empty(){return None}
    Some(format!("{:x}",Sha256::digest(der)))
}

/// Permit an exception for an invalid native certificate only after the
/// operator saved the exact fingerprint and the failing URI matches the
/// configured HTTPS origin. A valid PKI certificate needs no exception.
pub fn certificate_exception_matches(initial:&Url,request:&Url,pin:&str,observed:&str)->bool{
    allows_navigation(initial,request)&&valid_certificate_sha256(pin)&&pin==observed
}

/// Physical bounds relative to the main window client. Coordinates from the
/// trusted UI are clamped to the native client size; hidden/empty panes never
/// leave a live browser overlay on local controls.
#[derive(Clone,Copy,Debug,serde::Deserialize,PartialEq,Eq)]
pub struct Viewport{pub x:i32,pub y:i32,pub width:u32,pub height:u32,pub visible:bool}
impl Viewport{
    pub fn clipped(self,client_width:u32,client_height:u32)->Option<(i32,i32,u32,u32)>{
        if !self.visible||self.x<0||self.y<0||self.width<8||self.height<8||self.width>32768||self.height>32768{return None}
        let width=self.width.min(client_width.saturating_sub(self.x as u32));
        let height=self.height.min(client_height.saturating_sub(self.y as u32));
        (width>=8&&height>=8).then_some((self.x,self.y,width,height))
    }
}
// This handler gates custom commands independently of Tauri capabilities.
pub fn trusted_app_label(label:&str)->bool{
    label=="main"||label.starts_with("editor-")
}
pub fn window_label(run:&str)->Result<String>{
    if run.len()!=36||!run.bytes().all(|c|c.is_ascii_hexdigit()||c==b'-'){
        return Err("Identifiant de navigation invalide.".into())
    }
    Ok(format!("admin-web-{run}"))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn target_and_origin(){
        let u=https_target("2001:db8::1",8443,"/login").unwrap();
        assert_eq!(u.as_str(),"https://[2001:db8::1]:8443/login");
        assert_eq!(https_target("idrac.example.org",443,"").unwrap().as_str(),"https://idrac.example.org/");
        let good=Url::parse("https://[2001:db8::1]:8443/other?q=1").unwrap();
        assert!(allows_navigation(&u,&good));
        for next in ["http://[2001:db8::1]:8443/login","https://[2001:db8::1]/","https://example.org/","https://user:pass@[2001:db8::1]:8443/","file:///etc/passwd","tauri://localhost","https://tauri.localhost/"]{
            assert!(!allows_navigation(&u,&Url::parse(next).unwrap()),"{next}");
        }
    }
    #[test]fn rejects_ambiguous_targets(){
        for address in ["foo/bar","user@host","https://foo","foo:443","tauri.localhost.","ipc.localhost","asset.localhost"]{
            assert!(https_target(address,443,"").is_err(),"{address}");
        }
        for path in ["relative","//elsewhere","/path?token=x","/path#fragment","/path\\else"]{
            assert!(https_target("ilo.example.org",443,path).is_err(),"{path}");
        }
    }
    #[test]fn accepts_web_config_but_requires_bound_username_and_refuses_required_pq(){
        let mut h:Host=serde_json::from_value(serde_json::json!({"id":"web","name":"iLO","address":"ilo.example.org","username":"","port":443,"protocol":"web"})).unwrap();
        assert!(h.validate().is_ok());assert!(target(&h).is_ok());
        h.credential_id="secret".into();assert!(h.validate().is_err());h.credential_id.clear();
        h.username="admin".into();assert!(h.validate().is_err());h.username.clear();
        h.quantum_policy="require".into();assert!(h.validate().is_ok());assert!(target(&h).is_err());
    }
    #[test]fn native_viewport_clips_or_hides(){
        let rect=Viewport{x:100,y:80,width:900,height:600,visible:true};
        assert_eq!(rect.clipped(800,500),Some((100,80,700,420)));
        assert_eq!(Viewport{visible:false,..rect}.clipped(800,500),None);
        assert_eq!(Viewport{x:-1,..rect}.clipped(800,500),None);
        assert_eq!(Viewport{x:800,..rect}.clipped(800,500),None);
        assert_eq!(Viewport{width:7,..rect}.clipped(800,500),None);
        assert_eq!(Viewport{height:u32::MAX,..rect}.clipped(800,500),None);
    }
    #[test]fn embedded_is_opt_in_and_old_profiles_stay_separate(){
        let mut h:Host=serde_json::from_value(serde_json::json!({"id":"web","name":"iLO","address":"ilo.example.org","username":"","port":443,"protocol":"web"})).unwrap();
        assert!(!h.web_embedded);
        assert!(serde_json::to_value(&h).unwrap().get("web_embedded").is_none());
        h.web_embedded=true;assert!(h.validate().is_ok());
        let encoded=serde_json::to_value(&h).unwrap();assert_eq!(encoded["web_embedded"],true);
        h.protocol="ssh".into();h.username="root".into();assert!(h.validate().is_err());
    }
    #[test]fn certificate_exception_is_exact_and_origin_bound(){
        let origin=https_target("ilo.example.org",8443,"/login").unwrap();
        let same=Url::parse("https://ilo.example.org:8443/other").unwrap();
        let pem="-----BEGIN CERTIFICATE-----\nYWJj\n-----END CERTIFICATE-----";
        let hash=certificate_sha256_from_pem(pem).unwrap();
        assert_eq!(hash,"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert!(certificate_exception_matches(&origin,&same,&hash,&hash));
        assert!(!certificate_exception_matches(&origin,&same,"",&hash));
        assert!(!certificate_exception_matches(&origin,&same,&"0".repeat(64),&hash));
        for uri in ["http://ilo.example.org:8443/","https://ilo.example.org/","https://other.example.org:8443/","https://user@ilo.example.org:8443/"]{
            assert!(!certificate_exception_matches(&origin,&Url::parse(uri).unwrap(),&hash,&hash));
        }
        for invalid in ["", "not pem", "-----BEGIN CERTIFICATE-----\n???\n-----END CERTIFICATE-----"]{
            assert!(certificate_sha256_from_pem(invalid).is_none());
        }
        assert!(certificate_sha256_from_pem(&format!("{pem}\n{pem}")).is_none());
    }
    #[test]fn certificate_exception_defaults_to_strict_and_is_https_only(){
        let mut h:Host=serde_json::from_value(serde_json::json!({"id":"web","name":"iLO","address":"ilo.example.org","username":"","port":443,"protocol":"web"})).unwrap();
        assert!(h.web_certificate_sha256.is_empty());
        assert!(serde_json::to_value(&h).unwrap().get("web_certificate_sha256").is_none());
        h.web_certificate_sha256="a".repeat(64);assert!(h.validate().is_ok());
        h.web_certificate_sha256="A".repeat(64);assert!(h.validate().is_err());
        h.web_certificate_sha256="a".repeat(64);h.protocol="ssh".into();h.username="root".into();assert!(h.validate().is_err());
    }
    #[test]fn no_web_ipc(){
        assert!(!trusted_app_label("admin-web-123"));assert!(trusted_app_label("main"));assert!(trusted_app_label("editor-123"));
        assert!(window_label("d76f5522-3814-4d03-bc1a-5e846cad8b6a").unwrap().starts_with("admin-web-"));
        assert!(window_label("main").is_err());assert!(window_label("editor-123").is_err());
    }
}
