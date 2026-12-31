//! Native SSH transport for Windows vault accounts. The credential is used only
//! during the SSH authentication exchange. Additional channels share the
//! authenticated connection, not a stored plaintext credential.
use crate::{auth::Credential, AuthPrompt, AuthReply, Host, Result, SessionRequest, TerminalEvent, err};
use base64::{engine::general_purpose::STANDARD, Engine};
use russh::{client, Channel, ChannelMsg, Disconnect, keys::{HashAlg, PrivateKeyWithHashAlg, PublicKeyOrCertificate}};
use std::{collections::HashMap, io::Write, path::{Path,PathBuf}, sync::{Arc,Mutex,OnceLock}, time::Duration};
use tokio::{sync::{mpsc,oneshot,watch}, time::timeout};
use zeroize::Zeroizing;
#[path="sftp_console.rs"] mod sftp_console;

const CONNECT_TIMEOUT:Duration=Duration::from_secs(30);
const CHANNEL_TIMEOUT:Duration=Duration::from_secs(15);
const UNKNOWN:&str="SSH_HOST_UNKNOWN:";
const AUTH_ROUND_TIMEOUT:Duration=Duration::from_secs(120);
const AUTH_TOTAL_TIMEOUT:Duration=Duration::from_secs(300);
const MAX_AUTH_ROUNDS:u32=8;
const MAX_AUTH_PROMPTS:usize=16;
fn safe_auth_text(s:String)->String{
    s.chars().filter(|&c|(!c.is_control()||matches!(c,'\n'|'\t'))&&!matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')).collect()
}

struct ChallengeWait {
    round:u32, challenge_id:String, count:usize,
    tx:oneshot::Sender<Option<Zeroizing<Vec<String>>>>,
}
struct PendingAuth {
    cancelled:watch::Sender<bool>,
    waiting:Mutex<Option<ChallengeWait>>,
}
impl PendingAuth {
    fn new()->Self{
        Self{cancelled:watch::channel(false).0,waiting:Mutex::new(None)}
    }
    fn cancel(&self){self.cancelled.send_replace(true);}
    fn submit(&self,mut reply:AuthReply)->Result<()> {
        let mut slot=self.waiting.lock().map_err(err)?;
        if *self.cancelled.borrow(){return Err("Authentification SSH annulée.".into())}
        let current=slot.as_ref().ok_or("Aucune demande SSH en attente.")?;
        if current.round!=reply.round||current.challenge_id!=reply.challenge_id{return Err("Demande SSH expirée.".into())}
        if let Some(answers)=reply.answers.as_ref(){
            if answers.len()!=current.count || answers.iter().any(|a|a.len()>4096||a.contains('\0')){
                return Err("Réponses SSH invalides.".into())
            }
        }
        let current=slot.take().ok_or("Demande SSH expirée.")?;
        current.tx.send(reply.answers.take().map(Zeroizing::new)).map_err(|_|"Demande SSH expirée.".into())
    }
    async fn challenge(&self,round:u32,name:String,instructions:String,prompts:Vec<client::Prompt>,sink:&dyn Fn(TerminalEvent))->Result<Vec<String>>{
        if round==0||round>MAX_AUTH_ROUNDS||prompts.len()>MAX_AUTH_PROMPTS||name.len()>1024||instructions.len()>8192||
            prompts.iter().any(|p|p.prompt.len()>2048){return Err("Demande d’authentification SSH trop volumineuse.".into())}
        if *self.cancelled.borrow(){return Err("Authentification SSH annulée.".into())}
         let count=prompts.len();
        let empty:Vec<bool>=prompts.iter().map(|p|p.prompt.is_empty()).collect();
        let prompts=prompts.into_iter().map(|p|AuthPrompt{prompt:safe_auth_text(p.prompt),echo:p.echo}).collect();
        let mut random=[0u8;16];
        getrandom::getrandom(&mut random).map_err(err)?;
        let challenge_id:String=random.iter().map(|b|format!("{b:02x}")).collect();
        let (tx,rx)=oneshot::channel();
        {
            let mut slot=self.waiting.lock().map_err(err)?;
            if slot.is_some(){return Err("Demande SSH déjà en cours.".into())}
            *slot=Some(ChallengeWait{round,challenge_id:challenge_id.clone(),count,tx});
        }
        sink(TerminalEvent::AuthChallenge{round,challenge_id,name:safe_auth_text(name),instructions:safe_auth_text(instructions),prompts});
        let answer=timeout(AUTH_ROUND_TIMEOUT,rx).await;
        {
            let mut slot=self.waiting.lock().map_err(err)?;
            if slot.as_ref().is_some_and(|w|w.round==round){*slot=None;}
        }
        let mut answers=answer.map_err(|_|"Délai de réponse MFA dépassé.")?
            .map_err(|_|"Authentification SSH annulée.")?.ok_or("Authentification SSH annulée.")?;
        // RFC 4256: an empty prompt must receive an empty answer. Do not send arbitrary data.
        for (i,is_empty) in empty.into_iter().enumerate(){if is_empty{use zeroize::Zeroize;answers[i].zeroize();answers[i].clear();}}
        Ok(std::mem::take(&mut *answers))
    }
}
async fn interactive_auth(handle:&mut client::Handle<Handler>,user:&str,pending:&PendingAuth,sink:&dyn Fn(TerminalEvent))->Result<bool>{
    use client::KeyboardInteractiveAuthResponse as Response;
    let interaction=async{
        let mut round=0;
        let mut response=timeout(CONNECT_TIMEOUT,handle.authenticate_keyboard_interactive_start(user,None::<String>))
            .await.map_err(|_|"Délai d’authentification interactive SSH dépassé.")?.map_err(|_|"Authentification interactive SSH impossible.")?;
        loop{
            match response{
                Response::Success=>return Ok(true),
                Response::Failure{partial_success:true,..}=>return Err("Le serveur exige une autre méthode d’authentification. Utilisez OpenSSH avancé.".into()),
                Response::Failure{..}=>return Ok(false),
                Response::InfoRequest{name,instructions,prompts}=>{
                    round+=1;
                    // RFC 4256 allows informational messages with zero prompts (e.g. push MFA).
                    // Acknowledge immediately; never wait for a modal or send an extra secret.
                    let answers=if prompts.is_empty(){
                        if round>MAX_AUTH_ROUNDS||name.len()>1024||instructions.len()>8192{return Err("Demande d’authentification SSH trop volumineuse.".into())}
                        if !name.is_empty()||!instructions.is_empty(){
                            sink(TerminalEvent::AuthNotice{name:safe_auth_text(name),instructions:safe_auth_text(instructions)});
                        }
                        Vec::new()
                    }else{pending.challenge(round,name,instructions,prompts,sink).await?};
                    response=timeout(CONNECT_TIMEOUT,handle.authenticate_keyboard_interactive_respond(answers))
                        .await.map_err(|_|"Délai de réponse du serveur SSH dépassé.")?.map_err(|_|"Authentification interactive SSH impossible.")?;
                }
            }
        }
    };
    timeout(AUTH_TOTAL_TIMEOUT,interaction).await.map_err(|_|"Délai total d’authentification SSH dépassé.".to_string())?
}

static PIN_LOCK:Mutex<()>=Mutex::new(());
static RUNTIME:OnceLock<std::result::Result<tokio::runtime::Runtime,String>>=OnceLock::new();
fn runtime()->Result<&'static tokio::runtime::Runtime>{
    RUNTIME.get_or_init(||tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().map_err(err)).as_ref().map_err(Clone::clone)
}
fn pins(path:&Path)->Result<HashMap<String,String>>{
    match std::fs::metadata(path){
        Ok(m) if m.is_file()&&m.len()<=1024*1024=>serde_json::from_slice(&std::fs::read(path).map_err(err)?).map_err(|_|"Fichier d’empreintes SSH illisible".into()),
        Ok(_)=>Err("Fichier d’empreintes SSH invalide".into()),
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(HashMap::new()),
        Err(e)=>Err(err(e))
    }
}
fn check_pin(path:&Path,endpoint:&str,fingerprint:&str,approved:&str,save:bool)->Result<bool>{
    let _guard=PIN_LOCK.lock().map_err(err)?;
    let mut keys=pins(path)?;
    if let Some(expected)=keys.get(endpoint){
        if expected!=fingerprint{return Err(format!("Empreinte SSH MODIFIÉE pour {endpoint}. Attendue : {expected} ; reçue : {fingerprint}. Connexion bloquée. Vérifiez le serveur auprès de votre administrateur."))}
        return Ok(true)
    }
    if approved!=fingerprint{return Ok(false)}
    if save{
        let parent=path.parent().ok_or("Dossier d’empreintes requis")?;
        std::fs::create_dir_all(parent).map_err(err)?;
        keys.insert(endpoint.into(),fingerprint.into());
        let mut f=tempfile::NamedTempFile::new_in(parent).map_err(err)?;
        f.write_all(&serde_json::to_vec_pretty(&keys).map_err(err)?).map_err(err)?;
        f.as_file().sync_all().map_err(err)?;
        f.persist(path).map_err(err)?;
    }
    Ok(true)
}
struct Handler{
    endpoint:String,
    pin_path:PathBuf,
    approved:String,
    received:Arc<Mutex<Option<String>>>,
    refusal:Arc<Mutex<Option<String>>>,
    negotiated:Arc<Mutex<Option<String>>>,
}
impl client::Handler for Handler{
    type Error=russh::Error;
    async fn kex_done(&mut self,_secret:Option<&[u8]>,names:&russh::Names,_session:&mut client::Session)->std::result::Result<(),russh::Error>{
        if let Ok(mut n)=self.negotiated.lock(){*n=Some(names.kex.as_ref().to_owned());}Ok(())
    }
    async fn check_server_key(&mut self, server:&PublicKeyOrCertificate)->std::result::Result<bool,russh::Error>{
        // Only pin raw server keys, not unvalidated certificates.
        if server.certificate().is_some(){
            if let Ok(mut r)=self.refusal.lock(){*r=Some("Certificat SSH du serveur non pris en charge ; utilisez la connexion manuelle OpenSSH.".into());}
            return Ok(false)
        }
        let fingerprint=server.public_key().fingerprint(HashAlg::Sha256).to_string();
        if let Ok(mut r)=self.received.lock(){*r=Some(fingerprint.clone());}
        match check_pin(&self.pin_path,&self.endpoint,&fingerprint,&self.approved,false){
            Ok(true)=>Ok(true),
            Ok(false)=>{if let Ok(mut r)=self.refusal.lock(){*r=Some(format!("{UNKNOWN}{fingerprint}"));}Ok(false)},
            Err(e)=>{if let Ok(mut r)=self.refusal.lock(){*r=Some(e);}Ok(false)}
        }
    }
}

pub(crate) struct Connection{handle:client::Handle<Handler>,negotiated:Arc<Mutex<Option<String>>>}
pub(crate) type NativeChannel=Channel<client::Msg>;
impl Connection{
    #[cfg(test)]
    async fn connect(host:&Host,credential:Credential,approved:&str,pin_path:PathBuf)->Result<Arc<Self>>{
        Self::connect_with_challenges(host,credential,approved,pin_path,None).await
    }
    async fn connect_with_challenges(host:&Host,credential:Credential,approved:&str,pin_path:PathBuf,interactive:Option<(&PendingAuth,&dyn Fn(TerminalEvent))>)->Result<Arc<Self>>{
        let received=Arc::new(Mutex::new(None));
        let refusal=Arc::new(Mutex::new(None));
        let endpoint=format!("[{}]:{}",host.address.to_ascii_lowercase(),host.port);
        let negotiated=Arc::new(Mutex::new(None));
        let handler=Handler{endpoint:endpoint.clone(),pin_path:pin_path.clone(),approved:approved.into(),received:received.clone(),refusal:refusal.clone(),negotiated:negotiated.clone()};
        let preferred=if host.quantum_policy=="require"{russh::Preferred::POST_QUANTUM}else{russh::Preferred::DEFAULT};
        let cfg=client::Config{preferred,keepalive_interval:Some(Duration::from_secs(20)),keepalive_max:3,..Default::default()};
        let mut handle=match timeout(CONNECT_TIMEOUT,client::connect(Arc::new(cfg),(host.address.as_str(),host.port),handler)).await{
            Ok(Ok(h))=>h,
            Ok(Err(e))=>return Err(refusal.lock().map_err(err)?.clone().unwrap_or_else(||format!("Connexion SSH impossible : {e}"))),
            Err(_)=>return Err("Délai de connexion SSH dépassé".into())
        };
        if host.quantum_policy=="require"&&!negotiated.lock().map_err(err)?.as_deref().is_some_and(crate::quantum::is_hybrid){return Err("Échange hybride post-quantique non négocié. Connexion bloquée avant authentification.".into())}
        let fp=received.lock().map_err(err)?.clone().ok_or("Empreinte SSH indisponible")?;
        if !check_pin(&pin_path,&endpoint,&fp,approved,true)?{return Err("Empreinte SSH non approuvée".into())}
        // No secrets in command line, environment, temporary files or terminal input.
        let authentication:Result<bool>=async{
        let authenticated=if matches!(&credential,Credential::KeyboardInteractive){
            let (pending,sink)=interactive.ok_or("Authentification interactive SSH indisponible.")?;
            interactive_auth(&mut handle,&host.username,pending,sink).await?
        }else{
            let auth=timeout(CONNECT_TIMEOUT,async{
                match credential{
                    Credential::Password(password)=>{
                        handle.authenticate_password(host.username.clone(),password.to_string()).await.map_err(|_|"Authentification SSH par mot de passe impossible".to_string())
                    }
                    Credential::Key(key)=>key_auth(&mut handle,&host.username,&key,None).await,
                    Credential::ProtectedKey(key,phrase)=>key_auth(&mut handle,&host.username,&key,Some(&phrase)).await,
                    #[cfg(windows)] Credential::Agent=>agent_auth(&mut handle,&host.username).await,
                    Credential::KeyboardInteractive=>Err("Mode d’authentification SSH inattendu.".into()),
                }
            }).await.map_err(|_|"Délai d’authentification SSH dépassé")??;
            if auth.success(){true}
            else if matches!(&auth,client::AuthResult::Failure{partial_success:true,remaining_methods} if remaining_methods.contains(&russh::MethodKind::KeyboardInteractive)){
                let (pending,sink)=interactive.ok_or("Le serveur demande une authentification interactive supplémentaire.")?;
                interactive_auth(&mut handle,&host.username,pending,sink).await?
            }else{false}
        };
        Ok(authenticated)
        }.await;
        match authentication{
            Ok(true)=>Ok(Arc::new(Self{handle,negotiated})),
            Ok(false)=>{let _=timeout(Duration::from_secs(3),handle.disconnect(Disconnect::ByApplication,"Authentication refused","")).await;Err("Authentification SSH refusée : vérifiez les identifiants et les autorisations du serveur.".into())},
            Err(e)=>{let _=timeout(Duration::from_secs(3),handle.disconnect(Disconnect::ByApplication,"Authentication cancelled","")).await;Err(e)},
        }
    }
    async fn channel(&self)->Result<NativeChannel>{
        timeout(CHANNEL_TIMEOUT,self.handle.channel_open_session()).await.map_err(|_|"Délai d’ouverture du canal SSH dépassé")?.map_err(err)
    }
    pub(crate) async fn sftp_channel(&self)->Result<NativeChannel>{
        let mut ch=self.channel().await?;
        ch.request_subsystem(true,"sftp").await.map_err(err)?;
        reply(&mut ch).await?;
        Ok(ch)
    }
    pub(crate) async fn exec_channel(&self,command:&str)->Result<NativeChannel>{
        let mut ch=self.channel().await?;
        ch.exec(true,command.as_bytes().to_vec()).await.map_err(err)?;
        reply(&mut ch).await?;
        Ok(ch)
    }
    pub(crate) async fn exec(&self,command:&str)->Result<crate::remote::CommandResult>{
        let mut ch=self.exec_channel(command).await?;
        let mut stdout=Vec::new();let mut stderr=Vec::new();let mut code=None;
        timeout(Duration::from_secs(30),async{
            while let Some(msg)=ch.wait().await{
                match msg{
                    ChannelMsg::Data{data}=>{if stdout.len()+data.len()>1024*1024{return Err("Sortie distante trop volumineuse".to_string())}stdout.extend_from_slice(&data);}
                    ChannelMsg::ExtendedData{data,..}=>{if stderr.len()+data.len()>1024*1024{return Err("Sortie distante trop volumineuse".to_string())}stderr.extend_from_slice(&data);}
                    ChannelMsg::ExitStatus{exit_status}=>code=i32::try_from(exit_status).ok(),
                    ChannelMsg::Close=>break,
                    _=>{}
                }
            }
            Ok(crate::remote::CommandResult{stdout:String::from_utf8_lossy(&stdout).into_owned(),stderr:String::from_utf8_lossy(&stderr).into_owned(),code})
        }).await.map_err(|_|"Délai de commande distante dépassé".to_string())?
    }
    async fn disconnect(&self){let _=timeout(Duration::from_secs(3),self.handle.disconnect(Disconnect::ByApplication,"OrigamiShell","")).await;}
}
#[cfg(windows)]
async fn agent_auth(handle:&mut client::Handle<Handler>,user:&str)->Result<russh::client::AuthResult>{
    use russh::keys::agent::{AgentIdentity,client::AgentClient};
    let mut agent=AgentClient::connect_named_pipe(r"\\.\pipe\openssh-ssh-agent").await
        .map_err(|_|"Agent OpenSSH Windows indisponible. Utilisez un mot de passe ou une clé locale.")?;
    // Honor destination constraints; do not forward the agent.
    let binding=handle.agent_session_binding().ok_or("Liaison SSH agent indisponible.")?;
    agent.bind_session(binding,false).await.map_err(|_|"L’agent n’accepte pas la liaison de session sécurisée.")?;
    let identities=agent.request_identities().await.map_err(|_|"Impossible de lire les identités de l’agent SSH.")?;
    let hash=handle.best_supported_rsa_hash().await.map_err(err)?.flatten();
    for identity in identities.into_iter().take(6){
        let result=match identity{
            AgentIdentity::PublicKey{key,..}=>handle.authenticate_publickey_with(user,key,hash,&mut agent).await,
            AgentIdentity::Certificate{certificate,..}=>handle.authenticate_certificate_with(user,certificate,hash,&mut agent).await,
        }.map_err(|_|"Authentification par l’agent SSH impossible.")?;
        if result.success(){return Ok(result)}
        if matches!(result,russh::client::AuthResult::Failure{partial_success:true,..}){return Ok(result)}
    }
    Err("Aucune identité de l’agent SSH acceptée.".into())
}
async fn key_auth(handle:&mut client::Handle<Handler>,user:&str,key:&str,passphrase:Option<&str>)->Result<russh::client::AuthResult>{
    let parsed=russh::keys::decode_secret_key(key,passphrase).map_err(|_|"Clé SSH invalide ou phrase secrète incorrecte.".to_string())?;
    let hash=handle.best_supported_rsa_hash().await.map_err(err)?.flatten();
    handle.authenticate_publickey(user.to_owned(),PrivateKeyWithHashAlg::new(Arc::new(parsed),hash)).await.map_err(|_|"Authentification SSH par clé impossible".into())
}
// Shell output can arrive before the channel request acknowledgement.
async fn shell_reply(ch:&mut NativeChannel,early:&mut Vec<ChannelMsg>)->Result<()>{
    timeout(CHANNEL_TIMEOUT,async{
        loop{match ch.wait().await{
            Some(ChannelMsg::Success)=>return Ok(()),
            Some(ChannelMsg::WindowAdjusted{..})=>{},
            Some(msg @ (ChannelMsg::Data{..}|ChannelMsg::ExtendedData{..}))=>{
                if early.len()>=256{return Err("Sortie SSH initiale trop volumineuse".into())}
                early.push(msg);
            },
            _=>return Err("Le serveur a refusé la demande de terminal SSH".into())
        }}
    }).await.map_err(|_|"Délai de réponse du terminal SSH dépassé".to_string())?
}
async fn reply(ch:&mut NativeChannel)->Result<()>{
    timeout(CHANNEL_TIMEOUT,async{
        loop{match ch.wait().await{
            Some(ChannelMsg::Success)=>return Ok(()),
            Some(ChannelMsg::WindowAdjusted{..})=>{},
            _=>return Err("Le serveur a refusé la demande de canal SSH".into())
        }}
    }).await.map_err(|_|"Délai de réponse du serveur SSH dépassé".to_string())?
}

enum Control{Write(String),Resize(u16,u16)}
struct Session{conn:Arc<Connection>,input:mpsc::Sender<Control>,host:Host,stop:watch::Sender<bool>}
enum Transport{Shell(NativeChannel,Vec<ChannelMsg>),Sftp(sftp_console::Console)}
#[derive(Default)]
struct NativeState {
    active:HashMap<String,Arc<Session>>,
    pending:HashMap<String,Arc<PendingAuth>>,
}
#[derive(Clone,Default)]
pub(crate) struct NativeSessions{state:Arc<Mutex<NativeState>>}
struct Reservation {
    state:Arc<Mutex<NativeState>>, id:String, pending:Arc<PendingAuth>,
}
impl Drop for Reservation {
    fn drop(&mut self){
        if let Ok(mut state)=self.state.lock(){
            if state.pending.get(&self.id).is_some_and(|p|Arc::ptr_eq(p,&self.pending)){
                state.pending.remove(&self.id);
            }
        }
    }
}
impl NativeSessions{
    pub(crate) fn contains(&self,id:&str)->Result<bool>{
        let state=self.state.lock().map_err(err)?;
        Ok(state.active.contains_key(id)||state.pending.contains_key(id))
    }
    pub(crate) fn is_empty(&self)->Result<bool>{
        let state=self.state.lock().map_err(err)?;
        Ok(state.active.is_empty()&&state.pending.is_empty())
    }
    fn reserve(&self,id:&str)->Result<Reservation>{
        let mut state=self.state.lock().map_err(err)?;
        if state.active.contains_key(id)||state.pending.contains_key(id){return Err("Session déjà ouverte.".into())}
        let pending=Arc::new(PendingAuth::new());
        state.pending.insert(id.into(),pending.clone());
        Ok(Reservation{state:self.state.clone(),id:id.into(),pending})
    }
    pub(crate) fn auth_reply(&self,id:&str,reply:AuthReply)->Result<()> {
        let pending=self.state.lock().map_err(err)?.pending.get(id).cloned().ok_or("Authentification SSH expirée.")?;
        pending.submit(reply)
    }
    pub(crate) fn open(&self,req:SessionRequest,credential:Credential,sink:impl Fn(TerminalEvent)+Send+'static)->Result<()>{
        if req.id.is_empty()||req.id.len()>100||self.contains(&req.id)?{return Err("Session invalide ou déjà ouverte".into())}
        let host=req.host.clone().ok_or("Profil SSH requis")?;host.validate()?;
        if host.protocol!="ssh"{return Err("Profil SSH requis".into())}
        if !matches!(req.mode,crate::Mode::Ssh|crate::Mode::Sftp){return Err("Mode SSH ou SFTP requis".into())}
        let pin_path=crate::platform::home().ok_or("Dossier personnel indisponible")?.join(".ssh").join("origamishell-hostkeys.json");
        let reservation=self.reserve(&req.id)?;
        let pending=reservation.pending.clone();
        let mut cancelled=pending.cancelled.subscribe();
        let (conn,channel)=runtime()?.block_on(async{
            if *cancelled.borrow(){return Err("Authentification SSH annulée.".into())}
            tokio::select!{
                biased;
                _=cancelled.changed()=>Err("Authentification SSH annulée.".into()),
                result=async{
            let interaction:Option<(&PendingAuth,&dyn Fn(TerminalEvent))>=if req.allow_interactive{Some((&pending,&sink))}else{None};
            let conn=Connection::connect_with_challenges(&host,credential,&req.trusted_fingerprint,pin_path,interaction).await?;
            let result=async{
                if matches!(req.mode,crate::Mode::Sftp){
                    return Ok(Transport::Sftp(sftp_console::Console::open(conn.clone(),host.clone()).await?))
                }
                let mut ch=conn.channel().await?;
                let mut early=Vec::new();
                let dims=crate::dimensions(req.rows,req.cols);
                ch.request_pty(true,"xterm-256color",u32::from(dims.cols),u32::from(dims.rows),0,0,&[(russh::Pty::ECHO,1)]).await.map_err(err)?;
                shell_reply(&mut ch,&mut early).await?;
                if host.tmux{ch.exec(true,crate::tmux_command(&host.id).into_bytes()).await.map_err(err)?;}
                else{ch.request_shell(true).await.map_err(err)?;}
                shell_reply(&mut ch,&mut early).await?;
                Ok::<_,String>(Transport::Shell(ch,early))
            }.await;
            match result{Ok(ch)=>Ok((conn,ch)),Err(e)=>{conn.disconnect().await;Err(e)}}
                }=>result
            }
        })?;
        let (input,rx)=mpsc::channel(128);
        let (stop,mut stopped)=watch::channel(false);
        let session=Arc::new(Session{conn,input,host,stop});
        {
            let mut state=self.state.lock().map_err(err)?;
            if !state.pending.get(&req.id).is_some_and(|p|Arc::ptr_eq(p,&pending))||*pending.cancelled.borrow(){
                let c=session.conn.clone();
                runtime()?.spawn(async move{c.disconnect().await;});
                return Err("Authentification SSH annulée.".into())
            }
            state.pending.remove(&req.id);
            state.active.insert(req.id.clone(),session.clone());
        }
        let map=self.state.clone();let id=req.id;
        runtime()?.spawn(async move{
            let mut sink=sink;
            if let Ok(n)=session.conn.negotiated.lock(){if let Some(algorithm)=n.clone(){sink(TerminalEvent::Security{hybrid:crate::quantum::is_hybrid(&algorithm),algorithm});}}
            let code=tokio::select!{
                _=stopped.changed()=>Ok(Some(0)),
                result=async{match channel{
                    Transport::Shell(ch,early)=>{
                        for msg in early{if let ChannelMsg::Data{data}|ChannelMsg::ExtendedData{data,..}=msg{sink(TerminalEvent::Data{base64:STANDARD.encode(data)});}}
                        terminal(ch,rx,&mut sink).await
                    },
                    Transport::Sftp(console)=>console.run(rx,&mut sink).await
                }}=>result,
            };
            session.conn.disconnect().await;
            if let Ok(mut m)=map.lock(){if m.active.get(&id).is_some_and(|s|Arc::ptr_eq(s,&session)){m.active.remove(&id);}}
            match code{
                Ok(code)=>sink(TerminalEvent::Exit{code}),
                Err(_)=>{sink(TerminalEvent::Error{message:"Connexion SSH interrompue (Connection reset by peer).".into()});sink(TerminalEvent::Exit{code:Some(255)});}
            }
        });
        Ok(())
    }
    fn get(&self,id:&str)->Result<Arc<Session>>{
        let state=self.state.lock().map_err(err)?;
        if state.pending.contains_key(id){return Err("Authentification SSH en cours.".into())}
        state.active.get(id).cloned().ok_or("Session SSH fermée".into())
    }
    pub(crate) fn write(&self,id:&str,data:&str)->Result<()>{
        self.get(id)?.input.try_send(Control::Write(data.to_owned())).map_err(|_|"Canal SSH occupé ou fermé".into())
    }
    pub(crate) fn resize(&self,id:&str,rows:u16,cols:u16)->Result<()>{
        self.get(id)?.input.try_send(Control::Resize(rows,cols)).map_err(|_|"Canal SSH occupé ou fermé".into())
    }
    pub(crate) fn remote(&self,id:&str)->Result<Arc<crate::remote::RemoteControl>>{
        let s=self.get(id)?;Ok(Arc::new(crate::remote::RemoteControl::from_native(s.host.clone(),s.conn.clone())?))
    }
    pub(crate) fn close(&self,id:&str)->Result<()>{
        let mut state=self.state.lock().map_err(err)?;
        if let Some(p)=state.pending.remove(id){p.cancel();}
        if let Some(s)=state.active.remove(id){let _=s.stop.send(true);}
        Ok(())
    }
    pub(crate) fn close_all(&self){
        if let Ok(mut state)=self.state.lock(){
            for (_,p) in state.pending.drain(){p.cancel();}
            for (_,s) in state.active.drain(){let _=s.stop.send(true);}
        }
    }
}
async fn terminal(mut ch:NativeChannel,mut rx:mpsc::Receiver<Control>,sink:&mut (impl Fn(TerminalEvent)+Send+'static))->Result<Option<u32>>{
    let mut exit=None;
    loop{
        tokio::select!{
            msg=ch.wait()=>match msg{
                Some(ChannelMsg::Data{data})|Some(ChannelMsg::ExtendedData{data,..})=>sink(TerminalEvent::Data{base64:STANDARD.encode(data)}),
                Some(ChannelMsg::ExitStatus{exit_status})=>exit=Some(exit_status),
                Some(ChannelMsg::Close)=>return Ok(exit),
                None=>return if exit.is_some(){Ok(exit)}else{Err("Connexion SSH interrompue".into())},
                _=>{}
            },
            input=rx.recv()=>match input{
                Some(Control::Write(data))=>timeout(CHANNEL_TIMEOUT,ch.data_bytes(data.into_bytes())).await.map_err(|_|"Délai d’écriture SSH dépassé")?.map_err(err)?,
                Some(Control::Resize(rows,cols))=>{let dims=crate::dimensions(rows,cols);timeout(CHANNEL_TIMEOUT,ch.window_change(u32::from(dims.cols),u32::from(dims.rows),0,0)).await.map_err(|_|"Délai de redimensionnement SSH dépassé")?.map_err(err)?;},
                None=>return Ok(exit)
            }
        }
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn pending_authentication_can_be_cancelled_without_touching_a_reused_id(){
        let sessions=NativeSessions::default();
        let old=sessions.reserve("pending-test").unwrap();
        assert!(!sessions.is_empty().unwrap());
        assert!(sessions.contains("pending-test").unwrap());
        assert!(sessions.reserve("pending-test").is_err());
        assert!(sessions.auth_reply("pending-test",AuthReply{round:1,challenge_id:"stale".into(),answers:None}).is_err());
        sessions.close("pending-test").unwrap();
        assert!(*old.pending.cancelled.borrow());
        assert!(sessions.is_empty().unwrap());
        let next=sessions.reserve("pending-test").unwrap();
        drop(old);
        assert!(sessions.contains("pending-test").unwrap());
        sessions.close_all();
        assert!(*next.pending.cancelled.borrow());
        assert!(sessions.is_empty().unwrap());
    }
    #[test]fn pin_is_explicit_and_never_automatically_replaced(){
        let folder=tempfile::tempdir().unwrap();let path=folder.path().join("pins.json");
        let endpoint="[example.org]:22";
        assert!(!check_pin(&path,endpoint,"SHA256:first","",true).unwrap());assert!(!path.exists());
        assert!(!check_pin(&path,endpoint,"SHA256:first","SHA256:wrong",true).unwrap());
        assert!(check_pin(&path,endpoint,"SHA256:first","SHA256:first",true).unwrap());
        assert!(check_pin(&path,endpoint,"SHA256:first","",false).unwrap());
        assert!(check_pin(&path,endpoint,"SHA256:changed","SHA256:changed",true).is_err());
    }
}

#[cfg(test)]
mod transport_tests{
    use super::*;
    use russh::{server::{self,Server as _},ChannelId,Pty,keys::{Algorithm,PrivateKey,PublicKey,ssh_key::LineEnding}};
    use std::{collections::HashMap,sync::atomic::{AtomicUsize,Ordering}};
    use zeroize::Zeroizing;
    #[derive(Clone)]
    struct TestServer{
        key:PublicKey,auths:Arc<AtomicUsize>,sftp:HashMap<ChannelId,Vec<u8>>,
        interactive:bool,challenge_stage:u8
    }
    impl server::Server for TestServer{
        type Handler=Self;
        fn new_client(&mut self,_:Option<std::net::SocketAddr>)->Self{self.clone()}
    }
    impl server::Handler for TestServer{
        type Error=russh::Error;
        async fn auth_password(&mut self,user:&str,password:&str)->std::result::Result<server::Auth,Self::Error>{
            self.auths.fetch_add(1,Ordering::SeqCst);
            if user!="demo"||password!="test-only-password"{return Ok(server::Auth::reject())}
            if self.interactive{
                Ok(server::Auth::Reject{proceed_with_methods:Some(russh::MethodSet::from(&[russh::MethodKind::KeyboardInteractive][..])),partial_success:true})
            }else{Ok(server::Auth::Accept)}
        }
        async fn auth_publickey(&mut self,user:&str,key:server::VerifiedPublicKey<'_>)->std::result::Result<server::Auth,Self::Error>{
            self.auths.fetch_add(1,Ordering::SeqCst);
            Ok(if user=="demo"&&key.public_key==&self.key{server::Auth::Accept}else{server::Auth::reject()})
        }
        async fn auth_keyboard_interactive<'a>(&'a mut self,user:&str,_submethods:&str,response:Option<server::Response<'a>>)->std::result::Result<server::Auth,Self::Error>{
            use std::borrow::Cow;
            if !self.interactive||user!="demo"{return Ok(server::Auth::reject())}
            match response {
                None=>{
                    self.challenge_stage=1;
                    Ok(server::Auth::Partial{name:Cow::Borrowed("Test MFA"),instructions:Cow::Borrowed("Enter the synthetic values"),
                        prompts:Cow::Owned(vec![(Cow::Borrowed("Code:"),false),(Cow::Borrowed("Realm:"),true)])})
                }
                Some(mut answers) if self.challenge_stage==1=>{
                    if answers.next().as_deref()!=Some(b"test-code".as_slice())||answers.next().as_deref()!=Some(b"demo".as_slice())||answers.next().is_some(){return Ok(server::Auth::reject())}
                    self.challenge_stage=2;
                    Ok(server::Auth::Partial{name:Cow::Borrowed("Information"),instructions:Cow::Borrowed("Test notification"),prompts:Cow::Borrowed(&[])})
                }
                Some(mut answers) if self.challenge_stage==2=>{
                    if answers.next().is_some(){return Ok(server::Auth::reject())}
                    self.challenge_stage=3;
                    Ok(server::Auth::Partial{name:Cow::Borrowed("Second round"),instructions:Cow::Borrowed("Test OTP"),
                        prompts:Cow::Owned(vec![(Cow::Borrowed("OTP:"),false)])})
                }
                Some(mut answers) if self.challenge_stage==3=>{
                    if answers.next().as_deref()==Some(b"test-otp".as_slice())&&answers.next().is_none(){self.challenge_stage=4;Ok(server::Auth::Accept)}
                    else{Ok(server::Auth::reject())}
                }
                _=>Ok(server::Auth::reject()),
            }
        }
        async fn channel_open_session(&mut self,_channel:Channel<server::Msg>,reply:server::ChannelOpenHandle,_:&mut server::Session)->std::result::Result<(),Self::Error>{reply.accept().await;Ok(())}
        async fn pty_request(&mut self,id:ChannelId,_:&str,_:u32,_:u32,_:u32,_:u32,_:&[(Pty,u32)],s:&mut server::Session)->std::result::Result<(),Self::Error>{s.channel_success(id)}
        async fn shell_request(&mut self,id:ChannelId,s:&mut server::Session)->std::result::Result<(),Self::Error>{s.channel_success(id)}
        async fn exec_request(&mut self,id:ChannelId,_:&[u8],s:&mut server::Session)->std::result::Result<(),Self::Error>{
            s.channel_success(id)?;s.data(id,b"demo output\n".to_vec())?;s.exit_status_request(id,0)?;s.eof(id)?;s.close(id)
        }
        async fn subsystem_request(&mut self,id:ChannelId,name:&str,s:&mut server::Session)->std::result::Result<(),Self::Error>{
            if name!="sftp"{return s.channel_failure(id)}
            self.sftp.insert(id,Vec::new());s.channel_success(id)
        }
        async fn channel_eof(&mut self,id:ChannelId,s:&mut server::Session)->std::result::Result<(),Self::Error>{s.close(id)}
        async fn data(&mut self,id:ChannelId,data:&[u8],s:&mut server::Session)->std::result::Result<(),Self::Error>{
            if let Some(buf)=self.sftp.get_mut(&id){
                buf.extend_from_slice(data);
                while buf.len()>=4{
                    let n=u32::from_be_bytes(buf[..4].try_into().unwrap()) as usize;
                    if n==0||n>4096{return Err(russh::Error::Disconnect)}
                    if buf.len()<4+n{break}
                    let req=buf[4..4+n].to_vec();buf.drain(..4+n);
                    let mut response=Vec::new();
                    match req[0]{
                        1=>{response.push(2);response.extend_from_slice(&3u32.to_be_bytes());}
                        16 if req.len()>=5=>{
                            response.push(104);response.extend_from_slice(&req[1..5]);response.extend_from_slice(&1u32.to_be_bytes());
                            for name in [b"/test".as_slice(),b"/test".as_slice()]{response.extend_from_slice(&(name.len() as u32).to_be_bytes());response.extend_from_slice(name);}
                            response.extend_from_slice(&0u32.to_be_bytes());
                        }
                        _=>return Err(russh::Error::Disconnect)
                    }
                    let mut frame=(response.len() as u32).to_be_bytes().to_vec();frame.extend(response);s.data(id,frame)?;
                }
                Ok(())
            }else{s.data(id,data.to_vec())}
        }
    }
    #[tokio::test]
    async fn vault_password_key_and_sftp_share_authenticated_transport(){
        let host_key=PrivateKey::random(&mut rand::rng(),Algorithm::Ed25519).unwrap();
        let fingerprint=host_key.public_key().fingerprint(HashAlg::Sha256).to_string();
        let user_key=PrivateKey::random(&mut rand::rng(),Algorithm::Ed25519).unwrap();
        let protected=user_key.encrypt(&mut rand::rng(),"test phrase").unwrap().to_openssh(LineEnding::LF).unwrap();
        let plain=user_key.to_openssh(LineEnding::LF).unwrap();
        let auths=Arc::new(AtomicUsize::new(0));
        let mut server=TestServer{key:user_key.public_key().clone(),auths:auths.clone(),sftp:HashMap::new(),interactive:false,challenge_stage:0};
        let listener=tokio::net::TcpListener::bind(("127.0.0.1",0)).await.unwrap();
        let port=listener.local_addr().unwrap().port();
        let cfg=Arc::new(server::Config{keys:vec![host_key],auth_rejection_time:Duration::ZERO,auth_rejection_time_initial:Some(Duration::ZERO),..Default::default()});
        let task=tokio::spawn(async move{let _=server.run_on_socket(cfg,&listener).await;});
        let dir=tempfile::tempdir().unwrap();let path=dir.path().join("pins.json");
        let mut host=Host{id:"native-test".into(),name:"Native test".into(),address:"127.0.0.1".into(),username:"demo".into(),port,group:String::new(),identity:String::new(),environment:String::new(),favorite:false,terminal_theme:String::new(),credential_id:"test".into(),protocol:"ssh".into(),rdp:crate::rdp::RdpOptions::default(),vnc:crate::vnc::Options::default(),web_path:String::new(),web_embedded:false,web_certificate_sha256:String::new(),web_auto_login:false,icon:String::new(),tmux:false,quantum_policy:"prefer".into()};
        host.quantum_policy="require".into();
        let password=||Credential::Password(Zeroizing::new("test-only-password".into()));
        let initial=Connection::connect(&host,password(),"",path.clone()).await;
        assert!(matches!(initial,Err(ref e) if e==&format!("{UNKNOWN}{fingerprint}")));
        assert_eq!(auths.load(Ordering::SeqCst),0);
        let conn=Connection::connect(&host,password(),&fingerprint,path.clone()).await.unwrap();
        assert_eq!(auths.load(Ordering::SeqCst),1);
        assert!(conn.negotiated.lock().unwrap().as_deref().is_some_and(crate::quantum::is_hybrid));
        let mut terminal=conn.channel().await.unwrap();
        terminal.request_pty(true,"xterm-256color",80,24,0,0,&[(Pty::ECHO,1)]).await.unwrap();reply(&mut terminal).await.unwrap();
        terminal.request_shell(true).await.unwrap();reply(&mut terminal).await.unwrap();
        terminal.data_bytes(b"hello".to_vec()).await.unwrap();
        let echoed=timeout(Duration::from_secs(3),terminal.wait()).await.unwrap();
        assert!(matches!(echoed,Some(ChannelMsg::Data{data}) if data==b"hello".as_slice()));
        let remote=crate::remote::RemoteControl::from_native(host.clone(),conn.clone()).unwrap();
        let command=remote.exec("test command").await.unwrap();
        assert_eq!(command.stdout,"demo output\n");assert_eq!(command.code,Some(0));
        let sftp=remote.sftp().await.unwrap();
        assert_eq!(sftp.client.fs().canonicalize(".").await.unwrap().to_string_lossy(),"/test");
        assert_eq!(auths.load(Ordering::SeqCst),1);
        sftp.finish().await;
        // The console uses a separate SFTP subsystem, never a remote shell or new authentication.
        let console=sftp_console::Console::open(conn.clone(),host.clone()).await.unwrap();
        let (tx,rx)=mpsc::channel(4);
        tx.send(Control::Write("pwd\rlpwd\rhelp\rexit\r".into())).await.unwrap();
        let output=Arc::new(Mutex::new(Vec::new()));let events=output.clone();
        let mut sink=move|event|if let TerminalEvent::Data{base64}=event{events.lock().unwrap().extend(STANDARD.decode(base64).unwrap());};
        assert_eq!(console.run(rx,&mut sink).await.unwrap(),Some(0));
        let display=String::from_utf8(output.lock().unwrap().clone()).unwrap();
        assert!(display.contains("/test\r\n"));assert!(display.contains("Commandes : help"));
        assert_eq!(auths.load(Ordering::SeqCst),1);
        terminal.close().await.unwrap();conn.disconnect().await;
        let wrong=Credential::Password(Zeroizing::new("wrong".into()));
        assert!(Connection::connect(&host,wrong,"",path.clone()).await.is_err());
        let plain_key=Credential::Key(plain);
        let conn=Connection::connect(&host,plain_key,"",path.clone()).await.unwrap();conn.disconnect().await;
        let bad_key=Credential::ProtectedKey(Zeroizing::new(protected.to_string()),Zeroizing::new("wrong".into()));
        assert!(Connection::connect(&host,bad_key,"",path.clone()).await.is_err());
        let good_key=Credential::ProtectedKey(protected,Zeroizing::new("test phrase".into()));
        let conn=Connection::connect(&host,good_key,"",path.clone()).await.unwrap();conn.disconnect().await;
        // A changed pinned fingerprint can neither be overwritten nor send the password.
        std::fs::write(&path,serde_json::to_vec(&HashMap::from([(format!("[127.0.0.1]:{port}"),"SHA256:other".to_string())])).unwrap()).unwrap();
        let count=auths.load(Ordering::SeqCst);
        let changed=Connection::connect(&host,password(),&fingerprint,path).await;
        assert!(matches!(changed,Err(ref e) if e.contains("MODIFIÉE")));
        assert_eq!(auths.load(Ordering::SeqCst),count);
        task.abort();
        let listener=tokio::net::TcpListener::bind(("127.0.0.1",0)).await.unwrap();
        host.port=listener.local_addr().unwrap().port();
        let key=PrivateKey::random(&mut rand::rng(),Algorithm::Ed25519).unwrap();
        let fp=key.public_key().fingerprint(HashAlg::Sha256).to_string();
        let auths2=Arc::new(AtomicUsize::new(0));
        let mut server=TestServer{key:PrivateKey::random(&mut rand::rng(),Algorithm::Ed25519).unwrap().public_key().clone(),auths:auths2.clone(),sftp:HashMap::new(),interactive:false,challenge_stage:0};
        let mut preferred=russh::Preferred::DEFAULT;
        preferred.kex=std::borrow::Cow::Owned(vec![russh::kex::CURVE25519]);
        let cfg=Arc::new(server::Config{keys:vec![key],preferred,auth_rejection_time:Duration::ZERO,auth_rejection_time_initial:Some(Duration::ZERO),..Default::default()});
        let task=tokio::spawn(async move{let _=server.run_on_socket(cfg,&listener).await;});
        let path=dir.path().join("classic.json");
        assert!(Connection::connect(&host,password(),&fp,path.clone()).await.is_err());
        assert_eq!(auths2.load(Ordering::SeqCst),0);
        host.quantum_policy="prefer".into();
        let conn=Connection::connect(&host,password(),&fp,path).await.unwrap();
        assert_eq!(conn.negotiated.lock().unwrap().as_deref(),Some("curve25519-sha256"));
        assert_eq!(auths2.load(Ordering::SeqCst),1);
        conn.disconnect().await;task.abort();
    }
    #[tokio::test]
    async fn native_interactive_and_password_mfa_share_sftp_and_exec(){
        let host_key=PrivateKey::random(&mut rand::rng(),Algorithm::Ed25519).unwrap();
        let fingerprint=host_key.public_key().fingerprint(HashAlg::Sha256).to_string();
        let auths=Arc::new(AtomicUsize::new(0));
        let mut server=TestServer{key:host_key.public_key().clone(),auths:auths.clone(),sftp:HashMap::new(),interactive:true,challenge_stage:0};
        let listener=tokio::net::TcpListener::bind(("127.0.0.1",0)).await.unwrap();
        let port=listener.local_addr().unwrap().port();
        let cfg=Arc::new(server::Config{keys:vec![host_key],auth_rejection_time:Duration::ZERO,auth_rejection_time_initial:Some(Duration::ZERO),..Default::default()});
        let task=tokio::spawn(async move{let _=server.run_on_socket(cfg,&listener).await;});
        let dir=tempfile::tempdir().unwrap();
        let path=dir.path().join("pins.json");
        let host:Host=serde_json::from_value(serde_json::json!({"id":"mfa-test","name":"MFA test","address":"127.0.0.1","username":"demo","port":port,"quantum_policy":"require"})).unwrap();
        let pending=PendingAuth::new();
        let rounds=AtomicUsize::new(0);
        let notices=AtomicUsize::new(0);
        let sink=|event|{
            if matches!(&event,TerminalEvent::AuthNotice{..}){notices.fetch_add(1,Ordering::SeqCst);}
            if let TerminalEvent::AuthChallenge{round,challenge_id,prompts,..}=event{
                rounds.fetch_add(1,Ordering::SeqCst);
                assert!(pending.submit(AuthReply{round:round+1,challenge_id:challenge_id.clone(),answers:None}).is_err());
                assert!(pending.submit(AuthReply{round,challenge_id:"stale".into(),answers:None}).is_err());
                assert!(pending.submit(AuthReply{round,challenge_id:challenge_id.clone(),answers:Some(vec![])}).is_err());
                let answers=match round{
                    1=>{assert_eq!(prompts.len(),2);assert!(!prompts[0].echo);assert!(prompts[1].echo);vec!["test-code".into(),"demo".into()]},
                    3=>{assert_eq!(prompts.len(),1);assert!(!prompts[0].echo);vec!["test-otp".into()]},
                    _=>panic!("Unexpected MFA round"),
                };
                pending.submit(AuthReply{round,challenge_id:challenge_id.clone(),answers:Some(answers)}).unwrap();
                assert!(pending.submit(AuthReply{round,challenge_id,answers:None}).is_err());
            }
        };
        let initial=Connection::connect_with_challenges(&host,Credential::KeyboardInteractive,"",path.clone(),Some((&pending,&sink))).await;
        assert!(matches!(initial,Err(ref e) if e==&format!("{UNKNOWN}{fingerprint}")));
        assert_eq!(rounds.load(Ordering::SeqCst),0);
        let conn=Connection::connect_with_challenges(&host,Credential::KeyboardInteractive,&fingerprint,path.clone(),Some((&pending,&sink))).await.unwrap();
        assert_eq!(rounds.load(Ordering::SeqCst),2);
        let remote=crate::remote::RemoteControl::from_native(host.clone(),conn.clone()).unwrap();
        assert_eq!(remote.exec("test command").await.unwrap().stdout,"demo output\n");
        let sftp=remote.sftp().await.unwrap();
        assert_eq!(sftp.client.fs().canonicalize(".").await.unwrap().to_string_lossy(),"/test");
        sftp.finish().await;conn.disconnect().await;
        assert_eq!(rounds.load(Ordering::SeqCst),2);
        let password=Credential::Password(Zeroizing::new("test-only-password".into()));
        let conn=Connection::connect_with_challenges(&host,password,"",path.clone(),Some((&pending,&sink))).await.unwrap();
        assert_eq!(rounds.load(Ordering::SeqCst),4);
        assert_eq!(notices.load(Ordering::SeqCst),2);
        assert_eq!(auths.load(Ordering::SeqCst),1);
        conn.disconnect().await;
        // Automatic reconnection does not initiate a second authentication factor.
        let password=Credential::Password(Zeroizing::new("test-only-password".into()));
        let no_mfa=Connection::connect(&host,password,"",path.clone()).await;
        assert!(matches!(no_mfa,Err(ref e) if e.contains("supplémentaire")));
        assert_eq!(rounds.load(Ordering::SeqCst),4);
        let cancel=|event|if let TerminalEvent::AuthChallenge{round,challenge_id,..}=event{
            pending.submit(AuthReply{round,challenge_id,answers:None}).unwrap();
        };
        let canceled=Connection::connect_with_challenges(&host,Credential::KeyboardInteractive,"",path.clone(),Some((&pending,&cancel))).await;
        assert!(matches!(canceled,Err(ref e) if e.contains("annulée")));
        let wrong=|event|if let TerminalEvent::AuthChallenge{round,challenge_id,prompts,..}=event{
            pending.submit(AuthReply{round,challenge_id,answers:Some(vec!["incorrect".into();prompts.len()])}).unwrap();
        };
        assert!(Connection::connect_with_challenges(&host,Credential::KeyboardInteractive,"",path,Some((&pending,&wrong))).await.is_err());
        task.abort();
    }

}
