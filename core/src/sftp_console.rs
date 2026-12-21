//! Interactive, protocol-only SFTP console for the native SSH transport.
//! No commands are interpreted by a shell, locally or remotely.
use super::{Connection,Control,CHANNEL_TIMEOUT};
use crate::{err,remote::{self,Directory,RemoteSftp},transfer::{self,Direction},Host,Result,TerminalEvent};
use base64::{engine::general_purpose::STANDARD,Engine};
use std::{path::{Path,PathBuf},sync::{Arc,atomic::AtomicBool},time::Duration};
use tokio::{sync::mpsc,time::timeout};

const HELP:&str="Commandes : help, pwd, ls [dossier], cd <dossier>, lpwd, lls [dossier], lcd <dossier>,\r\nget <distant> <local>, put <local> <distant>, mkdir <dossier>, lmkdir <dossier>,\r\nrm <fichier ou dossier vide>, rename <source> <destination>, exit.\r\nEntourez les chemins avec espaces de guillemets. Aucun écrasement ; pas de glob ni de shell.\r\n";
fn args(line:&str)->Result<Vec<String>>{
    let mut out=Vec::new();let mut arg=String::new();let mut quote=None;let mut in_word=false;
    for c in line.chars(){
        if c.is_control(){return Err("Caractère de contrôle interdit".into())}
        match quote {
            Some(q) if c==q=>quote=None,
            Some(_)=>arg.push(c),
            None if matches!(c,'"'|'\'')=>{quote=Some(c);in_word=true;},
            None if c.is_whitespace()=>{if in_word{out.push(std::mem::take(&mut arg));in_word=false;}},
            _=>{arg.push(c);in_word=true;}
        }
    }
    if quote.is_some(){return Err("Guillemet non fermé".into())}
    if in_word{out.push(arg);}
    Ok(out)
}
fn remote_path(cwd:&str,arg:&str)->Result<String>{
    remote::checked(arg)?;
    // POSIX path joining even when the local host is Windows.
    let p=if arg.starts_with('/') {arg.to_owned()}else{format!("{}/{}",cwd.trim_end_matches('/'),arg)};
    remote::checked(&p)?;
    Ok(p)
}
fn local_path(cwd:&Path,arg:&str)->Result<PathBuf>{
    remote::checked(arg)?;
    let path=Path::new(arg);
    if !path.is_absolute() && (path.has_root()||matches!(path.components().next(),Some(std::path::Component::Prefix(_)))){return Err("Chemin local absolu ou relatif au dossier courant requis".into())}
    let joined=if path.is_absolute(){path.to_owned()}else{cwd.join(path)};
    Ok(joined)
}
fn clean(s:&str)->String{s.chars().filter(|c|!c.is_control()).collect()}
fn emit(sink:&impl Fn(TerminalEvent),s:&str){sink(TerminalEvent::Data{base64:STANDARD.encode(s.as_bytes())});}
fn list_lines(d:Directory,sink:&impl Fn(TerminalEvent)){
    for entry in d.entries{emit(sink,&format!("{:10} {:>12}  {}{}\r\n",entry.kind,entry.size.map(|s|s.to_string()).unwrap_or_default(),clean(&entry.name),if entry.kind=="directory"{"/"}else{""}));}
    if d.omitted>0{emit(sink,&format!("{} nom(s) non affiché(s).\r\n",d.omitted));}
}
pub(super) struct Console {remote:RemoteSftp,conn:Arc<Connection>,host:Host,cwd:String,local:PathBuf}
impl Console{
    pub(super) async fn open(conn:Arc<Connection>,host:Host)->Result<Self>{
        let remote=RemoteSftp::from_channel(conn.sftp_channel().await?).await?;
        let path=timeout(CHANNEL_TIMEOUT,remote.client.fs().canonicalize(Path::new("."))).await.map_err(|_|"Délai SFTP dépassé")?.map_err(err)?;
        let cwd=remote::path_string(&path)?;
        if !cwd.starts_with('/'){return Err("Chemin distant absolu requis".into())}
        let local=crate::platform::home().ok_or("Dossier personnel indisponible")?;
        Ok(Self{remote,conn,host,cwd,local})
    }
    async fn execute(&mut self,words:&[String],sink:&mut (impl Fn(TerminalEvent)+Send))->Result<bool>{
        let Some(command)=words.first().map(String::as_str) else{return Ok(false)};
        let a=words.get(1).map(String::as_str).unwrap_or("");
        let b=words.get(2).map(String::as_str).unwrap_or("");
        let n=words.len()-1;
        let sftp=&self.remote.client;
        match (command,n) {
            ("exit"|"quit"|"bye",0)=>return Ok(true),
            ("help"|"?",0)=>emit(sink,HELP),
            ("pwd",0)=>emit(sink,&format!("{}\r\n",clean(&self.cwd))),
            ("lpwd",0)=>emit(sink,&format!("{}\r\n",clean(&self.local.to_string_lossy()))),
            ("ls",0|1)=>{let p=if n==0{self.cwd.clone()}else{remote_path(&self.cwd,a)?};list_lines(remote::list(sftp,&p).await?,sink);},
            ("cd",1)=>{self.cwd=remote::list(sftp,&remote_path(&self.cwd,a)?).await?.path;},
            ("lls",0|1)=>{let p=if n==0{self.local.clone()}else{local_path(&self.local,a)?};let p=tokio::fs::canonicalize(p).await.map_err(err)?;list_lines(transfer::local_list(&crate::platform::local_path_string(&p)?).await?,sink);},
            ("lcd",1)=>{let p=tokio::fs::canonicalize(local_path(&self.local,a)?).await.map_err(err)?;if !tokio::fs::metadata(&p).await.map_err(err)?.is_dir(){return Err("Dossier local requis".into())}self.local=PathBuf::from(crate::platform::local_path_string(&p)?);},
            ("mkdir",1)=>remote::mkdir(sftp,&remote_path(&self.cwd,a)?).await?,
            ("lmkdir",1)=>transfer::local_mkdir(&crate::platform::local_path_string(&local_path(&self.local,a)?)?).await?,
            ("rm",1)=>remote::remove(sftp,&remote_path(&self.cwd,a)?).await?,
            ("rename",2)=>{let r=remote::RemoteControl::from_native(self.host.clone(),self.conn.clone())?;r.rename(&remote_path(&self.cwd,a)?,&remote_path(&self.cwd,b)?).await?;},
            ("get"|"put",2)=>{
                let (direction,source,dest)=if command=="get"{
                    (Direction::Download,remote_path(&self.cwd,a)?,crate::platform::local_path_string(&local_path(&self.local,b)?)?)
                }else{(Direction::Upload,crate::platform::local_path_string(&local_path(&self.local,a)?)?,remote_path(&self.cwd,b)?)};
                emit(sink,"Transfert en cours (sans écrasement)…\r\n");
                let done=transfer::transfer(sftp,direction,&source,&dest,&AtomicBool::new(false),|_|{}).await?;
                emit(sink,&format!("Terminé : {} octets, {} élément(s).\r\n",done.bytes,done.items));
            }
            _=>return Err("Commande ou nombre d’arguments invalide. Tapez help.".into())
        }
        Ok(false)
    }
    pub(super) async fn run(mut self,mut rx:mpsc::Receiver<Control>,sink:&mut (impl Fn(TerminalEvent)+Send))->Result<Option<u32>>{
        emit(sink,"\x1b[32mSFTP natif · connecté via le coffre\x1b[0m\r\n");
        emit(sink,HELP);emit(sink,"sftp> ");
        let mut line=String::new();let mut escape=0u8;let mut last_cr=false;let mut overflow=false;
        let mut health=tokio::time::interval(Duration::from_secs(5));
        loop {
            let control=tokio::select!{
                c=rx.recv()=>match c{Some(c)=>c,None=>break},
                _=health.tick()=>{if self.conn.handle.is_closed(){return Err("Connexion SFTP interrompue".into())}continue}
            };
            let Control::Write(data)=control else{continue};
            for c in data.chars(){
                // Discard cursor/keyboard escape sequences, not their visible suffix.
                if escape==1{escape=if matches!(c,'['|'O'){2}else{0};continue}
                if escape==2{if ('@'..='~').contains(&c){escape=0;}continue}
                if c=='\x1b'{escape=1;continue}
                if c=='\n'&&last_cr{last_cr=false;continue}
                last_cr=c=='\r';
                match c {
                    '\r'|'\n'=>{
                        emit(sink,"\r\n");
                        let input=std::mem::take(&mut line);
                        let too_long=std::mem::take(&mut overflow);
                        let result=match if too_long{Err("Commande trop longue : non exécutée.".into())}else{args(&input)}{
                            Ok(words)=>timeout(Duration::from_secs(if matches!(words.first().map(String::as_str),Some("get"|"put")){3600}else{30}),self.execute(&words,sink)).await.unwrap_or_else(|_|Err("Délai dépassé ; vérifiez les fichiers éventuellement partiels.".into())),
                            Err(e)=>Err(e)
                        };
                        match result{Ok(true)=>{self.remote.finish().await;return Ok(Some(0));},Ok(false)=>{},Err(e)=>emit(sink,&format!("\x1b[31m{}\x1b[0m\r\n",clean(&e)))}
                        emit(sink,"sftp> ");
                    }
                    '\x7f'|'\x08'=>{if line.pop().is_some(){emit(sink,"\x08 \x08");}},
                    '\x03'=>{line.clear();overflow=false;emit(sink,"^C\r\nsftp> ");},
                    '\x04' if line.is_empty()=>{self.remote.finish().await;return Ok(Some(0));},
                    c if !c.is_control()=>{if !overflow&&line.len()+c.len_utf8()<=8192{line.push(c);emit(sink,&c.to_string());}else if !overflow{overflow=true;emit(sink,"\x07");}},
                    _=>{}
                }
            }
        }
        self.remote.finish().await;Ok(Some(0))
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn parsed_paths_keep_windows_separators(){
        assert_eq!(args(r#"put "C:\Users\Alice\my file.txt" '/var/tmp/my file.txt'"#).unwrap(),["put",r"C:\Users\Alice\my file.txt","/var/tmp/my file.txt"]);
        assert!(args("ls \"unclosed").is_err());
        assert!(args("ls\x1b").is_err());
        assert_eq!(remote_path("/home/alice","../test").unwrap(),"/home/alice/../test");
        assert_eq!(remote_path("/home/alice","/tmp/x").unwrap(),"/tmp/x");
    }
}
