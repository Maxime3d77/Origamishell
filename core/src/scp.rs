//! Legacy SCP wire protocol over an authenticated SSH exec channel.
//! No SFTP, no PTY, no shell interpolation of unquoted user input.
//! Single-file transfers to POSIX servers with OpenSSH scp + GNU coreutils.
use crate::{err,remote::{self,ExecStream,RemoteControl},transfer::{Direction,Progress,TransferResult},Result};
use std::{path::Path,sync::atomic::{AtomicBool,Ordering}};
use tokio::{fs,io::{AsyncRead,AsyncReadExt,AsyncWriteExt,BufReader}};
const MAX_BYTES:u64=1_099_511_627_776;
const CHUNK:usize=64*1024;
const DONE:&str="ORIGAMISHELL_SCP_OK";
const UPLOAD:&str=r#"dest=$1
expected=$2
case "$dest" in /*) ;; *) exit 1;; esac
case "$expected" in ''|*[!0-9]*) exit 1;; esac
if [ -e "$dest" ] || [ -L "$dest" ]; then printf '\001Destination deja existante\n'; exit 1; fi
dir=${dest%/*}
[ -n "$dir" ] || dir=/
umask 077
stage=$(mktemp -d -- "$dir/.origamishell-scp.XXXXXXXXXX") || { printf '\001Creation impossible (droits, quota ou repertoire)\n'; exit 1; }
tmp="$stage/${dest##*/}"
trap 'rm -f -- "$tmp"; rmdir -- "$stage"' EXIT
trap 'exit 1' HUP INT TERM
scp -t "$stage" || exit 1
# EOF without a file is not success, including for a zero-byte upload.
if [ ! -f "$tmp" ] || [ -L "$tmp" ] || [ "$(stat -c %s -- "$tmp")" != "$expected" ]; then printf '\001Fichier SCP incomplet\n'; exit 1; fi
# Hard-link within the same filesystem: atomic, no overwrite even with a race.
ln -T -- "$tmp" "$dest" || { printf '\001Publication impossible (destination existante ou lien physique indisponible)\n'; exit 1; }
printf 'ORIGAMISHELL_SCP_OK\n'
"#;
const DOWNLOAD:&str=r#"src=$1
if [ ! -f "$src" ] || [ -L "$src" ]; then printf '\001Fichier regulier inaccessible ou lien refuse\n'; exit 1; fi
scp -f "$src" || exit 1
printf 'ORIGAMISHELL_SCP_OK\n'
"#;
fn shell_quote(s:&str)->String{format!("'{}'",s.replace('\'',"'\\''"))}
fn remote_name(path:&str)->Result<&str>{
    remote::checked(path)?;
    if !path.starts_with('/')||path.ends_with('/'){return Err("Chemin distant absolu d’un fichier requis.".into())}
    let name=path.rsplit('/').next().unwrap_or("");
    if name.is_empty()||matches!(name,"."|"..")||name.contains('\\'){return Err("Nom de fichier SCP invalide.".into())}
    Ok(name)
}
fn command(direction:Direction,path:&str,size:Option<u64>)->Result<String>{
    remote_name(path)?;
    if direction==Direction::Upload{
        let size=size.filter(|n|*n<=MAX_BYTES).ok_or("Taille SCP invalide")?;
        Ok(format!("sh -c {} sh {} {}",shell_quote(UPLOAD),shell_quote(path),size))
    }else{
        Ok(format!("sh -c {} sh {}",shell_quote(DOWNLOAD),shell_quote(path)))
    }
}
fn local_path(path:&str)->Result<&Path>{
    let p=remote::checked(path)?;
    crate::platform::validate_local_path(p)?;
    if p.file_name().is_none(){return Err("Chemin local de fichier requis.".into())}
    Ok(p)
}
fn cancelled(flag:&AtomicBool)->Result<()>{
    if flag.load(Ordering::Relaxed){Err("Transfert SCP annulé.".into())}else{Ok(())}
}
async fn line(r:&mut (impl AsyncRead+Unpin),max:usize)->Result<String>{
    let mut bytes=Vec::new();
    loop{
        let b=r.read_u8().await.map_err(|_|"Canal SCP fermé avant la réponse attendue")?;
        if b==b'\n'{break}
        if bytes.len()>=max{return Err("Réponse SCP trop longue".into())}
        bytes.push(b);
    }
    String::from_utf8(bytes).map_err(|_|"Réponse SCP non UTF-8".into())
}
async fn protocol_error(r:&mut (impl AsyncRead+Unpin))->String{
    let msg=line(r,8192).await.unwrap_or_else(|_|"Erreur distante non détaillée".into());
    format!("SCP : {}",msg.chars().filter(|c|!c.is_control()).take(300).collect::<String>())
}
async fn ack(r:&mut (impl AsyncRead+Unpin))->Result<()>{
    match r.read_u8().await.map_err(|_|"SCP : le serveur a fermé le canal. Vérifiez scp et le shell distant.")?{
        0=>Ok(()),1|2=>Err(protocol_error(r).await),_=>Err("Réponse SCP inattendue (sortie parasite du shell ou protocole non disponible).".into())
    }
}
async fn finish(r:&mut (impl AsyncRead+Unpin))->Result<()>{
    let b=r.read_u8().await.map_err(|_|"SCP : confirmation finale absente ; vérifiez la destination.")?;
    if b==1||b==2{return Err(protocol_error(r).await)}
    let rest=line(r,256).await?;
    if b!=DONE.as_bytes()[0]||rest.as_str()!=&DONE[1..]{return Err("SCP : confirmation finale inattendue ; vérifiez la destination.".into())}
    Ok(())
}
fn header(text:&str,name:&str)->Result<u64>{
    let mut fields=text.splitn(3,' ');
    let mode=fields.next().unwrap_or("");
    let n=fields.next().unwrap_or("");
    let filename=fields.next().unwrap_or("");
    if mode.len()!=4||!mode.bytes().all(|b|matches!(b,b'0'..=b'7'))||n.is_empty()||!n.bytes().all(|b|b.is_ascii_digit())||filename!=name||filename.chars().any(|c|c.is_control()){
        return Err("En-tête SCP invalide ou nom distant inattendu.".into())
    }
    let n=n.parse::<u64>().map_err(err)?;
    if n>MAX_BYTES{return Err("Fichier SCP trop volumineux (limite 1 Tio).".into())}
    Ok(n)
}
fn emit_progress(emit:&mut impl FnMut(Progress),name:&str,bytes:u64,total:u64,done:bool){
    emit(Progress{phase:"copying",current:name.into(),bytes,total_bytes:total,done:if done{1}else{0},total_items:1})
}
async fn upload(stream:&mut ExecStream,mut file:fs::File,name:&str,size:u64,flag:&AtomicBool,mut emit:impl FnMut(Progress))->Result<TransferResult>{
    let mut r=BufReader::new(&mut stream.reader);let mut w=stream.writer.take().ok_or("Canal SCP déjà utilisé")?;
    ack(&mut r).await?;
    w.write_all(format!("C0600 {size} {name}\n").as_bytes()).await.map_err(err)?;
    w.flush().await.map_err(err)?;ack(&mut r).await?;
    let mut bytes=0;let mut buf=vec![0u8;CHUNK];
    while bytes<size{
        cancelled(flag)?;
        let n=(size-bytes).min(CHUNK as u64) as usize;
        file.read_exact(&mut buf[..n]).await.map_err(|_|"Fichier local modifié ou tronqué pendant le transfert")?;
        w.write_all(&buf[..n]).await.map_err(err)?;
        bytes+=n as u64;emit_progress(&mut emit,name,bytes,size,false);
    }
    if file.read(&mut buf[..1]).await.map_err(err)?!=0{return Err("Le fichier local a grandi pendant le transfert.".into())}
    cancelled(flag)?;
    w.write_all(&[0]).await.map_err(err)?;w.flush().await.map_err(err)?;ack(&mut r).await?;
    // The receiver publishes only after EOF and a successful SCP exit.
    w.shutdown().await.map_err(err)?;drop(w);finish(&mut r).await?;
    emit_progress(&mut emit,name,size,size,true);
    Ok(TransferResult{bytes:size,items:1})
}
async fn download(stream:&mut ExecStream,dest:&Path,name:&str,flag:&AtomicBool,mut emit:impl FnMut(Progress))->Result<TransferResult>{
    let mut r=BufReader::new(&mut stream.reader);let mut w=stream.writer.take().ok_or("Canal SCP déjà utilisé")?;
    w.write_all(&[0]).await.map_err(err)?;w.flush().await.map_err(err)?;
    match r.read_u8().await.map_err(|_|"SCP : le serveur a fermé le canal")?{
        b'C'=>{},1|2=>return Err(protocol_error(&mut r).await),_=>return Err("Seuls les fichiers individuels SCP sont pris en charge.".into())
    }
    let size=header(&line(&mut r,8192).await?,name)?;
    // The untrusted remote header cannot choose any local path or permissions.
    let parent=dest.parent().ok_or("Dossier local invalide")?;
    let tmp=tempfile::Builder::new().prefix(".origamishell-scp-").tempfile_in(parent).map_err(err)?;
    let mut file=fs::File::from_std(tmp.reopen().map_err(err)?);
    w.write_all(&[0]).await.map_err(err)?;w.flush().await.map_err(err)?;
    let mut bytes=0;let mut buf=vec![0u8;CHUNK];
    while bytes<size{
        cancelled(flag)?;
        let n=(size-bytes).min(CHUNK as u64) as usize;
        r.read_exact(&mut buf[..n]).await.map_err(|_|"Fichier SCP distant tronqué")?;
        file.write_all(&buf[..n]).await.map_err(err)?;
        bytes+=n as u64;emit_progress(&mut emit,name,bytes,size,false);
    }
    ack(&mut r).await?;
    w.write_all(&[0]).await.map_err(err)?;w.flush().await.map_err(err)?;
    w.shutdown().await.map_err(err)?;drop(w);finish(&mut r).await?;
    file.sync_all().await.map_err(err)?;drop(file);cancelled(flag)?;
    tmp.persist_noclobber(dest).map_err(|e|format!("Destination locale non publiée (déjà existante ou non accessible) : {}",e.error))?;
    emit_progress(&mut emit,name,size,size,true);
    Ok(TransferResult{bytes:size,items:1})
}
// Directory uploads use independent legacy SCP file channels, never SFTP.
async fn upload_directory(control:&RemoteControl,src:&Path,dest:&str,flag:&AtomicBool,mut emit:impl FnMut(Progress))->Result<TransferResult>{
    remote_name(dest)?;
    let mut pending=vec![(src.to_path_buf(),dest.to_owned(),0usize)];
    let mut entries=Vec::new();let mut total=0u64;
    while let Some((local,remote,depth))=pending.pop(){
        cancelled(flag)?;
        if depth>64||entries.len()+pending.len()>10000{return Err("Arborescence SCP trop grande".into())}
        remote_name(&remote)?;
        let m=fs::symlink_metadata(&local).await.map_err(err)?;
        if crate::platform::local_reparse_point(&m){return Err("Lien symbolique ou point de jonction SCP refusé".into())}
        if m.is_dir(){
            let mut children=fs::read_dir(&local).await.map_err(err)?;
            while let Some(child)=children.next_entry().await.map_err(err)?{
                let name=child.file_name().into_string().map_err(|_|"Nom local non UTF-8")?;
                let target=format!("{remote}/{name}");remote_name(&target)?;
                pending.push((child.path(),target,depth+1));
                if pending.len()+entries.len()>10000{return Err("Trop de fichiers SCP".into())}
            }
        }else if m.is_file(){
            total=total.checked_add(m.len()).filter(|n|*n<=MAX_BYTES).ok_or("Taille totale SCP excessive")?;
        }else{return Err("Type de fichier SCP non pris en charge".into())}
        entries.push((local,remote,m.is_dir(),m.len()));
    }
    let count=entries.len();let mut bytes=0u64;
    for (index,(local,remote,is_dir,size)) in entries.into_iter().enumerate(){
        cancelled(flag)?;
        let m=fs::symlink_metadata(&local).await.map_err(err)?;
        if crate::platform::local_reparse_point(&m)||m.is_dir()!=is_dir||(!is_dir&&(!m.is_file()||m.len()!=size)){return Err("Source SCP modifiée".into())}
        if is_dir{
            let result=control.exec(&format!("umask 077; mkdir -- {}",shell_quote(&remote))).await?;
            if result.code!=Some(0){return Err(format!("Création SCP impossible : {remote}. Les éléments déjà transférés sont conservés."))}
        }else{
            let file=fs::File::open(&local).await.map_err(err)?;
            let mut stream=control.exec_stream(&command(Direction::Upload,&remote,Some(size))?).await?;
            upload(&mut stream,file,remote_name(&remote)?,size,flag,|p|emit(Progress{phase:"copying",current:remote.clone(),bytes:bytes+p.bytes,total_bytes:total,done:index as _,total_items:count as _})).await?;
            bytes+=size;
        }
        emit(Progress{phase:"copying",current:remote,bytes,total_bytes:total,done:(index+1) as _,total_items:count as _});
    }
    Ok(TransferResult{bytes,items:count as _})
}
// Validate the complete remote manifest before creating any local entries.
fn manifest(text:&str,dest:&Path)->Result<Vec<(String,std::path::PathBuf,bool,u64)>>{
    let mut fields=text.split('\0').collect::<Vec<_>>();
    if fields.pop()!=Some("")||fields.len()%3!=0||fields.len()/3>10000{return Err("Manifest SCP invalide".into())}
    let mut seen=std::collections::HashSet::new();let mut dirs=std::collections::HashSet::new();
    let mut entries=Vec::new();let mut total=0u64;
    for row in fields.chunks_exact(3){
        let rel=row[2];let directory=row[0]=="d";
        if !directory&&row[0]!="f"{return Err("Lien ou fichier spécial distant refusé".into())}
        let mut local=dest.to_path_buf();
        if rel!="."{
            let parts=rel.split('/').collect::<Vec<_>>();
            if parts.len()>64||parts.iter().any(|n|n.is_empty()||matches!(*n,"."|"..")||n.contains('\\')||n.chars().any(char::is_control)){return Err("Nom distant SCP dangereux".into())}
            for part in parts{local.push(part);}
            let parent=rel.rsplit_once('/').map(|(p,_)|p).unwrap_or(".");
            if !dirs.contains(parent){return Err("Parent SCP absent".into())}
        }else if !directory||!entries.is_empty(){return Err("Racine SCP invalide".into())}
        crate::platform::validate_local_path(&local)?;
        let key=if cfg!(windows){local.to_string_lossy().to_lowercase()}else{local.to_string_lossy().into_owned()};
        if !seen.insert(key){return Err("Collision de noms SCP".into())}
        let size=if directory{0}else{row[1].parse::<u64>().map_err(err)?};
        total=total.checked_add(size).filter(|n|*n<=MAX_BYTES).ok_or("Taille totale SCP excessive")?;
        if directory{dirs.insert(rel);}
        entries.push((rel.to_owned(),local,directory,size));
    }
    if entries.is_empty(){return Err("Manifest SCP vide".into())}
    Ok(entries)
}
async fn download_directory(control:&RemoteControl,source:&str,dest:&Path,flag:&AtomicBool,mut emit:impl FnMut(Progress))->Result<TransferResult>{
    let cmd=format!("LC_ALL=C; p={}; [ -d \"$p\" ] && [ ! -L \"$p\" ] && cd \"$p\" && find . -printf '%y\\0%s\\0%P\\0'",shell_quote(source));
    let result=control.exec(&cmd).await?;
    if result.code!=Some(0){return Err("Inventaire SCP distant impossible (GNU find requis)".into())}
    // GNU find emits an empty relative path for the root.
    let root_end=result.stdout.find("\0\0").ok_or("Racine SCP absente")?;
    let mut raw=result.stdout;raw.insert(root_end+1,'.');
    let entries=manifest(&raw,dest)?;
    let total=entries.iter().map(|e|e.3).sum::<u64>();let count=entries.len();let mut bytes=0u64;
    for (index,(rel,local,directory,size)) in entries.into_iter().enumerate(){
        cancelled(flag)?;
        if directory{fs::create_dir(&local).await.map_err(err)?;}
        else{
            let remote=format!("{source}/{rel}");
            let mut stream=control.exec_stream(&command(Direction::Download,&remote,None)?).await?;
            let result=download(&mut stream,&local,remote_name(&remote)?,flag,|p|emit(Progress{phase:"copying",current:remote.clone(),bytes:bytes+p.bytes,total_bytes:total,done:index as _,total_items:count as _})).await?;
            if result.bytes!=size{return Err("Taille distante modifiée pendant le SCP".into())}
            bytes+=result.bytes;
        }
        emit(Progress{phase:"copying",current:rel,bytes,total_bytes:total,done:(index+1) as _,total_items:count as _});
    }
    Ok(TransferResult{bytes,items:count as _})
}
pub async fn transfer(control:&RemoteControl,direction:Direction,source:&str,dest:&str,flag:&AtomicBool,mut emit:impl FnMut(Progress))->Result<TransferResult>{
    cancelled(flag)?;
    match direction{
        Direction::Upload=>{
            let src=local_path(source)?;let name=remote_name(dest)?;
            let m=fs::symlink_metadata(src).await.map_err(err)?;
            if m.is_dir()&&!crate::platform::local_reparse_point(&m){return upload_directory(control,src,dest,flag,&mut emit).await;}
            if !m.is_file()||crate::platform::local_reparse_point(&m)||m.len()>MAX_BYTES{return Err("SCP : fichier local régulier requis (sans lien, maximum 1 Tio).".into())}
            let file=fs::File::open(src).await.map_err(err)?;
            if file.metadata().await.map_err(err)?.len()!=m.len(){return Err("Fichier local modifié.".into())}
            let mut stream=control.exec_stream(&command(direction,dest,Some(m.len()))?).await?;
            upload(&mut stream,file,name,m.len(),flag,&mut emit).await
        }
        Direction::Download=>{
            let name=remote_name(source)?;let dst=local_path(dest)?;
            match fs::symlink_metadata(dst).await{Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},Ok(_)=>return Err("Destination locale déjà existante.".into()),Err(e)=>return Err(err(e))}
            let kind=control.exec(&format!("p={}; if [ -L \"$p\" ]; then exit 1; elif [ -d \"$p\" ]; then printf d; elif [ -f \"$p\" ]; then printf f; else exit 1; fi",shell_quote(source))).await?;
            if kind.code!=Some(0){return Err("Source SCP inaccessible ou lien refusé".into())}
            if kind.stdout=="d"{return download_directory(control,source,dst,flag,&mut emit).await;}
            if kind.stdout!="f"{return Err("Type SCP distant inattendu".into())}
            let mut stream=control.exec_stream(&command(direction,source,None)?).await?;
            download(&mut stream,dst,name,flag,&mut emit).await
        }
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn scp_header_and_command_validation(){
        assert_eq!(header("0644 12 a b.txt","a b.txt").unwrap(),12);
        for bad in ["0644 12 ../a.txt","0644 12 other.txt","0644 -1 a.txt","0644 99999999999999999 a.txt","0778 12 a.txt"]{assert!(header(bad,"a.txt").is_err())}
        assert!(command(Direction::Upload,"relative",Some(0)).is_err());
        assert!(command(Direction::Upload,"/tmp/a\nb",Some(0)).is_err());
        assert_eq!(shell_quote("a'b"),"'a'\\''b'");
    }
    #[cfg(unix)]
    #[tokio::test]
    async fn actual_legacy_scp_without_sftp(){
        use std::process::Stdio;
        if !Path::new("/usr/bin/scp").exists(){return}
        let dir=tempfile::tempdir().unwrap();
        let data=vec![0x5a;100_003];
        let local=dir.path().join("local");let remote=dir.path().join("remote ' ;.txt");let back=dir.path().join("back");
        fs::write(&local,&data).await.unwrap();
        let path=remote.to_str().unwrap();
        let open=|direction| ExecStream::from_child(tokio::process::Command::new("sh").arg("-c").arg(command(direction,path,Some(data.len() as u64)).unwrap()).kill_on_drop(true).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap()).unwrap();
        let flag=AtomicBool::new(false);
        let mut stream=open(Direction::Upload);
        let file=fs::File::open(&local).await.unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(10),upload(&mut stream,file,remote_name(path).unwrap(),data.len() as u64,&flag,|_|{})).await.unwrap().unwrap();
        assert_eq!(fs::read(&remote).await.unwrap(),data);
        let mut stream=open(Direction::Download);
        tokio::time::timeout(std::time::Duration::from_secs(10),download(&mut stream,&back,remote_name(path).unwrap(),&flag,|_|{})).await.unwrap().unwrap();
        assert_eq!(fs::read(&back).await.unwrap(),data);
        let mut duplicate=open(Direction::Upload);
        assert!(upload(&mut duplicate,fs::File::open(&local).await.unwrap(),remote_name(path).unwrap(),data.len() as u64,&flag,|_|{}).await.is_err());
        assert_eq!(fs::read(&remote).await.unwrap(),data);
        // An EOF before any header must never publish an empty file.
        let empty=dir.path().join("cancelled");
        let child=tokio::process::Command::new("sh").arg("-c").arg(command(Direction::Upload,empty.to_str().unwrap(),Some(0)).unwrap()).kill_on_drop(true).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
        let mut stream=ExecStream::from_child(child).unwrap();
        let mut r=BufReader::new(&mut stream.reader);
        ack(&mut r).await.unwrap();let mut w=stream.writer.take().unwrap();w.shutdown().await.unwrap();drop(w);
        assert!(finish(&mut r).await.is_err());
        assert!(!empty.exists());
    }
}
