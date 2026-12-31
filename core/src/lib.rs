#[cfg(unix)] use std::os::unix::fs::PermissionsExt;
use base64::{engine::general_purpose::STANDARD, Engine};
use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty, PtySize};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap, fs::{self, OpenOptions}, io::{Read, Write},
    path::Path,
    sync::{Arc, Mutex}, thread,
};

type Result<T> = std::result::Result<T, String>;
fn err(e: impl std::fmt::Display) -> String { e.to_string() }

fn is_false(value:&bool)->bool{!*value}
fn default_protocol() -> String { "ssh".into() }
fn default_quantum_policy()->String{"prefer".into()}
pub mod quantum;
pub mod web_target;
pub mod web_login;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Host {
    pub id: String,
    pub name: String,
    pub address: String,
    pub username: String,
    pub port: u16,
    #[serde(default)] pub group: String,
    #[serde(default)] pub identity: String,
    #[serde(default)] pub environment: String,
    #[serde(default)] pub favorite: bool,
    #[serde(default)] pub terminal_theme: String,
    #[serde(default)] pub credential_id: String,
    #[serde(default = "default_protocol")] pub protocol: String,
    #[serde(default)] pub rdp: rdp::RdpOptions,
    #[serde(default,skip_serializing_if="vnc::Options::is_default")] pub vnc: vnc::Options,
    #[serde(default,skip_serializing_if="String::is_empty")] pub web_path: String,
    #[serde(default,skip_serializing_if="is_false")] pub web_embedded: bool,
    #[serde(default,skip_serializing_if="String::is_empty")] pub web_certificate_sha256: String,
    #[serde(default,skip_serializing_if="is_false")] pub web_auto_login: bool,
    #[serde(default)] pub icon: String,
    #[serde(default)] pub tmux: bool,
    #[serde(default="default_quantum_policy")] pub quantum_policy:String,
}
impl Host {
    pub fn validate(&self) -> Result<()> {
        if self.id.is_empty() || self.id.len() > 100 || self.name.trim().is_empty() || self.name.len() > 200 { return Err("Nom ou identifiant invalide".into()); }
        if self.address.is_empty() || self.address.len() > 253 || self.address.starts_with('-') ||
            !self.address.bytes().all(|c| c.is_ascii_alphanumeric() || b".-_:".contains(&c)) {
            return Err("Hôte invalide (DNS, IPv4 ou IPv6 attendu)".into());
        }
        if !quantum::valid_policy(&self.quantum_policy){return Err("Politique post-quantique invalide".into())}
        if !matches!(self.protocol.as_str(), "ssh" | "rdp" | "vnc" | "web") { return Err("Protocole invalide".into()); }
        if self.protocol!="web" && self.web_embedded {return Err("Mode web intégré réservé aux profils HTTPS.".into())}
        if !self.web_certificate_sha256.is_empty() && (self.protocol!="web" || !web_target::valid_certificate_sha256(&self.web_certificate_sha256)) {
            return Err("Empreinte de certificat HTTPS invalide (SHA-256, 64 caractères hexadécimaux minuscules).".into())
        }
        if self.web_auto_login&&(self.protocol!="web"||self.credential_id.is_empty()){return Err("Connexion web automatique réservée à un profil HTTPS associé au coffre.".into())}
        if self.protocol=="web" {
            if !self.identity.is_empty()||self.tmux{return Err("Web : clé SSH et tmux non autorisés.".into())}
            if self.credential_id.is_empty(){
                if !self.username.is_empty(){return Err("Web : utilisateur enregistré uniquement avec un compte du coffre.".into())}
            }else if !web_login::valid_username(&self.username){return Err("Utilisateur HTTPS du coffre invalide.".into())}
            web_target::https_target(&self.address,self.port,&self.web_path)?;
        } else if self.protocol=="vnc" {
            if !self.username.is_empty()||!self.identity.is_empty()||!self.credential_id.is_empty()||self.tmux{return Err("VNC : authentification dans TigerVNC uniquement".into())}
        } else if self.protocol == "rdp" {
            if self.username.is_empty() || self.username.len() > 100 || self.username.starts_with('-') || self.username.chars().any(|c| c.is_control() || c == '/') || !self.identity.is_empty() {
                return Err("Utilisateur RDP ou authentification invalide".into());
            }
            self.rdp.validate()?;
        } else if self.username.is_empty() || self.username.len() > 100 || self.username.starts_with('-') ||
            !self.username.bytes().all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c)) {
            return Err("Utilisateur SSH invalide".into());
        }
        if self.port == 0 { return Err("Port invalide".into()); }
        if self.credential_id.len()>100 || self.credential_id.chars().any(|c| c.is_control()) || (!self.credential_id.is_empty() && !self.identity.is_empty()) { return Err("Association au coffre invalide".into()); }
        if self.identity.chars().any(|c| c.is_control()) { return Err("Chemin de clé invalide".into()); }
        // Cosmetic only; unknown identifiers fall back to the global theme.
        if self.terminal_theme.len()>64 || !self.terminal_theme.bytes().all(|c|c.is_ascii_alphanumeric()||b"_-".contains(&c)) { return Err("Thème du terminal invalide".into()); }
        if !matches!(self.icon.as_str(), ""|"debian"|"ubuntu"|"linux"|"windows"|"windows-server-2003"|"windows-server-2008"|"windows-server-2008-r2"|"windows-server-2012"|"windows-server-2012-r2"|"windows-server-2016"|"windows-server-2019"|"windows-server-2022"|"windows-server-2025"|"proxmox"|"truenas"|"docker"|"server"|"database"|"switch"|"router"|"firewall"|"access-point"|"storage"|"ups"|"hypervisor"|"archlinux"|"fedora"|"redhat"|"rockylinux"|"almalinux"|"opensuse"|"vmware"|"kubernetes"|"cisco"|"ubiquiti"|"mikrotik"|"fortinet"|"synology"|"dell"|"hp"|"lenovo"|"alpinelinux"|"linuxmint"|"freebsd"|"raspberrypi") { return Err("Icône invalide".into()); }
        if self.group.len() > 200 || self.environment.len() > 40 { return Err("Groupe ou environnement trop long".into()); }
        Ok(())
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Workspace { pub id: String, pub name: String, pub hosts: Vec<String> }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snippet { pub id: String, pub name: String, pub command: String }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CustomTheme { pub id: String, pub label: String, pub background: String, pub foreground: String, pub accent: String, pub ansi: [String;16] }
fn valid_color(c: &str) -> bool { c.len()==7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit()) }
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub hosts: Vec<Host>, pub workspaces: Vec<Workspace>, pub theme: String,
    pub font_size: u16, pub language: String,
    pub snippets: Vec<Snippet>, pub custom_themes: Vec<CustomTheme>, pub compact_mode: bool, pub sidebar_width: u16, pub split_ratio: u8,
    pub smart_colors: bool, pub auto_reconnect: bool, pub copy_selection: bool, pub crt_effects: bool,
    pub vault_idle_minutes: u16, pub cloud_url: String, pub cloud_username: String, pub cloud_mode: String, pub cloud_folder: String, pub cloud_login_url: String, pub cloud_auto_backup: bool, pub cloud_keep_versions: u16, pub cloud_quantum_required:bool, pub cloud_sync_minutes:u16,
}
impl Default for Config {
    fn default() -> Self {
        Self { snippets: vec![], custom_themes: vec![], compact_mode: false, sidebar_width: 260, split_ratio: 50, hosts: vec![], workspaces: vec![], theme: "midnight".into(), font_size: 14, language: "fr".into(), smart_colors: true, auto_reconnect: false, copy_selection: true, crt_effects: false, vault_idle_minutes: 30, cloud_url: String::new(), cloud_username: String::new(), cloud_mode: "nextcloud".into(), cloud_folder: String::new(), cloud_login_url: String::new(), cloud_auto_backup: false, cloud_keep_versions: 0, cloud_quantum_required:false, cloud_sync_minutes:0 }
    }
}
impl Config {
    pub fn validate(&self) -> Result<()> {
        if !matches!(self.cloud_sync_minutes,0|5|15|30|60) || !matches!(self.vault_idle_minutes,0|5|15|30|60) || self.cloud_url.len()>2048 || self.cloud_keep_versions>500 || self.cloud_login_url.len()>4096 || self.cloud_login_url.chars().any(|c|c.is_control()||matches!(c,'?'|'#')) || self.cloud_username.len()>200 || !matches!(self.cloud_mode.as_str(),"nextcloud"|"folder") || self.cloud_folder.len()>8192 || self.cloud_folder.chars().any(|c|c.is_control()) { return Err("Préférences du coffre ou du cloud invalides".into()); }
        if !(180..=520).contains(&self.sidebar_width) || !(20..=80).contains(&self.split_ratio) || self.snippets.len()>500 || self.custom_themes.len()>30 { return Err("Préférences d’interface invalides".into()); }
        let mut snippet_ids = std::collections::HashSet::new();
        for s in &self.snippets { if s.id.is_empty() || s.id.len()>100 || !snippet_ids.insert(&s.id) || s.name.trim().is_empty() || s.name.len()>200 || s.command.trim().is_empty() || s.command.len()>16384 || s.command.contains('\0') { return Err("Snippet invalide".into()); } }
        let mut theme_ids = std::collections::HashSet::new();
        for t in &self.custom_themes { if !t.id.starts_with("custom-") || t.id.len()>64 || !t.id.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'-') || !theme_ids.insert(&t.id) || t.label.trim().is_empty() || t.label.len()>100 || ![&t.background,&t.foreground,&t.accent].iter().all(|c|valid_color(c)) || !t.ansi.iter().all(|c|valid_color(c)) { return Err("Thème personnalisé invalide".into()); } }
        if self.hosts.len() > 10000 || self.workspaces.len() > 1000 { return Err("Configuration trop volumineuse".into()); }
        if !(10..=24).contains(&self.font_size) { return Err("Taille de police invalide".into()); }
        let mut ids = std::collections::HashSet::new();
        for host in &self.hosts { host.validate()?; if !ids.insert(&host.id) { return Err("Identifiant en double".into()); } }
        for ws in &self.workspaces {
            if ws.id.is_empty() || ws.name.trim().is_empty() || ws.hosts.len() > 1000 || ws.name.len() > 200 { return Err("Workspace invalide".into()); }
        }
        Ok(())
    }
}
pub fn load_config(path: &Path) -> Result<Config> {
    match fs::read(path) {
        Ok(bytes) => {
            if bytes.len() > 8 * 1024 * 1024 { return Err("Configuration trop volumineuse".into()); }
            let config: Config = serde_json::from_slice(&bytes).map_err(err)?;
            config.validate()?; Ok(config)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
        Err(e) => Err(err(e)),
    }
}
pub fn save_config(path: &Path, config: &Config) -> Result<()> {
    config.validate()?;
    let dir = path.parent().ok_or("Chemin invalide")?;
    fs::create_dir_all(dir).map_err(err)?;
    platform::private_dir(dir).map_err(err)?;
    let temp = dir.join(format!(".config-{}-{}.tmp", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(err)?.as_nanos()));
    let result = (|| {
        let mut file = platform::private_open(&temp).map_err(err)?;
        file.write_all(&serde_json::to_vec_pretty(config).map_err(err)?).map_err(err)?;
        file.sync_all().map_err(err)?;
        drop(file);
        fs::rename(&temp, path).map_err(err)?;
        platform::sync_dir(dir).map_err(err)?;
        Ok(())
    })();
    if result.is_err() { let _ = fs::remove_file(temp); }
    result
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode { Ssh, Sftp, Local }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SessionRequest { pub id: String, pub mode: Mode, pub host: Option<Host>, pub rows: u16, pub cols: u16, #[serde(default)] pub manual_auth: bool, #[serde(default)] pub trusted_fingerprint: String, #[serde(default)] pub allow_interactive:bool }
/// Ephemeral manual native SSH auth, transported only over the local IPC channel.
#[derive(Deserialize,zeroize::Zeroize,zeroize::ZeroizeOnDrop)]
pub struct ManualCredential { kind:String, #[serde(default)] value:String, #[serde(default)] key_path:String }
impl ManualCredential {
    #[cfg(windows)]
    pub fn into_credential(mut self,host:&Host)->Result<auth::Credential>{
        use zeroize::Zeroizing;
        host.validate()?;
        if self.value.len()>4096||self.value.contains('\0'){return Err("Identifiant SSH manuel invalide.".into())}
        match self.kind.as_str(){
            "password" if !self.value.is_empty() => Ok(auth::Credential::Password(Zeroizing::new(std::mem::take(&mut self.value)))),
            "agent" if self.value.is_empty()=>Ok(auth::Credential::Agent),
            "interactive" if self.value.is_empty()=>Ok(auth::Credential::KeyboardInteractive),
            "key"=>{
                let path=std::path::Path::new(if self.key_path.is_empty(){&host.identity}else{&self.key_path});
                platform::validate_local_path(path)?;
                let file=fs::File::open(path).map_err(|_|"Impossible d’ouvrir la clé SSH locale.")?;
                let meta=file.metadata().map_err(err)?;
                if !meta.is_file()||meta.len()>1024*1024{return Err("Clé SSH locale invalide.".into())}
                let mut key=Zeroizing::new(String::new());
                file.take(1024*1024+1).read_to_string(&mut key).map_err(|_|"Impossible de lire la clé SSH locale.")?;
                if key.is_empty()||key.len()>1024*1024{return Err("Clé SSH locale invalide.".into())}
                if self.value.is_empty(){Ok(auth::Credential::Key(key))}
                else{Ok(auth::Credential::ProtectedKey(key,Zeroizing::new(std::mem::take(&mut self.value))))}
            }
            _=>Err("Mode d’authentification manuelle SSH invalide.".into())
        }
    }
    #[cfg(not(windows))]
    pub fn into_credential(self,_host:&Host)->Result<auth::Credential>{Err("Le mode manuel natif est réservé à Windows.".into())}
}

/// Server-supplied challenge text is displayed as plain text, never terminal control data.
#[derive(Clone, Debug, Serialize)]
pub struct AuthPrompt { pub prompt:String, pub echo:bool }

/// A single response to a pending challenge. None cancels authentication.
#[derive(Deserialize,zeroize::Zeroize,zeroize::ZeroizeOnDrop)]
pub struct AuthReply { pub round:u32, pub challenge_id:String, pub answers:Option<Vec<String>> }

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum TerminalEvent {
    Security { algorithm:String, hybrid:bool },
    #[serde(rename="auth_challenge")]
    AuthChallenge { round:u32, challenge_id:String, name:String, instructions:String, prompts:Vec<AuthPrompt> },
    #[serde(rename="auth_notice")]
    AuthNotice { name:String, instructions:String },
    Data { base64: String }, Exit { code: Option<u32> }, Error { message: String }
}
fn dimensions(rows: u16, cols: u16) -> PtySize {
    PtySize { rows: rows.clamp(2, 500), cols: cols.clamp(2, 1000), pixel_width: 0, pixel_height: 0 }
}
fn tmux_command(id: &str) -> String {
    use sha2::{Digest,Sha256};
    let digest=format!("{:x}",Sha256::digest(id.as_bytes()));
    format!("if command -v tmux >/dev/null 2>&1; then exec tmux new-session -A -s origami-{}; else printf '%s\\n' '[OrigamiShell] tmux absent : session SSH classique.'; exec \"${{SHELL:-/bin/sh}}\" -l; fi",&digest[..16])
}
fn command(req: &SessionRequest, remote: Option<&remote::RemoteControl>, auth: Option<&auth::PreparedAuth>) -> Result<CommandBuilder> {
    let mut cmd = match req.mode {
        Mode::Local => {
            #[cfg(windows)] {CommandBuilder::new(platform::system32().join("WindowsPowerShell").join("v1.0").join("powershell.exe"))}
            #[cfg(not(windows))] {CommandBuilder::new_default_prog()}
        },
        Mode::Ssh | Mode::Sftp => {
            let host = req.host.as_ref().ok_or("Connexion manquante")?;
            host.validate()?;
            if host.protocol != "ssh" { return Err("Profil SSH requis".into()); }
            let ssh = matches!(req.mode, Mode::Ssh);
            let exe=platform::ssh_tool(if ssh {"ssh"}else{"sftp"});
            if !exe.is_file(){return Err("Client OpenSSH introuvable. Sous Windows, réinstallez OrigamiShell depuis le setup complet.".into())}
            let mut c = CommandBuilder::new(exe);
            if let Some(kex)=quantum::openssh_option(&host.quantum_policy)?{c.arg("-o");c.arg(kex);}
            if ssh {
                c.arg("-tt");
                #[cfg(unix)] if let Some(remote) = remote {
                    c.arg("-o"); c.arg("ControlMaster=yes");
                    c.arg("-o"); c.arg("ControlPersist=no");
                    c.arg("-S"); c.arg(remote.socket());
                }
            }
            c.arg(if ssh { "-p" } else { "-P" }); c.arg(host.port.to_string());
            if !ssh || cfg!(windows) { c.arg("-o"); c.arg("ControlMaster=no"); c.arg("-o"); c.arg("ControlPath=none"); }
            if let Some(auth) = auth { auth.configure(&mut c); } else { c.arg("-o"); c.arg("StrictHostKeyChecking=ask"); }
            for opt in ["ServerAliveInterval=20", "ServerAliveCountMax=3", "ForwardAgent=no", "ForwardX11=no"] {
                c.arg("-o"); c.arg(opt);
            }
            if !host.identity.is_empty() { c.arg("-i"); c.arg(&host.identity); }
            c.arg("--");
            if ssh {
                c.arg(format!("{}@{}", host.username, host.address));
                if host.tmux { c.arg(tmux_command(&host.id)); }
            }
            else {
                #[cfg(windows)] {c.arg("-S");c.arg(platform::ssh_tool("ssh"));}
                let address = if host.address.contains(':') { format!("[{}]", host.address) } else { host.address.clone() };
                c.arg(format!("{}@{}", host.username, address));
            }
            c
        }
    };
    cmd.env("TERM", "xterm-256color");
    if let Some(home) = platform::home() { cmd.cwd(home); }
    Ok(cmd)
}
struct Session {
    master: Mutex<Box<dyn MasterPty + Send>>,
    writer: Mutex<Box<dyn Write + Send>>,
    killer: Mutex<Box<dyn ChildKiller + Send + Sync>>,
    remote: Option<Arc<remote::RemoteControl>>,
    _auth: Option<auth::PreparedAuth>,
}
#[derive(Clone, Default)]
pub struct Sessions { inner: Arc<Mutex<HashMap<String, Arc<Session>>>>, #[cfg(any(windows,test))] native:native_ssh::NativeSessions }
impl Sessions {
    pub fn is_empty(&self)->Result<bool>{
        #[cfg(any(windows,test))] if !self.native.is_empty()?{return Ok(false)}
        Ok(self.inner.lock().map_err(err)?.is_empty())}
    pub fn open(&self, req: SessionRequest, sink: impl Fn(TerminalEvent) + Send + 'static) -> Result<()> {
        self.open_with_credential(req, None, sink)
    }
    pub fn open_with_credential(&self, req: SessionRequest, credential: Option<auth::Credential>, sink: impl Fn(TerminalEvent) + Send + 'static) -> Result<()> {
        #[cfg(any(windows,test))]
        if !matches!(req.mode,Mode::Local)&&(credential.is_some()||(!req.manual_auth&&req.host.as_ref().is_some_and(|h|!h.credential_id.is_empty()))){
            if self.inner.lock().map_err(err)?.contains_key(&req.id){return Err("Session déjà ouverte".into())}
            return self.native.open(req,credential.ok_or("Compte du coffre indisponible")?,sink);
        }
        #[cfg(any(windows,test))] if self.native.contains(&req.id)?{return Err("Session déjà ouverte".into())}
        let prepared = if matches!(req.mode, Mode::Local) { None } else {
            let host = req.host.as_ref().ok_or("Connexion manquante")?;
            host.validate()?;
            if !req.manual_auth && !host.credential_id.is_empty() {
                #[cfg(unix)] auth::verify_first_use(host,&req.trusted_fingerprint,req.allow_interactive)?;
                Some(auth::PreparedAuth::prepare(host, credential.ok_or("Compte du coffre indisponible")?)?)
            } else { None }
        };
        if req.id.is_empty() || req.id.len() > 100 { return Err("Session invalide".into()); }
        let mut sessions = self.inner.lock().map_err(err)?;
        if sessions.contains_key(&req.id) { return Err("Session déjà ouverte".into()); }
        let remote = if matches!(req.mode, Mode::Ssh) {
            Some(Arc::new(remote::RemoteControl::new(req.host.clone().ok_or("Connexion manquante")?)?))
        } else { None };
        let cmd = command(&req, remote.as_deref(), prepared.as_ref())?;
        let pair = native_pty_system().openpty(dimensions(req.rows, req.cols)).map_err(err)?;
        let mut reader = pair.master.try_clone_reader().map_err(err)?;
        let writer = pair.master.take_writer().map_err(err)?;
        let mut child = pair.slave.spawn_command(cmd).map_err(err)?;
        let killer = child.clone_killer();
        drop(pair.slave);
        sessions.insert(req.id.clone(), Arc::new(Session {
            master: Mutex::new(pair.master), writer: Mutex::new(writer), killer: Mutex::new(killer), remote, _auth: prepared,
        }));
        let weak = Arc::downgrade(&self.inner);
        let id = req.id;
        thread::spawn(move || {
            let mut buf = [0u8; 8192];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => sink(TerminalEvent::Data { base64: STANDARD.encode(&buf[..n]) }),
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(e) if e.raw_os_error() == Some(5) => break, // Linux PTY EIO on exit
                    Err(e) => { sink(TerminalEvent::Error { message: err(e) }); break; }
                }
            }
            let code = child.wait().ok().map(|s| s.exit_code());
            if let Some(inner) = weak.upgrade() { if let Ok(mut map) = inner.lock() { map.remove(&id); } }
            sink(TerminalEvent::Exit { code });
        });
        Ok(())
    }
    fn get(&self, id: &str) -> Result<Arc<Session>> {
        self.inner.lock().map_err(err)?.get(id).cloned().ok_or_else(|| "Session fermée".into())
    }
    pub fn remote(&self, id: &str) -> Result<Arc<remote::RemoteControl>> {
        #[cfg(any(windows,test))] if self.native.contains(id)?{return self.native.remote(id)}
        self.get(id)?.remote.clone().ok_or_else(|| "Ouvrez une session SSH et authentifiez-vous d'abord".into())
    }
    pub fn write(&self, id: &str, data: &str) -> Result<()> {
        if data.len() > 1024 * 1024 { return Err("Entrée trop volumineuse".into()); }
        #[cfg(any(windows,test))] if self.native.contains(id)?{return self.native.write(id,data)}
        let s = self.get(id)?;
        let mut writer = s.writer.lock().map_err(err)?;
        writer.write_all(data.as_bytes()).map_err(err)?;
        writer.flush().map_err(err)
    }
    pub fn resize(&self, id: &str, rows: u16, cols: u16) -> Result<()> {
        #[cfg(any(windows,test))] if self.native.contains(id)?{return self.native.resize(id,rows,cols)}
        let s = self.get(id)?;
        let result = s.master.lock().map_err(err)?.resize(dimensions(rows, cols)).map_err(err);
        result
    }
    pub fn auth_reply(&self,id:&str,reply:AuthReply)->Result<()> {
        #[cfg(any(windows,test))] {return self.native.auth_reply(id,reply)}
        #[cfg(not(any(windows,test)))] {let _=(id,reply);Err("Authentification interactive native indisponible sur cette plateforme.".into())}
    }
    pub fn close(&self, id: &str) -> Result<()> {
        #[cfg(any(windows,test))] if self.native.contains(id)?{return self.native.close(id)}
        let session = self.inner.lock().map_err(err)?.remove(id);
        if let Some(session) = session { let _ = session.killer.lock().map_err(err)?.kill(); }
        Ok(())
    }
    pub fn close_all(&self) {
        #[cfg(any(windows,test))] self.native.close_all();
        let ids = self.inner.lock().map(|m| m.keys().cloned().collect::<Vec<_>>()).unwrap_or_default();
        for id in ids { let _ = self.close(&id); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn host() -> Host {
        Host { id: "1".into(), name: "test".into(), address: "example.org".into(), username: "admin".into(), port: 22, group: "test".into(), identity: "".into(), environment: "".into(), favorite: false, terminal_theme: "".into(), credential_id: "".into(), protocol: "ssh".into(), rdp: rdp::RdpOptions::default(),vnc:crate::vnc::Options::default(),web_path:String::new(),web_embedded:false,web_certificate_sha256:String::new(),web_auto_login:false, icon: String::new(), tmux: false, quantum_policy:"prefer".into() }
    }
    #[test] fn tmux_name_is_stable_and_shell_safe() {
        let cmd=tmux_command("host'; rm -rf /");
        assert!(cmd.contains("tmux new-session -A -s origami-"));
        assert!(!cmd.contains("rm -rf"));
        assert_eq!(cmd,tmux_command("host'; rm -rf /"));
        assert_ne!(cmd,tmux_command("other"));
    }
    #[test] fn personalization_config_validates_and_roundtrips() {
        let mut c=Config::default();c.sidebar_width=320;c.split_ratio=35;c.compact_mode=true;
        c.snippets.push(Snippet{id:"one".into(),name:"Status".into(),command:"systemctl status nginx".into()});
        c.custom_themes.push(CustomTheme{id:"custom-test".into(),label:"Personal".into(),background:"#112233".into(),foreground:"#eeeeee".into(),accent:"#ffca78".into(),ansi:std::array::from_fn(|_|"#ffffff".into())});
        let mut h=host();h.tmux=true;h.icon="debian".into();c.hosts.push(h);
        assert!(c.validate().is_ok());
        let d:Config=serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
        assert_eq!(d.sidebar_width,320);assert!(d.hosts[0].tmux);assert_eq!(d.custom_themes[0].id,"custom-test");
        c.custom_themes[0].ansi[0]="url(evil)".into();assert!(c.validate().is_err());
    }
    #[test] fn validate_host() {
        let mut h = host(); assert!(h.validate().is_ok());
        h.address = "-oProxyCommand=bad".into(); assert!(h.validate().is_err());
        h.address = "::1".into(); assert!(h.validate().is_ok());
        h.username = "bad@user".into(); assert!(h.validate().is_err());
    }
    #[test] fn config_roundtrip_permissions() {
        let path = std::env::temp_dir().join(format!("origamishell-test-{}", std::process::id())).join("config.json");
        let mut config = Config::default(); let mut profile=host(); profile.terminal_theme="graphite".into(); profile.credential_id="test-id".into(); config.hosts.push(profile);
        save_config(&path, &config).unwrap();
        assert_eq!(load_config(&path).unwrap().hosts, config.hosts);
        #[cfg(unix)] assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
    #[cfg(unix)] #[test] fn terminal_local() {
        let sessions = Sessions::default();
        let (tx, rx) = std::sync::mpsc::channel();
        sessions.open(SessionRequest { id: "pty-test".into(), mode: Mode::Local, host:None, rows:24, cols:80, manual_auth:false, trusted_fingerprint:String::new(), allow_interactive:false }, move |e| { let _ = tx.send(e); }).unwrap();
        sessions.write("pty-test", "printf 'ORIGAMI_%s\\n' PTY_OK\nexit\n").unwrap();
        let mut output = Vec::new();
        loop {
            match rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap() {
                TerminalEvent::Data { base64 } => output.extend(STANDARD.decode(base64).unwrap()),
                TerminalEvent::Exit { code } => { assert_eq!(code, Some(0)); break; },
                TerminalEvent::Error { message } => panic!("{message}"),
                TerminalEvent::Security{..}=>{},
                TerminalEvent::AuthChallenge{..}|TerminalEvent::AuthNotice{..}=>panic!("Unexpected authentication request in a local terminal"),
            }
        }
        assert!(String::from_utf8_lossy(&output).contains("ORIGAMI_PTY_OK"));
    }
}

pub mod vault;

pub mod remote;

pub mod transfer;
pub mod scp;

#[cfg_attr(windows,path="desktop_windows.rs")]
pub mod desktop;
pub mod updates;

#[cfg_attr(windows,path="auth_windows.rs")]
pub mod auth;

pub mod cloud;
mod http;

#[cfg_attr(windows,path="keyring_windows.rs")]
pub mod keyring;
pub mod backup;
pub mod sync;
pub mod vnc;

#[cfg_attr(windows,path="rdp_windows.rs")]
pub mod rdp;

#[cfg(unix)] mod rdp_branding;
#[cfg_attr(windows,path="rdp_embed_windows.rs")]
pub mod rdp_embed;
mod rdp_options;
pub mod platform;

#[cfg(any(windows,test))]
mod native_ssh;

pub fn replace_openssh_host_key(host:&Host, fingerprint:&str)->Result<()> {
    use std::{io::Write,process::Command};
    host.validate()?;
    if host.protocol!="ssh" || !fingerprint.starts_with("SHA256:") || fingerprint.len()!=50 || !fingerprint[7..].bytes().all(|b|b.is_ascii_alphanumeric()||b==b'+'||b==b'/') {return Err("Empreinte SSH invalide".into());}
    let address=&host.address;
    if address.starts_with('-') || !address.bytes().all(|b|b.is_ascii_alphanumeric()||b".:-_%".contains(&b)){return Err("Adresse SSH invalide".into());}
    let home=platform::home().ok_or("Dossier personnel introuvable")?;
    let dir=home.join(".ssh");let known=dir.join("known_hosts");
    if !known.is_file() || std::fs::symlink_metadata(&known).map_err(err)?.file_type().is_symlink(){return Err("Fichier known_hosts standard introuvable ou lien symbolique".into());}
    let original=std::fs::read(&known).map_err(err)?;
    let scan=Command::new(platform::ssh_tool("ssh-keyscan")).args(["-T","5","-p",&host.port.to_string(),address]).output().map_err(err)?;
    let target=if host.port==22{address.clone()}else{format!("[{}]:{}",address,host.port)};
    let mut verified=None;
    for line in String::from_utf8_lossy(&scan.stdout).lines(){
        let fields:Vec<_>=line.split_whitespace().collect();
        if fields.len()!=3 || fields[0].starts_with('#'){continue;}
        let mut key=tempfile::NamedTempFile::new().map_err(err)?;
        writeln!(key,"{} {}",fields[1],fields[2]).map_err(err)?;
        let result=Command::new(platform::ssh_tool("ssh-keygen")).arg("-lf").arg(key.path()).output().map_err(err)?;
        if result.status.success() && String::from_utf8_lossy(&result.stdout).split_whitespace().nth(1)==Some(fingerprint){verified=Some(format!("{} {} {}\n",target,fields[1],fields[2]));break;}
    }
    let verified=verified.ok_or("La clé présentée ne correspond plus à l’empreinte approuvée. Aucune modification.")?;
    let mut stage=tempfile::NamedTempFile::new_in(&dir).map_err(err)?;
    stage.write_all(&original).map_err(err)?;stage.flush().map_err(err)?;
    let status=Command::new(platform::ssh_tool("ssh-keygen")).arg("-R").arg(&target).arg("-f").arg(stage.path()).output().map_err(err)?;
    if !status.status.success(){return Err("Impossible de retirer l’ancienne clé SSH".into());}
    let mut old=stage.path().as_os_str().to_os_string();old.push(".old");let _=std::fs::remove_file(old);
    let mut replacement=std::fs::read(stage.path()).map_err(err)?;
    if !replacement.is_empty()&&!replacement.ends_with(b"\n"){replacement.push(b'\n');}
    replacement.extend_from_slice(verified.as_bytes());
    let mut final_file=tempfile::NamedTempFile::new_in(&dir).map_err(err)?;
    final_file.write_all(&replacement).map_err(err)?;final_file.as_file().sync_all().map_err(err)?;
    if std::fs::read(&known).map_err(err)?!=original{return Err("known_hosts a changé pendant la vérification. Réessayez.".into());}
    final_file.persist(&known).map_err(err)?;
    Ok(())
}
