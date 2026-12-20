//! Native RDP windows with FreeRDP. Passwords travel only through a private pipe.
use crate::{Host, Result};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, io::{Read, Write}, path::Path, process::{Child, Command, Stdio}, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}}, thread, time::Duration};
use zeroize::Zeroizing;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct RdpOptions {
    pub domain: String,
    pub width: u16,
    pub height: u16,
    pub dynamic_resolution: bool,
    pub smart_sizing: bool,
    pub share_folder: String,
    pub clipboard: bool,
    pub fullscreen: bool,
    pub multimon: bool,
    pub audio: bool,
    pub auto_reconnect: bool,
    pub certificate: String,
    pub security: String,
    pub resolution_mode: String,
    pub color_depth: u8,
    pub network: String,
    pub keyboard: String,
    pub monitors: String,
    pub microphone: bool,
    pub compression: bool,
    pub wallpaper: bool,
    pub admin_session: bool,
    pub notes: String,
    pub view_mode: String,
}
impl Default for RdpOptions {
    fn default() -> Self {
        Self { domain: String::new(), width: 1280, height: 800, dynamic_resolution: true, smart_sizing: false, share_folder: String::new(),
            clipboard: true, fullscreen: false, multimon: false, audio: false,
            auto_reconnect: true, certificate: "strict".into(), security: "nla".into(),
            resolution_mode: "custom".into(), color_depth: 0, network: "auto".into(),
            keyboard: "auto".into(), monitors: String::new(), microphone: false,
            compression: true, wallpaper: false, admin_session: false, notes: String::new(), view_mode: "separate".into() }
    }
}
impl RdpOptions {
    pub fn validate(&self) -> Result<()> {
        if !matches!(self.view_mode.as_str(),"separate"|"embedded") {return Err("Mode d’affichage RDP invalide".into());}
        if self.domain.len() > 255 || self.domain.chars().any(|c| c.is_control() || c.is_whitespace() || c == '/' || c == '\\') {
            return Err("Domaine RDP invalide".into());
        }
        if !(640..=8192).contains(&self.width) || !(480..=8192).contains(&self.height) {
            return Err("Résolution RDP invalide (640×480 à 8192×8192)".into());
        }
        if !matches!(self.certificate.as_str(), "strict" | "tofu" | "ignore") || !matches!(self.security.as_str(), "nla" | "tls" | "auto") {
            return Err("Politique de sécurité RDP invalide".into());
        }
        if !self.share_folder.is_empty() && (!Path::new(&self.share_folder).is_absolute() || self.share_folder.len() > 4096 || self.share_folder.chars().any(|c| c.is_control() || c == ',')) {
            return Err("Dossier RDP partagé invalide (chemin absolu, sans virgule)".into());
        }
        if !matches!(self.resolution_mode.as_str(), "custom" | "window" | "screen") ||
            !matches!(self.color_depth, 0 | 16 | 24 | 32) ||
            !matches!(self.network.as_str(), "auto" | "lan" | "wan" | "broadband" | "broadband-low" | "broadband-high" | "modem") ||
            !matches!(self.keyboard.as_str(), "auto" | "fr" | "us" | "gb" | "de" | "be" | "ch" | "es" | "it") ||
            self.notes.len() > 4096 {
            return Err("Options avancées RDP invalides".into());
        }
        if !self.monitors.is_empty() && (self.monitors.len() > 128 ||
            !self.monitors.split(',').all(|id| id.parse::<u8>().is_ok_and(|n| n <= 63))) {
            return Err("Liste de moniteurs invalide (exemple : 0,1)".into());
        }
        Ok(())
    }
}
pub fn manual_password(password: String) -> Zeroizing<String> { Zeroizing::new(password) }
pub fn engine() -> Option<&'static str> {
    ["/usr/bin/xfreerdp3", "/usr/bin/xfreerdp"].into_iter().find(|p| Path::new(p).is_file())
}
fn command_for(binary: &str) -> Command {
    let mut command = Command::new(binary);
    if std::env::var_os("APPIMAGE").is_some() {
        for name in ["APPIMAGE","APPDIR","OWD","ARGV0","LD_LIBRARY_PATH","LD_PRELOAD"] { command.env_remove(name); }
    }
    command
}
fn major_version(binary: &str) -> u8 {
    if binary.ends_with("xfreerdp3") { return 3; }
    command_for(binary).arg("/version").stdin(Stdio::null()).output().ok()
        .and_then(|o| {
            let text = format!("{} {}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
            text.split_whitespace().find_map(|s| s.split_once('.').and_then(|(v,_)| v.parse::<u8>().ok()).filter(|v| matches!(v,2|3)))
        }).unwrap_or(2)
}
pub fn engine_info() -> Option<String> { engine().map(|binary| format!("FreeRDP {} · {}", major_version(binary), binary)) }
pub fn arguments(host: &Host) -> Result<Vec<String>> { arguments_for(host, 2) }
fn arguments_for(host: &Host, major: u8) -> Result<Vec<String>> {
    host.validate()?;
    if host.protocol != "rdp" { return Err("Profil RDP requis".into()); }
    let opts = &host.rdp;
    let address = if host.address.contains(':') { format!("[{}]", host.address) } else { host.address.clone() };
    let mut args = vec![format!("/v:{}:{}", address, host.port), format!("/u:{}", host.username),
        format!("/size:{}x{}", opts.width, opts.height),
        "/from-stdin:force".into(),
        format!("/cert:{}", match opts.certificate.as_str() { "tofu" => "tofu", "ignore" => "ignore", _ => "deny" }),
        if opts.clipboard { "+clipboard" } else { "-clipboard" }.into(),
        format!("/t:OrigamiShell — {}", host.name.chars().filter(|c| !c.is_control()).collect::<String>())];
    args.push(format!("/wm-class:{}", crate::rdp_branding::DEFAULT_CLASS));
    if opts.security == "auto" { args.push(if major >= 3 { "/sec:rdp:off" } else { "-sec-rdp" }.into()); }
    else { args.push(format!("/sec:{}", opts.security)); }
    args.push(format!("/network:{}", opts.network));
    if opts.color_depth != 0 { args.push(format!("/bpp:{}", opts.color_depth)); }
    if let Some(layout) = match opts.keyboard.as_str() {
        "fr" => Some("0x0000040c"), "us" => Some("0x00000409"), "gb" => Some("0x00000809"),
        "de" => Some("0x00000407"), "be" => Some("0x0000080c"), "ch" => Some("0x0000100c"),
        "es" => Some("0x0000040a"), "it" => Some("0x00000410"), _ => None,
    } { args.push(format!("/kbd:{}{}", if major >= 3 { "layout:" } else { "" }, layout)); }
    if !opts.compression { args.push("-compression".into()); }
    args.push(if opts.wallpaper { "+wallpaper" } else { "-wallpaper" }.into());
    if opts.admin_session { args.push("/admin".into()); }
    if opts.microphone { args.push("/microphone".into()); }
    if !opts.monitors.is_empty() && (opts.fullscreen || opts.multimon) {
        args.push(format!("/monitors:{}", opts.monitors));
    }
    if !opts.domain.is_empty() { args.push(format!("/d:{}", opts.domain)); }
    if opts.multimon { args.extend(["/multimon".into(), "/f".into()]); }
    else {
        if opts.fullscreen { args.push("/f".into()); }
        if opts.dynamic_resolution { args.push("/dynamic-resolution".into()); }
        else if opts.smart_sizing { args.push("/smart-sizing".into()); }
    }
    if !opts.share_folder.is_empty() {
        if !Path::new(&opts.share_folder).is_dir() { return Err("Dossier RDP partagé introuvable".into()); }
        args.push(format!("/drive:OrigamiShell,{}", opts.share_folder));
    }
    if opts.audio { args.push("/sound".into()); }
    if opts.auto_reconnect { args.extend(["+auto-reconnect".into(), "/auto-reconnect-max-retries:3".into()]); }
    else { args.push("-auto-reconnect".into()); }
    Ok(args)
}
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum RdpEvent { Exit { code: Option<i32>, diagnostic: Option<String> } }

// Never forward arbitrary FreeRDP output: it may contain local paths, account data or remote text.
fn diagnose(text: &str) -> Option<(u8, &'static str)> {
    let t = text.to_ascii_lowercase();
    let has = |s: &str| t.contains(s);
    if has("cert") && (has("verification failure") || has("certificate verification failed") || has("certificate mismatch") || has("certificate name mismatch") || has("certificate not trusted") || has("certificate could not be verified")) {
        Some((7, "Certificat du serveur non validé. Vérifiez le nom DNS et la chaîne de confiance ; n’acceptez pas un certificat inconnu."))
    } else if has("errconnect_account_locked_out") {
        Some((10, "Le compte est verrouillé. Vérifiez Active Directory avant toute nouvelle tentative."))
    } else if has("errconnect_password_expired") || has("errconnect_password_must_change") {
        Some((10, "Le mot de passe doit être changé ou a expiré."))
    } else if has("errconnect_logon_failure") || has("errconnect_authentication_failed") || has("errconnect_connect_wrong_password") || has("status_logon_failure") {
        Some((9, "Authentification refusée. Vérifiez utilisateur, domaine et compte du coffre ; le bouton Mot de passe manuel permet de tester une autre saisie."))
    } else if has("errconnect_security_nego_connect_failed") || has("protocol security negotiation failure") || has("hybrid_required_by_server") {
        Some((8, "Négociation RDP refusée. Pour Windows/Active Directory, essayez NLA ; vérifiez le port RDP et la politique du serveur."))
    } else if has("errconnect_tls_connect_failed") {
        Some((7, "Échec de la négociation TLS. Vérifiez NLA/TLS, certificat et politique du serveur."))
    } else if has("failed to open display") || has("failed to open x display") || has("failed to open x11 display") {
        Some((8, "Affichage X11 inaccessible. Sur Wayland, vérifiez que XWayland est disponible."))
    } else if has("unknown option") || has("unexpected keyword") || has("invalid option") || has("failed at index") {
        Some((7, "Option FreeRDP non reconnue. Vérifiez la version du moteur FreeRDP."))
    } else if has("errconnect_dns") || has("name or service not known") {
        Some((7, "Impossible de résoudre le nom DNS du serveur."))
    } else if has("connection refused") || has("errconnect_connect_transport_failed") || has("errconnect_connect_failed") || has("connection timed out") {
        Some((4, "Connexion réseau impossible ou interrompue. Vérifiez IP, port, VPN et pare-feu."))
    } else { None }
}
fn read_diagnostics(mut input: impl Read, diagnostic: Arc<Mutex<Option<(u8, &'static str)>>>) {
    let mut buf = [0u8; 4096];
    let mut tail = Vec::new();
    while let Ok(n) = input.read(&mut buf) {
        if n == 0 { break; }
        tail.extend_from_slice(&buf[..n]);
        if let Some(found) = diagnose(&String::from_utf8_lossy(&tail)) {
            if let Ok(mut d) = diagnostic.lock() {
                if d.as_ref().is_none_or(|old| found.0 >= old.0) { *d = Some(found); }
            }
        }
        if tail.len() > 512 { tail.drain(..tail.len()-512); }
    }
}

type ChildHandle = Arc<Mutex<Child>>;
#[derive(Clone, Default)]
pub struct RdpSessions { children: Arc<Mutex<HashMap<String, ChildHandle>>>, embedded: Arc<Mutex<HashMap<String,crate::rdp_embed::Embedded>>> }
impl RdpSessions {
    pub fn open(&self, id: String, mut host: Host, password: Zeroizing<String>, viewport: Option<crate::rdp_embed::Viewport>, output: impl Fn(RdpEvent) + Send + 'static) -> Result<()> {
        if id.is_empty() || id.len() > 100 { return Err("Identifiant de session invalide".into()); }
        if password.is_empty() || password.len() > 500 || password.chars().any(|c| matches!(c, '\r' | '\n' | '\0')) {
            return Err("Mot de passe RDP vide ou non compatible avec la saisie sécurisée FreeRDP".into());
        }
        let binary = engine().ok_or("FreeRDP introuvable. Installez freerdp3-x11 (ou freerdp2-x11), ou freerdp sur Arch Linux.")?;
        let embedded=if host.rdp.view_mode=="embedded"{
            let rect=viewport.ok_or("Zone RDP intégrée manquante")?;
            host.rdp.fullscreen=false;host.rdp.multimon=false;host.rdp.monitors.clear();
            host.rdp.width=rect.width.clamp(640,8192);host.rdp.height=rect.height.clamp(480,8192);
            Some(crate::rdp_embed::Embedded::new(rect)?)
        }else{None};
        let mut args = arguments_for(&host, major_version(binary))?;
        if let Some(ref view)=embedded{args.push(format!("/parent-window:{}",view.id()));args.push("-decorations".into());}
        let class = crate::rdp_branding::application_class();
        if let Some(arg) = args.iter_mut().find(|arg| arg.starts_with("/wm-class:")) { *arg = format!("/wm-class:{class}"); }
        let mut map = self.children.lock().map_err(crate::err)?;
        if map.contains_key(&id) { return Err("Session RDP déjà ouverte".into()); }
        let mut command = command_for(binary);
        command.args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = command.spawn().map_err(crate::err)?;
        let written = child.stdin.take().ok_or("Canal privé RDP indisponible".to_string())
            .and_then(|mut pipe| pipe.write_all(password.as_bytes()).and_then(|_| pipe.write_all(b"\n")).map_err(crate::err));
        drop(password);
        if let Err(e) = written { let _ = child.kill(); let _ = child.wait(); return Err(e); }
        let diagnostic = Arc::new(Mutex::new(None));
        let stdout = child.stdout.take().map(|stream| { let d = diagnostic.clone(); thread::spawn(move || read_diagnostics(stream,d)) });
        let stderr = child.stderr.take().map(|stream| { let d = diagnostic.clone(); thread::spawn(move || read_diagnostics(stream,d)) });
        let branding_stop=Arc::new(AtomicBool::new(false));
        crate::rdp_branding::watch(child.id(),class,branding_stop.clone());
        let child = Arc::new(Mutex::new(child));
        if let Some(view)=embedded{self.embedded.lock().map_err(crate::err)?.insert(id.clone(),view);}
        map.insert(id.clone(), child.clone());
        drop(map);
        let sessions = self.clone();
        thread::spawn(move || {
            loop {
                let status = match child.lock() { Ok(mut c) => c.try_wait(), Err(_) => { branding_stop.store(true,Ordering::Release); break; } };
                match status {
                    Ok(None) => thread::sleep(Duration::from_millis(200)),
                    result => {
                        branding_stop.store(true,Ordering::Release);
                        if let Ok(mut map) = sessions.children.lock() {
                            if map.get(&id).is_some_and(|c| Arc::ptr_eq(c, &child)) { map.remove(&id); if let Ok(mut embeds)=sessions.embedded.lock(){embeds.remove(&id);} }
                        }
                        if let Some(reader) = stdout { let _ = reader.join(); }
                        if let Some(reader) = stderr { let _ = reader.join(); }
                        let detail = diagnostic.lock().ok().and_then(|d| d.map(|(_,text)| text.to_owned()));
                        output(RdpEvent::Exit { code: result.ok().flatten().and_then(|s| s.code()), diagnostic: detail });
                        break;
                    }
                }
            }
        });
        Ok(())
    }
    pub fn viewport(&self,id:&str,rect:crate::rdp_embed::Viewport)->Result<()>{
        let child=self.children.lock().map_err(crate::err)?.get(id).cloned();
        let pid=child.as_ref().and_then(|c|c.lock().ok().map(|c|c.id()));
        if let Some(view)=self.embedded.lock().map_err(crate::err)?.get_mut(id){view.update(rect,pid)?;}
        Ok(())
    }
    pub fn close(&self, id: &str) -> Result<()> {
        let child = self.children.lock().map_err(crate::err)?.remove(id);
        if let Some(child) = child {
            let mut child = child.lock().map_err(crate::err)?;
            if child.try_wait().map_err(crate::err)?.is_none() {
                child.kill().map_err(crate::err)?;
                child.wait().map_err(crate::err)?;
            }
        }
        self.embedded.lock().map_err(crate::err)?.remove(id);
        Ok(())
    }
    pub fn close_all(&self) {
        let ids = self.children.lock().map(|m| m.keys().cloned().collect::<Vec<_>>()).unwrap_or_default();
        for id in ids { let _ = self.close(&id); }
    }
    pub fn is_empty(&self) -> Result<bool> { Ok(self.children.lock().map_err(crate::err)?.is_empty()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn host() -> Host {
        serde_json::from_value(serde_json::json!({"id":"rdp","name":"Windows","address":"2001:db8::1","username":"alice@example.org","port":3389,"protocol":"rdp"})).unwrap()
    }
    #[test]
    fn safe_default_flags() {
        let args = arguments(&host()).unwrap();
        for flag in ["/v:[2001:db8::1]:3389", "/from-stdin:force", "/wm-class:origamishell", "/cert:deny", "/sec:nla", "+clipboard", "/dynamic-resolution", "+auto-reconnect"] {
            assert!(args.contains(&flag.to_string()), "missing {flag}");
        }
        assert!(!args.iter().any(|s| s.starts_with("/p:") || s == "/cert:ignore"));
    }
    #[test]
    fn ignore_certificate_only_if_explicit() {
        let mut h = host();
        for major in [2,3] {
            h.rdp.certificate = "ignore".into();
            let args = arguments_for(&h,major).unwrap();
            assert!(args.contains(&"/cert:ignore".into()));
            assert!(args.contains(&"/sec:nla".into()));
            assert!(!args.contains(&"/cert:deny".into()));
            h.rdp.certificate = "strict".into();
            assert!(!arguments_for(&h,major).unwrap().contains(&"/cert:ignore".into()));
        }
    }
    #[test]
    fn multimon_and_disabled_channels() {
        let mut h = host(); h.rdp.multimon = true; h.rdp.clipboard = false; h.rdp.auto_reconnect = false; h.rdp.security = "tls".into();
        let args = arguments(&h).unwrap();
        for flag in ["/f", "/multimon", "-clipboard", "-auto-reconnect", "/sec:tls"] {
            assert!(args.contains(&flag.to_string()));
        }
        assert!(!args.contains(&"/dynamic-resolution".to_string()));
        h.rdp.certificate = "not-a-policy".into();
        assert!(arguments(&h).is_err());
    }
    #[test]
    fn scaling_and_explicit_shared_folder() {
        let dir = tempfile::tempdir().unwrap();
        let mut h = host();
        h.rdp.dynamic_resolution = false;
        h.rdp.smart_sizing = true;
        h.rdp.share_folder = dir.path().to_string_lossy().into_owned();
        let args = arguments(&h).unwrap();
        assert!(args.contains(&"/smart-sizing".to_string()));
        assert!(args.contains(&format!("/drive:OrigamiShell,{}", h.rdp.share_folder)));
        assert!(!args.contains(&"/dynamic-resolution".to_string()));
        h.rdp.share_folder = "relative".into();
        assert!(arguments(&h).is_err());
    }
    #[test]
    fn advanced_profiles_and_diagnostics() {
        let mut h = host();
        h.rdp.keyboard = "fr".into(); h.rdp.network = "wan".into(); h.rdp.color_depth = 24;
        h.rdp.microphone = true; h.rdp.admin_session = true; h.rdp.multimon = true; h.rdp.monitors = "0,1".into();
        let a2 = arguments_for(&h, 2).unwrap(); let a3 = arguments_for(&h, 3).unwrap();
        assert!(a2.contains(&"/kbd:0x0000040c".into()));
        assert!(a3.contains(&"/kbd:layout:0x0000040c".into()));
        for flag in ["/network:wan","/bpp:24","/microphone","/admin","/monitors:0,1"] { assert!(a3.contains(&flag.to_owned())); }
        assert!(diagnose("ERRCONNECT_SECURITY_NEGO_CONNECT_FAILED").unwrap().1.contains("NLA"));
        assert!(diagnose("ERRCONNECT_LOGON_FAILURE secret-never-forwarded").unwrap().1.contains("Authentification"));
        assert!(diagnose("secret-never-forwarded").is_none());
        h.rdp.security="auto".into();
        assert!(arguments_for(&h,2).unwrap().contains(&"-sec-rdp".into()));
        assert!(arguments_for(&h,3).unwrap().contains(&"/sec:rdp:off".into()));
        h.rdp.monitors = "0,/cert:ignore".into(); assert!(arguments_for(&h,3).is_err());
    }
    #[test]
    fn legacy_defaults_to_ssh() {
        let h: Host = serde_json::from_value(serde_json::json!({"id":"s","name":"Linux","address":"host","username":"root","port":22})).unwrap();
        assert_eq!(h.protocol, "ssh");
        assert!(arguments(&h).is_err());
    }
}
