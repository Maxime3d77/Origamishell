//! Native OpenSSH authentication without saving plaintext credentials or typing them into a PTY.
use crate::{err, Host, Result};
use portable_pty::CommandBuilder;
use std::{
    io::{BufRead, BufReader, Read, Write},
    os::unix::{fs::PermissionsExt, net::{UnixListener, UnixStream}},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{Arc, atomic::{AtomicBool, Ordering}},
    thread, time::{Duration, Instant},
};
use tempfile::TempDir;
use zeroize::Zeroizing;

pub enum Credential { Password(Zeroizing<String>), Key(Zeroizing<String>), ProtectedKey(Zeroizing<String>, Zeroizing<String>), #[cfg(test)] KeyboardInteractive }
fn decrypt_openssh_key(key: &str, phrase: &str) -> Result<Zeroizing<String>> {
    let parsed=ssh_key::PrivateKey::from_openssh(key).map_err(|_|"Format OpenSSH attendu pour une clé protégée ; utilisez le mode manuel pour un ancien format PEM.")?;
    if !parsed.is_encrypted() { return Ok(Zeroizing::new(key.to_owned())); }
    let clear=parsed.decrypt(phrase.as_bytes()).map_err(|_|"Phrase secrète SSH incorrecte ou format non pris en charge.")?;
    clear.to_openssh(ssh_key::LineEnding::LF).map_err(|_|"Impossible de charger la clé SSH déchiffrée".into())
}
const SOCKET_ENV: &str = "ORIGAMISHELL_ASKPASS_SOCKET";
const TOKEN_ENV: &str = "ORIGAMISHELL_ASKPASS_TOKEN";
const TIMEOUT: Duration = Duration::from_secs(90);

pub(crate) enum PreparedAuth {
    Password { socket: PathBuf, token: String, stop: Arc<AtomicBool>, executable: PathBuf },
    Key { socket: PathBuf, _dir: TempDir, agent: Child },
}
fn private_dir() -> Result<TempDir> {
    let dir = tempfile::Builder::new().prefix("origami-auth-").tempdir_in("/tmp").map_err(err)?;
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700)).map_err(err)?;
    Ok(dir)
}
fn line(reader: &mut impl BufRead, limit: u64) -> std::io::Result<String> {
    let mut value = String::new();
    reader.take(limit).read_line(&mut value)?;
    if !value.ends_with('\n') { return Err(std::io::ErrorKind::InvalidData.into()); }
    value.pop();
    Ok(value)
}
// Discover a first-use key without sending credentials. OpenSSH still verifies
// the approved key during the real handshake.
pub(crate) fn verify_first_use(host:&Host,approved:&str,interactive:bool)->Result<()> {
    let home=crate::platform::home().ok_or("Dossier personnel indisponible")?;
    let dir=home.join(".ssh");let known=dir.join("known_hosts");
    let name=if host.port==22{host.address.clone()}else{format!("[{}]:{}",host.address,host.port)};
    if known.exists(){
        let found=Command::new("/usr/bin/ssh-keygen").args(["-F",&name,"-f"]).arg(&known).output().map_err(err)?;
        if found.status.success(){return Ok(())}
        if found.status.code()!=Some(1)||!found.stderr.is_empty(){return Err("Lecture known_hosts impossible".into())}
    }
    // Existing system-wide trust is still handled by strict OpenSSH.
    if !interactive{return Ok(())}
    let scan=Command::new("/usr/bin/ssh-keyscan").args(["-T","5","-p",&host.port.to_string(),"-t","ed25519,ecdsa,rsa",&host.address]).output().map_err(err)?;
    let output=String::from_utf8(scan.stdout).map_err(err)?;
    let mut keys=Vec::new();
    for line in output.lines(){
        let fields=line.split_whitespace().collect::<Vec<_>>();
        if fields.len()!=3||fields[0]!=name{continue}
        let key=ssh_key::PublicKey::from_openssh(&format!("{} {}",fields[1],fields[2])).map_err(err)?;
        keys.push((key.fingerprint(ssh_key::HashAlg::Sha256).to_string(),line.to_owned()));
    }
    if keys.is_empty(){return Err("Aucune empreinte SSH récupérée".into())}
    let (fingerprint,line)=if approved.is_empty(){&keys[0]}else{keys.iter().find(|(fp,_)|fp==approved).ok_or("Empreinte SSH modifiée depuis la confirmation")?};
    if approved.is_empty(){return Err(format!("SSH_HOST_UNKNOWN:{fingerprint}"))}
    std::fs::create_dir_all(&dir).map_err(err)?;
    let mut file=std::fs::OpenOptions::new().create(true).append(true).open(&known).map_err(err)?;
    writeln!(file,"\n{line}").map_err(err)?;
    Ok(())
}
impl PreparedAuth {
    pub(crate) fn prepare(host: &Host, credential: Credential) -> Result<Self> {
        match credential {
            #[cfg(test)] Credential::KeyboardInteractive => Err("Le transport natif de test est requis.".into()),
            Credential::ProtectedKey(key, phrase) => {
                let clear=decrypt_openssh_key(&key,&phrase)?;
                Self::prepare(host,Credential::Key(clear))
            }
            Credential::Password(password) => {
                if password.is_empty() || password.chars().any(|c| c.is_control()) {
                    return Err("Mot de passe incompatible avec OpenSSH".into());
                }
                let executable = std::env::current_exe().map_err(err)?;
                let dir = private_dir()?;
                let socket = dir.path().join("askpass");
                let listener = UnixListener::bind(&socket).map_err(err)?;
                listener.set_nonblocking(true).map_err(err)?;
                let mut random = [0u8; 32];
                getrandom::getrandom(&mut random).map_err(err)?;
                let token: String = random.iter().map(|b| format!("{b:02x}")).collect();
                let expected_token = token.clone();
                let prompt = format!("{}@{}'s password:", host.username, host.address);
                let stop = Arc::new(AtomicBool::new(false));
                let cancel = stop.clone();
                thread::spawn(move || {
                    let _dir = dir;
                    let deadline = Instant::now() + TIMEOUT;
                    while !cancel.load(Ordering::Acquire) && Instant::now() < deadline {
                        match listener.accept() {
                            Ok((mut stream, _)) => {
                                let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
                                let _ = stream.set_write_timeout(Some(Duration::from_secs(1)));
                                let mut reader = BufReader::new(&stream);
                                let authorized = line(&mut reader, 128).ok().as_deref() == Some(expected_token.as_str())
                                    && line(&mut reader, 1024).ok().as_deref() == Some(prompt.as_str());
                                drop(reader);
                                if authorized && !cancel.load(Ordering::Acquire) {
                                    let _ = stream.write_all(password.as_bytes());
                                    let _ = stream.write_all(b"\n");
                                    break;
                                }
                            }
                            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => thread::sleep(Duration::from_millis(25)),
                            Err(_) => break,
                        }
                    }
                });
                Ok(Self::Password { socket, token, stop, executable })
            }
            Credential::Key(key) => {
                let dir = private_dir()?;
                let socket = dir.path().join("agent");
                let agent = Command::new("/usr/bin/ssh-agent")
                    .arg("-D").arg("-a").arg(&socket)
                    .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(err)?;
                // Guard owns the child immediately, including all error paths.
                let prepared = Self::Key { socket: socket.clone(), _dir: dir, agent };
                let deadline = Instant::now() + Duration::from_secs(3);
                while !socket.exists() {
                    if Instant::now() >= deadline { return Err("Agent SSH privé indisponible".into()); }
                    thread::sleep(Duration::from_millis(25));
                }
                let mut add = Command::new("/usr/bin/ssh-add")
                    .args(["-t", "120", "-"]).env("SSH_AUTH_SOCK", &socket)
                    .env("SSH_ASKPASS_REQUIRE", "force").env("SSH_ASKPASS", "/bin/false")
                    .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(err)?;
                let input = (|| -> std::io::Result<()> {
                    let mut stdin = add.stdin.take().ok_or(std::io::ErrorKind::BrokenPipe)?;
                    stdin.write_all(key.as_bytes())?;
                    if !key.ends_with('\n') { stdin.write_all(b"\n")?; }
                    Ok(())
                })();
                if input.is_err() { let _ = add.kill(); let _ = add.wait(); return Err("Impossible de charger la clé SSH".into()); }
                let deadline = Instant::now() + Duration::from_secs(10);
                loop {
                    match add.try_wait() {
                        Ok(Some(status)) if status.success() => break,
                        Ok(Some(_)) => return Err("Clé SSH invalide ou protégée : renseignez sa phrase secrète dans le coffre, ou utilisez le mode manuel.".into()),
                        Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(25)),
                        _ => { let _ = add.kill(); let _ = add.wait(); return Err("Chargement de la clé SSH interrompu".into()); }
                    }
                }
                Ok(prepared)
            }
        }
    }
    pub(crate) fn configure(&self, cmd: &mut CommandBuilder) {
        // Do not inherit host/user overrides, alternative identities or local commands.
        cmd.arg("-F"); cmd.arg("/dev/null");
        let opts: &[&str] = match self {
            Self::Password { socket, token, executable, .. } => {
                cmd.env("SSH_ASKPASS", executable);
                cmd.env("SSH_ASKPASS_REQUIRE", "force");
                cmd.env(SOCKET_ENV, socket);
                cmd.env(TOKEN_ENV, token);
                &["StrictHostKeyChecking=yes", "PreferredAuthentications=password", "PasswordAuthentication=yes", "PubkeyAuthentication=no", "KbdInteractiveAuthentication=no", "NumberOfPasswordPrompts=1", "IdentityAgent=none"]
            }
            Self::Key { socket, .. } => {
                cmd.env("SSH_AUTH_SOCK", socket);
                cmd.arg("-o"); cmd.arg(format!("IdentityAgent={}", socket.display()));
                &["StrictHostKeyChecking=ask", "PreferredAuthentications=publickey", "PasswordAuthentication=no", "KbdInteractiveAuthentication=no", "IdentityFile=none", "IdentitiesOnly=no"]
            }
        };
        for opt in opts { cmd.arg("-o"); cmd.arg(opt); }
        cmd.arg("-o"); cmd.arg("ConnectTimeout=30");
        cmd.arg("-o"); cmd.arg("ForwardAgent=no");
    }
}
impl Drop for PreparedAuth {
    fn drop(&mut self) {
        match self {
            Self::Password { stop, .. } => stop.store(true, Ordering::Release),
            Self::Key { agent, .. } => { let _ = agent.kill(); let _ = agent.wait(); }
        }
    }
}
fn request_password(socket: &std::path::Path, token: &str, prompt: &str) -> Result<Zeroizing<Vec<u8>>> {
    if prompt.len() > 1024 || prompt.chars().any(|c| c.is_control()) || !prompt.ends_with("'s password:") {
        return Err("Invite non autorisée".into());
    }
    let mut stream = UnixStream::connect(socket).map_err(err)?;
    stream.set_read_timeout(Some(Duration::from_secs(3))).map_err(err)?;
    stream.set_write_timeout(Some(Duration::from_secs(3))).map_err(err)?;
    writeln!(stream, "{token}\n{prompt}").map_err(err)?;
    let mut output = Zeroizing::new(Vec::new());
    stream.take(1024 * 1024 + 2).read_to_end(&mut output).map_err(err)?;
    if output.len() <= 1 || output.last() != Some(&b'\n') { return Err("Secret indisponible".into()); }
    Ok(output)
}
/// Call before initializing the GUI: OpenSSH invokes this executable as its askpass helper.
pub fn askpass_exit_code() -> Option<i32> {
    let socket = std::env::var_os(SOCKET_ENV)?;
    let token = std::env::var(TOKEN_ENV).ok()?;
    let result = (|| -> Result<()> {
        if std::env::var("SSH_ASKPASS_PROMPT").ok().as_deref() == Some("confirm") {
            return Err("Confirmation non autorisée".into());
        }
        let mut args = std::env::args_os().skip(1);
        let prompt = args.next().and_then(|a| a.into_string().ok()).ok_or("Invite manquante")?;
        if args.next().is_some() { return Err("Invite invalide".into()); }
        let output = request_password(&PathBuf::from(socket), &token, prompt.trim())?;
        std::io::stdout().write_all(&output).map_err(err)?;
        Ok(())
    })();
    Some(if result.is_ok() { 0 } else { 1 })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn encrypted_openssh_key_roundtrip() {
        let dir=private_dir().unwrap();
        let file=dir.path().join("protected-key");
        assert!(Command::new("/usr/bin/ssh-keygen").args(["-q","-t","ed25519","-N","test phrase!", "-f"]).arg(&file).status().unwrap().success());
        let key=Zeroizing::new(std::fs::read_to_string(file).unwrap());
        assert!(decrypt_openssh_key(&key,"incorrect").is_err());
        let clear=decrypt_openssh_key(&key,"test phrase!").unwrap();
        let parsed=ssh_key::PrivateKey::from_openssh(clear.as_str()).unwrap();
        assert!(!parsed.is_encrypted());
    }
    #[test]
    fn isolated_key_agent_loads_and_cleans_up() {
        if std::env::var_os("ORIGAMISHELL_SKIP_SOCKET_TESTS").is_some() { return; }
        let dir = private_dir().unwrap();
        let file = dir.path().join("test-key");
        assert!(Command::new("/usr/bin/ssh-keygen").args(["-q", "-t", "ed25519", "-N", "", "-f"]).arg(&file).status().unwrap().success());
        let key = Zeroizing::new(std::fs::read_to_string(&file).unwrap());
        std::fs::remove_file(&file).unwrap();
        let host = Host { id: "demo".into(), name: "Demo".into(), address: "example.org".into(), username: "admin".into(), port: 22, group: String::new(), identity: String::new(), environment: String::new(), favorite: false, terminal_theme: String::new(), credential_id: "cred".into(), protocol: "ssh".into(), rdp: crate::rdp::RdpOptions::default(),vnc:crate::vnc::Options::default(),web_path:String::new(),web_embedded:false,web_certificate_sha256:String::new(),web_auto_login:false, icon: String::new(), tmux: false, quantum_policy:"prefer".into() };
        let auth = PreparedAuth::prepare(&host, Credential::Key(key)).unwrap();
        let PreparedAuth::Key { socket, .. } = &auth else { panic!() };
        let path = socket.clone();
        let output = Command::new("/usr/bin/ssh-add").arg("-l").env("SSH_AUTH_SOCK", socket).output().unwrap();
        assert!(output.status.success());
        drop(auth);
        assert!(!path.exists());
    }
    #[test]
    fn passwords_only_for_exact_prompt_and_once() {
        // Restricted development sandboxes may forbid Unix socket bind. CI executes this test.
        if std::env::var_os("ORIGAMISHELL_SKIP_SOCKET_TESTS").is_some() { return; }
        let host = Host { id: "demo".into(), name: "Demo".into(), address: "example.org".into(), username: "admin".into(), port: 22, group: String::new(), identity: String::new(), environment: String::new(), favorite: false, terminal_theme: String::new(), credential_id: "cred".into(), protocol: "ssh".into(), rdp: crate::rdp::RdpOptions::default(),vnc:crate::vnc::Options::default(),web_path:String::new(),web_embedded:false,web_certificate_sha256:String::new(),web_auto_login:false, icon: String::new(), tmux: false, quantum_policy:"prefer".into() };
        let auth = PreparedAuth::prepare(&host, Credential::Password(Zeroizing::new("test-password".into()))).unwrap();
        let PreparedAuth::Password { socket, token, .. } = &auth else { panic!() };
        assert!(request_password(socket, token, "other@example.org's password:").is_err());
        assert!(request_password(socket, "invalid", "admin@example.org's password:").is_err());
        assert_eq!(&*request_password(socket, token, "admin@example.org's password:").unwrap(), b"test-password\n");
        assert!(request_password(socket, token, "admin@example.org's password:").is_err());
    }
}
