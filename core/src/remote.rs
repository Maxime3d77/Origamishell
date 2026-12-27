//! SFTP / remote tools over a private OpenSSH control socket. No authentication fallback.
use crate::{err, Host, Result};
use bytes::BytesMut;
use futures_util::StreamExt;
use openssh_sftp_client::{Sftp, SftpOptions, metadata::{MetaData, MetaDataBuilder, Permissions}};
use serde::Serialize;
use sha2::{Sha256, Digest};
use std::{path::{Path, PathBuf}, process::Stdio, time::Duration};
use tokio::{io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt}, process::{Child,Command}, time::timeout};
use tempfile::TempDir;

pub struct RemoteControl { host: Host, #[cfg(any(windows,test))] native:Option<std::sync::Arc<crate::native_ssh::Connection>>, #[cfg(unix)] _dir: TempDir, #[cfg(unix)] socket: PathBuf }
impl RemoteControl {
    pub fn new(host: Host) -> Result<Self> {
        host.validate()?;
        #[cfg(windows)] {return Ok(Self{host,native:None});}
        #[cfg(unix)] {let dir = tempfile::Builder::new().prefix("origami-").tempdir_in("/tmp").map_err(err)?;
        crate::platform::private_dir(dir.path()).map_err(err)?;
        let socket=dir.path().join("ssh.sock");
        Ok(Self{host,#[cfg(test)] native:None,_dir:dir,socket})}
    }
    #[cfg(any(windows,test))]
    pub(crate) fn from_native(host:Host,native:std::sync::Arc<crate::native_ssh::Connection>)->Result<Self>{let mut r=Self::new(host)?;r.native=Some(native);Ok(r)}
    #[cfg(unix)] pub fn socket(&self) -> &Path { &self.socket }
    #[cfg(unix)] fn command(&self, subsystem: bool) -> Result<Command> {
        use std::os::unix::fs::FileTypeExt;
        // A missing master must never trigger a new SSH authentication.
        if !std::fs::symlink_metadata(&self.socket).is_ok_and(|m|m.file_type().is_socket()) {
            return Err("Session SSH non authentifiée ou fermée. Attendez l'invite distante.".into());
        }
        let mut c=Command::new("/usr/bin/ssh");
        c.kill_on_drop(true).arg("-T").arg("-S").arg(&self.socket).arg("-p").arg(self.host.port.to_string());
        for option in ["ControlMaster=no","ControlPersist=no","BatchMode=yes","StrictHostKeyChecking=yes","ProxyCommand=/bin/false","ClearAllForwardings=yes","ForwardAgent=no","ForwardX11=no","ConnectTimeout=5","PermitLocalCommand=no"]{
            c.arg("-o").arg(option);
        }
        if subsystem {c.arg("-s");}
        c.arg("--").arg(format!("{}@{}",self.host.username,self.host.address));
        Ok(c)
    }
    #[cfg(windows)]
    fn command(&self, subsystem:bool)->Result<Command>{
        if !self.host.credential_id.is_empty() && self.host.identity.is_empty(){return Err("Windows : pour le SFTP graphique et les outils distants, configurez une clé SSH locale ou utilisez un profil sans compte du coffre avec ssh-agent. Le SFTP en console accepte le mot de passe.".into())}
        let mut c=Command::new(crate::platform::ssh_tool("ssh"));
        if let Some(kex)=crate::quantum::openssh_option(&self.host.quantum_policy)?{c.arg("-o").arg(kex);}
        // SFTP and remote monitoring use pipes, not a visible console window.
        c.creation_flags(0x08000000); // CREATE_NO_WINDOW
        c.kill_on_drop(true).arg("-T").arg("-F").arg("none").arg("-p").arg(self.host.port.to_string());
        for option in ["BatchMode=yes","StrictHostKeyChecking=yes","PreferredAuthentications=publickey","PasswordAuthentication=no","KbdInteractiveAuthentication=no","ClearAllForwardings=yes","ForwardAgent=no","ForwardX11=no","ConnectTimeout=5","PermitLocalCommand=no"]{c.arg("-o").arg(option);}
        if !self.host.identity.is_empty(){c.arg("-i").arg(&self.host.identity).arg("-o").arg("IdentitiesOnly=yes");}
        if subsystem{c.arg("-s");}
        c.arg("--").arg(format!("{}@{}",self.host.username,self.host.address));
        Ok(c)
    }
    pub async fn sftp(&self)->Result<RemoteSftp>{
        #[cfg(any(windows,test))] if let Some(conn)=&self.native{return RemoteSftp::from_channel(conn.sftp_channel().await?).await;}
        let mut c=self.command(true)?;
        let child=c.arg("sftp").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(err)?;
        RemoteSftp::from_child(child).await
    }
    pub async fn rename(&self,source:&str,destination:&str)->Result<()> {
        mutation_path(source)?;mutation_path(destination)?;
        #[cfg(any(windows,test))] if let Some(conn)=&self.native{let stream=conn.sftp_channel().await?.into_stream();let (mut output,mut input)=tokio::io::split(stream);return timeout(Duration::from_secs(30),rename_v3(&mut input,&mut output,source,destination)).await.map_err(|_|"Délai SFTP dépassé".to_string())?;}
        let mut c=self.command(true)?;
        let mut child=c.arg("sftp").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(err)?;
        let mut input=child.stdin.take().ok_or("Canal SFTP indisponible")?;
        let mut output=child.stdout.take().ok_or("Canal SFTP indisponible")?;
        let result=timeout(Duration::from_secs(30),rename_v3(&mut input,&mut output,source,destination)).await;
        drop(input);drop(output);
        let _=timeout(Duration::from_secs(3),child.wait()).await;
        result.map_err(|_|"Délai SFTP dépassé ; vérifiez les deux chemins".to_string())?
    }
    // Bidirectional exec channel, with no PTY and no SFTP subsystem request.
    // The native channel closes on drop; the OpenSSH child is kill-on-drop.
    pub(crate) async fn exec_stream(&self,command:&str)->Result<ExecStream>{
        if command.trim().is_empty()||command.len()>48_000||command.contains('\0'){return Err("Commande SCP invalide".into())}
        #[cfg(any(windows,test))] if let Some(conn)=&self.native{
            let stream=conn.exec_channel(command).await?.into_stream();
            let (reader,writer)=tokio::io::split(stream);
            return Ok(ExecStream{reader:Box::new(reader),writer:Some(Box::new(writer)),_child:None})
        }
        let mut c=self.command(false)?;
        let child=c.arg(command).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(err)?;
        ExecStream::from_child(child)
    }
    pub async fn exec(&self,command:&str)->Result<CommandResult>{
        if command.trim().is_empty()||command.len()>16384||command.contains('\0'){return Err("Commande invalide".into())}
        #[cfg(any(windows,test))] if let Some(conn)=&self.native{return conn.exec(command).await;}
        let mut c=self.command(false)?;
        let mut child=c.arg(command).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(err)?;
        let stdout=child.stdout.take().ok_or("Sortie indisponible")?;
        let stderr=child.stderr.take().ok_or("Sortie indisponible")?;
        let r=timeout(Duration::from_secs(30),async{
            let (out,error,status)=tokio::try_join!(capture(stdout),capture(stderr),async{child.wait().await.map_err(err)})?;
            Ok::<_,String>(CommandResult{stdout:String::from_utf8_lossy(&out).into_owned(),stderr:String::from_utf8_lossy(&error).into_owned(),code:status.code()})
        }).await;
        match r {Ok(v)=>v,Err(_)=>Err("Délai de 30 secondes dépassé. La commande distante peut continuer.".into())}
    }
}
pub(crate) struct ExecStream{
    pub(crate) reader:Box<dyn AsyncRead+Unpin+Send>,
    pub(crate) writer:Option<Box<dyn AsyncWrite+Unpin+Send>>,
    _child:Option<Child>,
}
impl ExecStream{
    pub(crate) fn from_child(mut child:Child)->Result<Self>{
        let reader=child.stdout.take().ok_or("Sortie SCP indisponible")?;
        let writer=child.stdin.take().ok_or("Entrée SCP indisponible")?;
        Ok(Self{reader:Box::new(reader),writer:Some(Box::new(writer)),_child:Some(child)})
    }
}
async fn capture(mut r:impl AsyncRead+Unpin)->Result<Vec<u8>>{
    let mut buffer=Vec::new();let mut b=[0;8192];
    loop{let n=r.read(&mut b).await.map_err(err)?;if n==0{break;}if buffer.len()+n>1024*1024{return Err("Sortie distante supérieure à 1 Mio".into())}buffer.extend_from_slice(&b[..n]);}
    Ok(buffer)
}
#[derive(Serialize)] pub struct CommandResult { pub stdout:String,pub stderr:String,pub code:Option<i32> }
pub const MONITOR_COMMAND:&str=r#"LC_ALL=C; export LC_ALL; printf 'LOAD '; cut -d' ' -f1-3 /proc/loadavg; printf 'UPTIME '; cut -d' ' -f1 /proc/uptime; awk '/^MemTotal:/{t=$2}/^MemAvailable:/{a=$2}END{if(t>0)printf "MEM %d %d\n",t,a}' /proc/meminfo; df -Pk / | awk 'NR==2{printf "DISK %s %s\n",$2,$3}'; awk '/^cpu /{printf "CPU1";for(i=2;i<=9;i++)printf " %s",$i;print ""}' /proc/stat; sleep 1; awk '/^cpu /{printf "CPU2";for(i=2;i<=9;i++)printf " %s",$i;print ""}' /proc/stat"#;
pub struct RemoteSftp { pub client:Sftp, child:Option<Child> }
impl RemoteSftp {
    pub async fn from_child(mut child:Child)->Result<Self>{
        let stdin=child.stdin.take().ok_or("Canal SFTP indisponible")?;
        let stdout=child.stdout.take().ok_or("Canal SFTP indisponible")?;
        let client=timeout(Duration::from_secs(10),Sftp::new(stdin,stdout,SftpOptions::default())).await.map_err(|_|"Délai de connexion SFTP dépassé")?.map_err(err)?;
        Ok(Self{client,child:Some(child)})
    }
    #[cfg(any(windows,test))]
    pub(crate) async fn from_channel(ch:crate::native_ssh::NativeChannel)->Result<Self>{
        let (r,w)=tokio::io::split(ch.into_stream());
        let client=timeout(Duration::from_secs(10),Sftp::new(w,r,SftpOptions::default())).await.map_err(|_|"Délai de connexion SFTP dépassé")?.map_err(err)?;
        Ok(Self{client,child:None})
    }
    pub async fn finish(self){
        let _=timeout(Duration::from_secs(3),self.client.close()).await;
        if let Some(mut child)=self.child{let _=timeout(Duration::from_secs(3),child.wait()).await;}
    }
}
pub(crate) fn checked(path:&str)->Result<&Path>{
    if path.is_empty()||path.len()>8192||path.chars().any(|c|c.is_control()){return Err("Chemin invalide".into())}Ok(Path::new(path))
}
pub(crate) fn path_string(p:&Path)->Result<String>{p.to_str().filter(|s|!s.chars().any(|c|c.is_control())).map(str::to_owned).ok_or("Nom non UTF-8 ou contenant un caractère de contrôle".into())}
pub(crate) fn remote_join(base:&Path,name:&str)->Result<PathBuf>{
    if name.is_empty()||matches!(name,"."|"..")||name.contains('/')||name.chars().any(|c|c.is_control())||cfg!(windows)&&name.contains(['\\',':']){return Err("Nom distant non pris en charge".into())}
    Ok(PathBuf::from(format!("{}/{}",path_string(base)?.trim_end_matches('/'),name)))
}
#[derive(Serialize)] pub struct Entry{pub name:String,pub path:String,pub kind:String,pub size:Option<u64>,pub permissions:Option<String>}
#[derive(Serialize)] pub struct Directory{pub path:String,pub entries:Vec<Entry>,pub omitted:usize}
pub async fn list(sftp:&Sftp,path:&str)->Result<Directory>{
    let mut fs=sftp.fs();let base=fs.canonicalize(checked(path)?).await.map_err(err)?;
    let dir=fs.open_dir(&base).await.map_err(err)?;
    let entries=dir.read_dir();futures_util::pin_mut!(entries);
    let mut out=Vec::new();let mut omitted=0;
    while let Some(e)=entries.next().await{
        let e=e.map_err(err)?;
        let raw=e.filename();
        if raw==Path::new(".")||raw==Path::new(".."){continue;}
        let Ok(name)=path_string(raw) else {omitted+=1;continue};
        if raw.components().count()!=1||raw.is_absolute()||name.contains('/'){omitted+=1;continue;}
        let m=e.metadata();let kind=m.file_type().map(|t|if t.is_dir(){"directory"}else if t.is_file(){"file"}else if t.is_symlink(){"symlink"}else{"other"}).unwrap_or("other");
        let p=match remote_join(&base,&name){Ok(p)=>p,Err(_)=>{omitted+=1;continue}};
        out.push(Entry{name,path:path_string(&p)?,kind:kind.into(),size:m.len(),permissions:m.permissions().map(|p|format!("{:04o}",p.as_raw().bits()))});
        if out.len()>=20000{return Err("Répertoire de plus de 20 000 entrées : indiquez un sous-répertoire".into())}
    }
    out.sort_by(|a,b| (a.kind!="directory",&a.name).cmp(&(b.kind!="directory",&b.name)));
    Ok(Directory{path:path_string(&base)?,entries:out,omitted})
}
pub(crate) fn private_permissions()->Permissions {
    let mut p=Permissions::new();p.set_read_by_owner(true).set_write_by_owner(true);p
}
pub(crate) async fn regular(sftp:&Sftp,path:&Path)->Result<MetaData>{
    let m=sftp.fs().symlink_metadata(path).await.map_err(err)?;
    if !m.file_type().is_some_and(|t|t.is_file()){return Err("Seuls les fichiers réguliers (hors liens symboliques) sont pris en charge".into())}
    Ok(m)
}
const CHUNK:u32=32768;
pub async fn download(sftp:&Sftp,remote:&str,local:&str)->Result<u64>{
    let p=checked(remote)?;regular(sftp,p).await?;
    let mut rf=sftp.open(p).await.map_err(err)?;
    let path=checked(local)?;
    crate::platform::validate_local_path(path)?;
    let mut f=crate::platform::private_async_open(path).await.map_err(err)?;
    let mut count=0u64;
    let res=async{
        while let Some(b)=rf.read(CHUNK,BytesMut::new()).await.map_err(err)?{f.write_all(&b).await.map_err(err)?;count+=b.len() as u64;}
        f.sync_all().await.map_err(err)?;rf.close().await.map_err(err)?;Ok(count)
    }.await;
    drop(f);if res.is_err(){let _=tokio::fs::remove_file(path).await;}res
}
pub async fn upload(sftp:&Sftp,local:&str,remote:&str)->Result<u64>{
    let path=checked(local)?;crate::platform::validate_local_path(path)?;
    let mut f=tokio::fs::File::open(path).await.map_err(err)?;
    if !f.metadata().await.map_err(err)?.is_file(){return Err("Fichier local régulier requis".into())}
    let mut rf=sftp.options().write(true).create_new(true).open(checked(remote)?).await.map_err(err)?;
    rf.set_permissions(private_permissions()).await.map_err(err)?;
    let mut count=0u64;let mut b=[0u8;CHUNK as usize];
    loop{let n=f.read(&mut b).await.map_err(err)?;if n==0{break;}rf.write_all(&b[..n]).await.map_err(err)?;count+=n as u64;}
    if sftp.support_fsync(){rf.sync_all().await.map_err(err)?;}rf.close().await.map_err(err)?;Ok(count)
}
pub async fn mkdir(sftp:&Sftp,path:&str)->Result<()> {sftp.fs().create_dir(checked(path)?).await.map_err(err)}
fn mutation_path(path:&str)->Result<&Path>{
    let p=checked(path)?;
    if !path.starts_with('/')||p.file_name().is_none()||path.split('/').any(|c|matches!(c,"."|"..")){
        return Err("Chemin absolu de fichier ou dossier requis (hors racine et ..)".into())
    }
    Ok(p)
}
pub async fn create_file(sftp:&Sftp,path:&str)->Result<()>{
    let mut f=sftp.options().write(true).create_new(true).open(mutation_path(path)?).await.map_err(err)?;
    f.set_permissions(private_permissions()).await.map_err(err)?;f.close().await.map_err(err)
}
pub async fn remove(sftp:&Sftp,path:&str)->Result<()>{
    let p=mutation_path(path)?;let mut fs=sftp.fs();
    let m=fs.symlink_metadata(p).await.map_err(err)?;
    let kind=m.file_type().ok_or("Type de fichier inconnu")?;
    if kind.is_dir(){fs.remove_dir(p).await.map_err(|e|format!("Suppression du dossier refusée (il doit être vide) : {e}"))}
    else if kind.is_file()||kind.is_symlink(){fs.remove_file(p).await.map_err(err)}
    else{Err("Ce type de fichier ne peut pas être supprimé".into())}
}
// SFTP v3 RENAME (not the OpenSSH POSIX extension): existing destinations must be refused.
async fn read_frame(reader:&mut (impl AsyncRead+Unpin))->Result<Vec<u8>>{
    let length=reader.read_u32().await.map_err(err)? as usize;
    if !(1..=1024*1024).contains(&length){return Err("Réponse SFTP invalide".into())}
    let mut packet=vec![0;length];reader.read_exact(&mut packet).await.map_err(err)?;Ok(packet)
}
async fn send_frame(writer:&mut (impl AsyncWrite+Unpin),packet:&[u8])->Result<()>{
    writer.write_u32(packet.len() as u32).await.map_err(err)?;
    writer.write_all(packet).await.map_err(err)?;writer.flush().await.map_err(err)
}
async fn rename_v3(writer:&mut (impl AsyncWrite+Unpin),reader:&mut (impl AsyncRead+Unpin),source:&str,destination:&str)->Result<()>{
    mutation_path(source)?;mutation_path(destination)?;
    if source==destination{return Err("Le fichier est déjà à cet emplacement".into())}
    send_frame(writer,&[1,0,0,0,3]).await?;
    let version=read_frame(reader).await?;
    if version.len()<5||version[0]!=2||version[1..5]!=[0,0,0,3]{return Err("Version SFTP incompatible".into())}
    let mut packet=vec![18,0,0,0,1];
    for path in [source,destination]{
        packet.extend_from_slice(&(path.len() as u32).to_be_bytes());packet.extend_from_slice(path.as_bytes());
    }
    send_frame(writer,&packet).await?;
    let status=read_frame(reader).await?;
    if status.len()<9||status[0]!=101||status[1..5]!=[0,0,0,1]{return Err("Réponse de déplacement SFTP invalide".into())}
    let code=u32::from_be_bytes(status[5..9].try_into().unwrap());
    if code==0{return Ok(())}
    Err(format!("Déplacement refusé (code SFTP {code}) : vérifiez la destination, les droits et le système de fichiers. Aucun écrasement demandé."))
}
#[derive(Serialize)]pub struct TextFile{pub text:String,pub revision:String}
const EDIT_LIMIT:usize=1024*1024;
async fn read_small(sftp:&Sftp,p:&Path)->Result<(Vec<u8>,MetaData)>{
    let m=regular(sftp,p).await?;
    if m.len().is_some_and(|n|n>EDIT_LIMIT as u64){return Err("Éditeur limité aux fichiers texte de 1 Mio".into())}
    let mut f=sftp.open(p).await.map_err(err)?;let mut v=Vec::new();
    while let Some(b)=f.read(CHUNK,BytesMut::new()).await.map_err(err)?{
        if v.len()+b.len()>EDIT_LIMIT{return Err("Fichier trop volumineux".into())}
        v.extend_from_slice(&b);
    }f.close().await.map_err(err)?;if v.contains(&0){return Err("Fichier binaire non éditable".into())}Ok((v,m))
}
fn digest(v:&[u8])->String{format!("{:x}",Sha256::digest(v))}
pub async fn read_text(sftp:&Sftp,path:&str)->Result<TextFile>{
    let (v,_)=read_small(sftp,checked(path)?).await?;
    Ok(TextFile{revision:digest(&v),text:String::from_utf8(v).map_err(|_|"Fichier non UTF-8")?})
}
async fn write_new(sftp:&Sftp,path:&Path,data:&[u8],meta:Option<MetaData>)->Result<()>{
    let mut f=sftp.options().write(true).create_new(true).open(path).await.map_err(err)?;
    f.set_permissions(private_permissions()).await.map_err(err)?;
    f.write_all(data).await.map_err(err)?;
    if let Some(m)=meta{
        let (uid,gid,mode)=(m.uid().ok_or("UID indisponible")?,m.gid().ok_or("GID indisponible")?,m.permissions().ok_or("Permissions indisponibles")?);
        f.set_metadata(MetaDataBuilder::new().id((uid,gid)).create()).await.map_err(err)?;
        f.set_permissions(mode).await.map_err(err)?;
    }
    if sftp.support_fsync(){f.sync_all().await.map_err(err)?}
    f.close().await.map_err(err)
}
#[derive(Serialize)] pub struct SavedText { pub revision:String,pub backup:String }
pub async fn save_text(sftp:&Sftp,path:&str,revision:&str,text:&str)->Result<SavedText>{
    if text.len()>EDIT_LIMIT||text.contains('\0'){return Err("Texte invalide ou trop volumineux".into())}
    if !sftp.support_posix_rename(){return Err("Le serveur ne fournit pas le renommage atomique POSIX".into())}
    let p=checked(path)?;
    let parent=Path::new(path.rsplit_once('/').map(|(parent,_)|if parent.is_empty(){"/"}else{parent}).ok_or("Chemin du fichier invalide")?);
    let (old,meta)=read_small(sftp,p).await?;
    if digest(&old)!=revision{return Err("Le fichier distant a changé ; rechargez-le avant d'enregistrer".into())}
    let mode=meta.permissions().ok_or("Permissions indisponibles")?;
    if mode.suid()||mode.sgid(){return Err("Édition des fichiers setuid/setgid refusée".into())}
    let mut random=[0u8;12];getrandom::getrandom(&mut random).map_err(err)?;
    let suffix=random.iter().map(|x|format!("{:02x}",x)).collect::<String>();
    let backup=remote_join(parent,&format!(".origami-backup-{suffix}"))?;let temp=remote_join(parent,&format!(".origami-edit-{suffix}"))?;
    write_new(sftp,&backup,&old,None).await?;
    let result=async{
        write_new(sftp,&temp,text.as_bytes(),Some(meta)).await?;
        let (current,now)=read_small(sftp,p).await?;
        if digest(&current)!=revision||now.uid()!=meta.uid()||now.gid()!=meta.gid()||now.permissions()!=meta.permissions(){return Err("Modification concurrente détectée".into())}
        sftp.fs().rename(&temp,p).await.map_err(err)
    }.await;
    if let Err(e)=result {let _=sftp.fs().remove_file(&temp).await;return Err(format!("{e} ; sauvegarde : {}",backup.display()));}
    Ok(SavedText{revision:digest(text.as_bytes()),backup:path_string(&backup)?})
}
#[cfg(all(test,unix))]
mod tests{
    use super::*;
    #[tokio::test]
    async fn real_sftp_mutations_and_no_overwrite(){
        let server="/usr/lib/openssh/sftp-server";if !Path::new(server).exists(){return}
        let dir=tempfile::tempdir().unwrap();
        let file=dir.path().join("new.txt");let destination=dir.path().join("renamed.txt");
        let child=Command::new(server).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true).spawn().unwrap();
        let conn=RemoteSftp::from_child(child).await.unwrap();
        create_file(&conn.client,file.to_str().unwrap()).await.unwrap();
        assert!(create_file(&conn.client,file.to_str().unwrap()).await.is_err());
        std::fs::write(&file,"source").unwrap();std::fs::write(&destination,"existing").unwrap();
        async fn mv(server:&str,source:&Path,dest:&Path)->Result<()> {
            let mut child=Command::new(server).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true).spawn().map_err(err)?;
            let mut stdin=child.stdin.take().unwrap();let mut stdout=child.stdout.take().unwrap();
            let result=rename_v3(&mut stdin,&mut stdout,source.to_str().unwrap(),dest.to_str().unwrap()).await;
            drop(stdin);drop(stdout);let _=child.wait().await;result
        }
        assert!(mv(server,&file,&destination).await.is_err());
        assert_eq!(std::fs::read_to_string(&destination).unwrap(),"existing");
        remove(&conn.client,destination.to_str().unwrap()).await.unwrap();
        mv(server,&file,&destination).await.unwrap();
        assert!(!file.exists());assert_eq!(std::fs::read_to_string(&destination).unwrap(),"source");
        let sub=dir.path().join("dir");mkdir(&conn.client,sub.to_str().unwrap()).await.unwrap();
        std::fs::write(sub.join("child"),"keep").unwrap();
        assert!(remove(&conn.client,sub.to_str().unwrap()).await.is_err());
        assert!(sub.join("child").exists());remove(&conn.client,sub.join("child").to_str().unwrap()).await.unwrap();
        remove(&conn.client,sub.to_str().unwrap()).await.unwrap();
        remove(&conn.client,destination.to_str().unwrap()).await.unwrap();
        assert!(remove(&conn.client,"/").await.is_err());
        conn.finish().await;
    }
    #[tokio::test]
    async fn real_sftp_protocol(){
        let server="/usr/lib/openssh/sftp-server";if !Path::new(server).exists(){return;}
        let dir=tempfile::tempdir().unwrap();
        let path=dir.path().join("test.txt");std::fs::write(&path,"original\n").unwrap();
        let local=dir.path().join("download.txt");let uploaded=dir.path().join("upload.txt");
        let child=Command::new(server).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true).spawn().unwrap();
        let remote=RemoteSftp::from_child(child).await.unwrap();
        let s=&remote.client;
        let list=list(s,dir.path().to_str().unwrap()).await.unwrap();assert!(list.entries.iter().any(|x|x.name=="test.txt"));
        let doc=read_text(s,path.to_str().unwrap()).await.unwrap();assert_eq!(doc.text,"original\n");
        assert!(save_text(s,path.to_str().unwrap(),"incorrect","test").await.is_err());
        let saved=save_text(s,path.to_str().unwrap(),&doc.revision,"modified\n").await.unwrap();
        assert_eq!(std::fs::read_to_string(&saved.backup).unwrap(),"original\n");
        assert_eq!(std::fs::read_to_string(&path).unwrap(),"modified\n");
        download(s,path.to_str().unwrap(),local.to_str().unwrap()).await.unwrap();
        upload(s,local.to_str().unwrap(),uploaded.to_str().unwrap()).await.unwrap();
        assert_eq!(std::fs::read_to_string(&uploaded).unwrap(),"modified\n");
        assert!(upload(s,local.to_str().unwrap(),uploaded.to_str().unwrap()).await.is_err());
        remote.finish().await;
    }
}
