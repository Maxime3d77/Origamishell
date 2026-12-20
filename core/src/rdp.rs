//! Native RDP windows with FreeRDP. Passwords travel only through a private pipe.
use crate::{Host, Result};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, io::Write, path::Path, process::{Child, Command, Stdio}, sync::{Arc, Mutex}, thread, time::Duration};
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
}
impl Default for RdpOptions {
    fn default() -> Self {
        Self { domain: String::new(), width: 1280, height: 800, dynamic_resolution: true, smart_sizing: false, share_folder: String::new(),
            clipboard: true, fullscreen: false, multimon: false, audio: false,
            auto_reconnect: true, certificate: "strict".into(), security: "nla".into() }
    }
}
impl RdpOptions {
    pub fn validate(&self) -> Result<()> {
        if self.domain.len() > 255 || self.domain.chars().any(|c| c.is_control() || c.is_whitespace() || c == '/' || c == '\\') {
            return Err("Domaine RDP invalide".into());
        }
        if !(640..=8192).contains(&self.width) || !(480..=8192).contains(&self.height) {
            return Err("Résolution RDP invalide (640×480 à 8192×8192)".into());
        }
        if !matches!(self.certificate.as_str(), "strict" | "tofu") || !matches!(self.security.as_str(), "nla" | "tls") {
            return Err("Politique de sécurité RDP invalide".into());
        }
        if !self.share_folder.is_empty() && (!Path::new(&self.share_folder).is_absolute() || self.share_folder.len() > 4096 || self.share_folder.chars().any(|c| c.is_control() || c == ',')) {
            return Err("Dossier RDP partagé invalide (chemin absolu, sans virgule)".into());
        }
        Ok(())
    }
}
pub fn manual_password(password: String) -> Zeroizing<String> { Zeroizing::new(password) }
pub fn engine() -> Option<&'static str> {
    ["/usr/bin/xfreerdp3", "/usr/bin/xfreerdp"].into_iter().find(|p| Path::new(p).is_file())
}
pub fn arguments(host: &Host) -> Result<Vec<String>> {
    host.validate()?;
    if host.protocol != "rdp" { return Err("Profil RDP requis".into()); }
    let opts = &host.rdp;
    let address = if host.address.contains(':') { format!("[{}]", host.address) } else { host.address.clone() };
    let mut args = vec![format!("/v:{}:{}", address, host.port), format!("/u:{}", host.username),
        format!("/size:{}x{}", opts.width, opts.height),
        "/from-stdin:force".into(),
        format!("/cert:{}", if opts.certificate == "tofu" { "tofu" } else { "deny" }),
        format!("/sec:{}", opts.security),
        if opts.clipboard { "+clipboard" } else { "-clipboard" }.into(),
        format!("/t:OrigamiShell — {}", host.name.chars().filter(|c| !c.is_control()).collect::<String>())];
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
pub enum RdpEvent { Exit { code: Option<i32> } }

type ChildHandle = Arc<Mutex<Child>>;
#[derive(Clone, Default)]
pub struct RdpSessions { children: Arc<Mutex<HashMap<String, ChildHandle>>> }
impl RdpSessions {
    pub fn open(&self, id: String, host: Host, password: Zeroizing<String>, output: impl Fn(RdpEvent) + Send + 'static) -> Result<()> {
        if id.is_empty() || id.len() > 100 { return Err("Identifiant de session invalide".into()); }
        if password.is_empty() || password.len() > 500 || password.chars().any(|c| matches!(c, '\r' | '\n' | '\0')) {
            return Err("Mot de passe RDP vide ou non compatible avec la saisie sécurisée FreeRDP".into());
        }
        let args = arguments(&host)?;
        let binary = engine().ok_or("FreeRDP introuvable. Installez freerdp3-x11 (ou freerdp2-x11), ou freerdp sur Arch Linux.")?;
        let mut map = self.children.lock().map_err(crate::err)?;
        if map.contains_key(&id) { return Err("Session RDP déjà ouverte".into()); }
        let mut command = Command::new(binary);
        command.args(args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
        if std::env::var_os("APPIMAGE").is_some() {
            for name in ["APPIMAGE","APPDIR","OWD","ARGV0","LD_LIBRARY_PATH","LD_PRELOAD"] { command.env_remove(name); }
        }
        let mut child = command.spawn().map_err(crate::err)?;
        let written = child.stdin.take().ok_or("Canal privé RDP indisponible".to_string())
            .and_then(|mut pipe| pipe.write_all(password.as_bytes()).and_then(|_| pipe.write_all(b"\n")).map_err(crate::err));
        drop(password);
        if let Err(e) = written { let _ = child.kill(); let _ = child.wait(); return Err(e); }
        let child = Arc::new(Mutex::new(child));
        map.insert(id.clone(), child.clone());
        drop(map);
        let sessions = self.clone();
        thread::spawn(move || {
            loop {
                let status = match child.lock() { Ok(mut c) => c.try_wait(), Err(_) => break };
                match status {
                    Ok(None) => thread::sleep(Duration::from_millis(200)),
                    result => {
                        if let Ok(mut map) = sessions.children.lock() {
                            if map.get(&id).is_some_and(|c| Arc::ptr_eq(c, &child)) { map.remove(&id); }
                        }
                        output(RdpEvent::Exit { code: result.ok().flatten().and_then(|s| s.code()) });
                        break;
                    }
                }
            }
        });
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
        for flag in ["/v:[2001:db8::1]:3389", "/from-stdin:force", "/cert:deny", "/sec:nla", "+clipboard", "/dynamic-resolution", "+auto-reconnect"] {
            assert!(args.contains(&flag.to_string()), "missing {flag}");
        }
        assert!(!args.iter().any(|s| s.starts_with("/p:") || s == "/cert:ignore"));
    }
    #[test]
    fn multimon_and_disabled_channels() {
        let mut h = host(); h.rdp.multimon = true; h.rdp.clipboard = false; h.rdp.auto_reconnect = false; h.rdp.security = "tls".into();
        let args = arguments(&h).unwrap();
        for flag in ["/f", "/multimon", "-clipboard", "-auto-reconnect", "/sec:tls"] {
            assert!(args.contains(&flag.to_string()));
        }
        assert!(!args.contains(&"/dynamic-resolution".to_string()));
        h.rdp.certificate = "ignore".into();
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
    fn legacy_defaults_to_ssh() {
        let h: Host = serde_json::from_value(serde_json::json!({"id":"s","name":"Linux","address":"host","username":"root","port":22})).unwrap();
        assert_eq!(h.protocol, "ssh");
        assert!(arguments(&h).is_err());
    }
}
