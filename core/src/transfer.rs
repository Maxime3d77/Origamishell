//! Local/distant transfer planning and copying. Never merge into existing destinations.
use crate::{err, Result, remote::{self,Directory,Entry}};
use bytes::BytesMut;
use openssh_sftp_client::{Sftp,metadata::Permissions};
use serde::{Deserialize,Serialize};
use std::{path::{Path,PathBuf},sync::atomic::{AtomicBool,Ordering},time::{Instant,Duration}};
use tokio::{fs,io::{AsyncReadExt,AsyncWriteExt}};
const MAX_ITEMS:usize=10_000;
const MAX_DEPTH:usize=64;
const CHUNK:u32=32_768;

fn absolute(s:&str)->Result<&Path>{
    let p=remote::checked(s)?;
    crate::platform::validate_local_path(p)?;
    Ok(p)
}
fn local_path(s:&str)->Result<PathBuf>{
    if s=="."||s=="~"{return crate::platform::home().ok_or("Dossier personnel indisponible".into())}
    Ok(absolute(s)?.to_owned())
}
pub async fn local_list(path:&str)->Result<Directory>{
    let base=fs::canonicalize(local_path(path)?).await.map_err(err)?;
    let mut iter=fs::read_dir(&base).await.map_err(err)?;
    let mut entries=Vec::new();let mut omitted=0;
    while let Some(e)=iter.next_entry().await.map_err(err)?{
        let name=match remote::path_string(Path::new(&e.file_name())){Ok(n)=>n,Err(_)=>{omitted+=1;continue}};
        let m=fs::symlink_metadata(e.path()).await.map_err(err)?;let t=m.file_type();
        let kind=if crate::platform::local_reparse_point(&m){"symlink"}else if t.is_dir(){"directory"}else if t.is_file(){"file"}else if t.is_symlink(){"symlink"}else{"other"};
        entries.push(Entry{name,path:crate::platform::local_path_string(&e.path())?,kind:kind.into(),size:Some(m.len()),permissions:crate::platform::local_permissions(&m)});
        if entries.len()>=20_000{return Err("Répertoire de plus de 20 000 entrées".into())}
    }
    entries.sort_by(|a,b|(a.kind!="directory",&a.name).cmp(&(b.kind!="directory",&b.name)));
    Ok(Directory{path:crate::platform::local_path_string(&base)?,entries,omitted})
}
/// Resolve native file-drop paths without following symlinks or reparse points.
pub async fn local_drop_entries(paths:Vec<String>)->Result<Vec<Entry>>{
    if paths.is_empty()||paths.len()>128{return Err("Déposez entre 1 et 128 éléments à la fois.".into())}
    let mut entries=Vec::new();let mut names=std::collections::HashSet::new();
    for path in paths{
        let p=absolute(&path)?;
        let name=remote::path_string(Path::new(p.file_name().ok_or("La racine d’un lecteur ne peut pas être transférée.")?))?;
        let _=remote::remote_join(Path::new("/"),&name)?;
        if !names.insert(name.clone()){return Err(format!("Deux éléments portent le même nom : {name}."))}
        let m=fs::symlink_metadata(p).await.map_err(err)?;
        if m.file_type().is_symlink()||crate::platform::local_reparse_point(&m)||(!m.is_file()&&!m.is_dir()){return Err(format!("Élément non transférable : {name} (lien ou type spécial)."))}
        entries.push(Entry{name,path:crate::platform::local_path_string(p)?,kind:(if m.is_dir(){"directory"}else{"file"}).into(),size:Some(m.len()),permissions:crate::platform::local_permissions(&m)});
    }
    Ok(entries)
}
/// Ask the exact authenticated SFTP channel to create a uniquely named empty
/// probe, then remove it. POSIX mode bits alone cannot account for ACLs.
pub async fn check_upload_directory(sftp:&Sftp,path:&str)->Result<()> {
    if !path.starts_with('/'){return Err("Répertoire distant absolu requis.".into())}
    let mut fs=sftp.fs();let dir=fs.canonicalize(remote::checked(path)?).await.map_err(err)?;
    let mut id=[0u8;16];getrandom::getrandom(&mut id).map_err(err)?;
    let name=format!(".origamishell-write-test-{}",id.iter().map(|b|format!("{b:02x}")).collect::<String>());
    let probe=remote::remote_join(&dir,&name)?;
    let mut file=sftp.options().write(true).create_new(true).open(&probe).await.map_err(|e|format!("Écriture impossible dans {path} (droits, quota ou système de fichiers) : {e}"))?;
    let closed=file.close().await.map_err(err);
    let removed=fs.remove_file(&probe).await.map_err(|e|format!("Impossible de supprimer le fichier de test {} : {e}. Transfert annulé.",probe.display()));
    removed?;closed
}
pub async fn local_mkdir(path:&str)->Result<()>{
    crate::platform::private_mkdir(absolute(path)?).await.map_err(err)
}
#[derive(Clone,Copy,Debug,Deserialize,PartialEq)]
#[serde(rename_all="lowercase")]
pub enum Direction{Upload,Download}
#[derive(Clone,Serialize,Debug)]
#[serde(rename_all="camelCase")]
pub struct Progress{
    pub phase:&'static str,pub current:String,pub bytes:u64,pub total_bytes:u64,
    pub done:usize,pub total_items:usize,
}
#[derive(Serialize,Debug)]
#[serde(rename_all="camelCase")]
pub struct TransferResult{pub bytes:u64,pub items:usize}
struct Planned{source:PathBuf,dest:PathBuf,dir:bool,size:u64}
fn check_cancel(cancel:&AtomicBool)->Result<()>{
    if cancel.load(Ordering::Relaxed){Err("Transfert annulé ; conservez ou supprimez les éléments partiels après vérification.".into())}else{Ok(())}
}
fn safe_child(base:&Path,name:&str,local:bool)->Result<PathBuf>{
    if !local{return remote::remote_join(base,name)}
    #[cfg(windows)] if !crate::platform::safe_local_name(name){return Err("Nom incompatible avec Windows".into())}
    if name.is_empty()||name=="."||name==".."||name.contains('/')||name.chars().any(|c|c.is_control()){return Err("Nom de fichier non pris en charge".into())}
    Ok(base.join(name))
}
fn unsupported(p:&Path)->String{format!("Lien symbolique ou type de fichier non pris en charge : {}",p.display())}
async fn plan(sftp:&Sftp,direction:Direction,source:&Path,dest:&Path,cancel:&AtomicBool)->Result<(Vec<Planned>,u64)>{
    let mut pending=vec![(source.to_owned(),dest.to_owned(),0usize)];
    let mut out=Vec::new();let mut total=0u64;
    while let Some((src,dst,depth))=pending.pop(){
        check_cancel(cancel)?;
        if depth>MAX_DEPTH||out.len()+pending.len()>=MAX_ITEMS{return Err("Arborescence limitée à 10 000 éléments et 64 niveaux par transfert".into())}
        // lstat on both sides: no symlinks or special files in recursive transfers.
        let (is_dir,size)=match direction{
            Direction::Upload=>{let m=fs::symlink_metadata(&src).await.map_err(err)?;if crate::platform::local_reparse_point(&m){return Err(unsupported(&src))}if m.is_dir(){(true,0)}else if m.is_file(){(false,m.len())}else{return Err(unsupported(&src))}},
            Direction::Download=>{let m=sftp.fs().symlink_metadata(&src).await.map_err(err)?;let t=m.file_type().ok_or_else(||unsupported(&src))?;if t.is_dir(){(true,0)}else if t.is_file(){(false,m.len().ok_or("Taille distante indisponible")?)}else{return Err(unsupported(&src))}},
        };
        if is_dir{
            let d=match direction{Direction::Upload=>local_list(&remote::path_string(&src)?).await?,Direction::Download=>remote::list(sftp,&remote::path_string(&src)?).await?};
            if d.omitted>0{return Err("Un dossier contient des noms non pris en charge : aucun transfert démarré".into())}
            if out.len()+pending.len()+d.entries.len()+1>MAX_ITEMS{return Err("Limite de 10 000 éléments atteinte".into())}
            for e in d.entries.into_iter().rev(){pending.push((safe_child(&src,&e.name,direction==Direction::Upload)?,safe_child(&dst,&e.name,direction==Direction::Download)?,depth+1))}
        }
        total=total.checked_add(size).ok_or("Taille totale trop importante")?;
        out.push(Planned{source:src,dest:dst,dir:is_dir,size});
    }
    Ok((out,total))
}
async fn copy_file(sftp:&Sftp,dir:Direction,p:&Planned,cancel:&AtomicBool,mut tick:impl FnMut(u64))->Result<u64>{
    check_cancel(cancel)?;
    let mut nbytes=0u64;
    match dir{
        Direction::Upload=>{
            let m=fs::symlink_metadata(&p.source).await.map_err(err)?;
            if crate::platform::local_reparse_point(&m)||!m.is_file()||m.len()!=p.size{return Err("Le fichier local a changé depuis la préparation".into())}
            let mut f=fs::File::open(&p.source).await.map_err(err)?;
            let fm=f.metadata().await.map_err(err)?;
            if !fm.is_file()||fm.len()!=p.size{return Err("Le fichier local a changé".into())}
            let mut rf=sftp.options().write(true).create_new(true).open(&p.dest).await.map_err(err)?;
            rf.set_permissions(remote::private_permissions()).await.map_err(err)?;
            let mut b=[0u8;CHUNK as usize];
            loop{
                check_cancel(cancel)?;
                let n=f.read(&mut b).await.map_err(err)?;if n==0{break;}
                if nbytes+n as u64>p.size{return Err("La taille du fichier source a changé".into())}
                rf.write_all(&b[..n]).await.map_err(err)?;nbytes+=n as u64;tick(nbytes);
            }
            if sftp.support_fsync(){rf.sync_all().await.map_err(err)?;}
            rf.close().await.map_err(err)?;
        }
        Direction::Download=>{
            let m=remote::regular(sftp,&p.source).await?;
            if m.len()!=Some(p.size){return Err("Le fichier distant a changé depuis la préparation".into())}
            let mut rf=sftp.open(&p.source).await.map_err(err)?;
            let mut f=crate::platform::private_async_open(&p.dest).await.map_err(err)?;
            loop{
                check_cancel(cancel)?;
                let Some(b)=rf.read(CHUNK,BytesMut::new()).await.map_err(err)? else{break;};
                if nbytes+b.len() as u64>p.size{return Err("La taille du fichier source a changé".into())}
                f.write_all(&b).await.map_err(err)?;nbytes+=b.len() as u64;tick(nbytes);
            }
            f.sync_all().await.map_err(err)?;rf.close().await.map_err(err)?;
        }
    }
    if nbytes!=p.size{return Err("La taille du fichier source a changé".into())}
    Ok(nbytes)
}
/// Explicit, single-file resume. Compare every existing byte with the source
/// before appending. Never truncate and never silently accept a mismatched prefix.
pub async fn resume_file(sftp:&Sftp,direction:Direction,source:&str,dest:&str,cancel:&AtomicBool,mut emit:impl FnMut(Progress))->Result<TransferResult>{
    use sha2::{Digest,Sha256};
    use tokio::io::AsyncSeekExt;
    use std::io::SeekFrom;
    let remote_path=if direction==Direction::Upload{dest}else{source};
    if !remote_path.starts_with('/'){return Err("Chemin distant absolu requis".into())}
    let remote_path=remote::checked(remote_path)?;
    let local_path=absolute(if direction==Direction::Upload{source}else{dest})?;
    if remote_path.file_name().is_none()||local_path.file_name().is_none(){return Err("Fichier régulier requis".into())}
    let lm=fs::symlink_metadata(local_path).await.map_err(err)?;
    if crate::platform::local_reparse_point(&lm)||!lm.is_file(){return Err("Fichier local régulier requis (sans lien symbolique)".into())}
    let rm=remote::regular(sftp,remote_path).await?;
    let remote_size=rm.len().ok_or("Taille distante indisponible")?;
    let (total,offset)=if direction==Direction::Upload{(lm.len(),remote_size)}else{(remote_size,lm.len())};
    if offset>total{return Err("Le fichier de destination est plus grand que la source : reprise refusée".into())}
    let mut local=if direction==Direction::Upload{fs::File::open(local_path).await.map_err(err)?}else{
        fs::OpenOptions::new().read(true).append(true).open(local_path).await.map_err(err)?
    };
    let mut remote=if direction==Direction::Upload{sftp.options().read(true).append(true).open(remote_path).await.map_err(err)?}else{sftp.open(remote_path).await.map_err(err)?};
    if local.metadata().await.map_err(err)?.len()!=lm.len()||remote.metadata().await.map_err(err)?.len()!=Some(remote_size){return Err("Un fichier a changé durant l’ouverture".into())}
    // Check paths again after opening; no named link may be resumed.
    let m=fs::symlink_metadata(local_path).await.map_err(err)?;
    if crate::platform::local_reparse_point(&m)||!m.is_file()||m.len()!=lm.len(){return Err("Fichier local modifié".into())}
    remote::regular(sftp,remote_path).await?;
    let mut compared=0u64;let mut digest=Sha256::new();let mut last=Instant::now();
    emit(Progress{phase:"verifying",current:source.into(),bytes:0,total_bytes:total,done:0,total_items:1});
    while compared<offset{
        check_cancel(cancel)?;
        let n=(offset-compared).min(CHUNK as u64) as u32;
        let bytes=remote.read(n,BytesMut::new()).await.map_err(err)?.ok_or("Préfixe distant incomplet")?;
        if bytes.is_empty()||bytes.len()>n as usize{return Err("Lecture SFTP invalide".into())}
        let mut buf=vec![0u8;bytes.len()];local.read_exact(&mut buf).await.map_err(err)?;
        if buf.as_slice()!=&bytes[..]{return Err("Le fichier partiel ne correspond pas au début de la source. Aucune écriture effectuée.".into())}
        digest.update(&buf);compared+=bytes.len() as u64;
        if last.elapsed()>=Duration::from_millis(150)||compared==offset{emit(Progress{phase:"verifying",current:source.into(),bytes:compared,total_bytes:total,done:0,total_items:1});last=Instant::now();}
    }
    if local.metadata().await.map_err(err)?.len()!=lm.len()||remote.metadata().await.map_err(err)?.len()!=Some(remote_size){return Err("Un fichier a changé pendant la vérification".into())}
    let mut written=offset;
    emit(Progress{phase:"copying",current:source.into(),bytes:written,total_bytes:total,done:0,total_items:1});
    while written<total{
        check_cancel(cancel)?;
        let n=(total-written).min(CHUNK as u64) as u32;
        match direction{
            Direction::Upload=>{
                let mut buf=vec![0u8;n as usize];local.read_exact(&mut buf).await.map_err(err)?;
                remote.write_all(&buf).await.map_err(err)?;digest.update(&buf);written+=u64::from(n);
            }
            Direction::Download=>{
                let buf=remote.read(n,BytesMut::new()).await.map_err(err)?.ok_or("Source distante interrompue")?;
                if buf.is_empty()||buf.len()>n as usize{return Err("Lecture SFTP invalide".into())}
                local.write_all(&buf).await.map_err(err)?;digest.update(&buf);written+=buf.len() as u64;
            }
        }
        if last.elapsed()>=Duration::from_millis(150)||written==total{emit(Progress{phase:"copying",current:source.into(),bytes:written,total_bytes:total,done:0,total_items:1});last=Instant::now();}
    }
    if direction==Direction::Upload&&sftp.support_fsync(){remote.sync_all().await.map_err(err)?;}
    if direction==Direction::Download{local.sync_all().await.map_err(err)?;}
    if local.metadata().await.map_err(err)?.len()!=total||remote.metadata().await.map_err(err)?.len()!=Some(total){return Err("Taille finale inattendue ; vérifiez le fichier partiel".into())}
    // Verify the completed destination independently, on the same open handle.
    let expected=digest.finalize();let mut actual=Sha256::new();let mut verified=0u64;
    emit(Progress{phase:"validating",current:source.into(),bytes:0,total_bytes:total,done:0,total_items:1});
    match direction{Direction::Upload=>{remote.seek(SeekFrom::Start(0)).await.map_err(err)?;},Direction::Download=>{local.seek(SeekFrom::Start(0)).await.map_err(err)?;}}
    while verified<total{
        check_cancel(cancel)?;
        let n=(total-verified).min(CHUNK as u64) as u32;
        match direction{
            Direction::Upload=>{let b=remote.read(n,BytesMut::new()).await.map_err(err)?.ok_or("Destination distante incomplète")?;if b.is_empty()||b.len()>n as usize{return Err("Lecture SFTP invalide".into())}actual.update(&b);verified+=b.len() as u64;}
            Direction::Download=>{let mut b=vec![0u8;n as usize];local.read_exact(&mut b).await.map_err(err)?;actual.update(&b);verified+=u64::from(n);}
        }
        if last.elapsed()>=Duration::from_millis(150)||verified==total{emit(Progress{phase:"validating",current:source.into(),bytes:verified,total_bytes:total,done:0,total_items:1});last=Instant::now();}
    }
    if direction==Direction::Upload&&lm.modified().ok()!=local.metadata().await.map_err(err)?.modified().ok(){return Err("La source locale a été modifiée pendant la reprise".into())}
    if actual.finalize()!=expected||local.metadata().await.map_err(err)?.len()!=total||remote.metadata().await.map_err(err)?.len()!=Some(total){return Err("Vérification finale SHA-256 échouée ; ne considérez pas le transfert comme terminé".into())}
    remote.close().await.map_err(err)?;
    emit(Progress{phase:"copying",current:source.into(),bytes:total,total_bytes:total,done:1,total_items:1});
    Ok(TransferResult{bytes:total,items:1})
}

pub async fn transfer(sftp:&Sftp,direction:Direction,source:&str,dest:&str,cancel:&AtomicBool,mut emit:impl FnMut(Progress))->Result<TransferResult>{
    let remote_absolute=|s:&str|->Result<PathBuf>{if !s.starts_with('/'){return Err("Chemin distant absolu requis".into())}Ok(remote::checked(s)?.to_owned())};
    let (src,dst)=match direction{Direction::Upload=>(absolute(source)?.to_owned(),remote_absolute(dest)?),Direction::Download=>(remote_absolute(source)?,absolute(dest)?.to_owned())};
    let (src,dst)=(&*src,&*dst);
    if src.file_name().is_none()||dst.file_name().is_none(){return Err("Sélectionnez un fichier ou un sous-dossier, pas la racine".into())}
    emit(Progress{phase:"planning",current:source.into(),bytes:0,total_bytes:0,done:0,total_items:0});
    let (items,total_bytes)=plan(sftp,direction,src,dst,cancel).await?;
    let total_items=items.len();let mut bytes=0u64;let mut done=0usize;
    for p in items{
        check_cancel(cancel)?;
        let current=remote::path_string(&p.source)?;
        emit(Progress{phase:"copying",current:current.clone(),bytes,total_bytes,done,total_items});
        let result=if p.dir{
            match direction{
                Direction::Upload=>{
                    // Check again before creating a destination directory.
                    let m=fs::symlink_metadata(&p.source).await.map_err(err)?;if crate::platform::local_reparse_point(&m)||!m.is_dir(){return Err(unsupported(&p.source))}
                    let mut perms=Permissions::new();perms.set_read_by_owner(true).set_write_by_owner(true).set_execute_by_owner(true);
                    sftp.fs().dir_builder().permissions(perms).create(&p.dest).await.map_err(err)
                }
                Direction::Download=>{
                    let m=sftp.fs().symlink_metadata(&p.source).await.map_err(err)?;
                    if !m.file_type().is_some_and(|t|t.is_dir()){return Err(unsupported(&p.source))}
                    crate::platform::private_mkdir(&p.dest).await.map_err(err)
                }
            }.map(|_|0)
        }else{
            let mut last=Instant::now();
            copy_file(sftp,direction,&p,cancel,|n|{
                if last.elapsed()>=Duration::from_millis(150){
                    emit(Progress{phase:"copying",current:current.clone(),bytes:bytes+n,total_bytes,done,total_items});
                    last=Instant::now();
                }
            }).await
        };
        bytes+=result.map_err(|e|format!("{} → {} : {e}. Vérifiez les fichiers ou dossiers éventuellement partiels.",p.source.display(),p.dest.display()))?;
        done+=1;
        emit(Progress{phase:"copying",current,bytes,total_bytes,done,total_items});
    }
    Ok(TransferResult{bytes,items:done})
}

#[cfg(all(test,unix))]
mod tests{
    use super::*;
    use std::process::Stdio;
    #[tokio::test]
    async fn recursive_real_sftp(){
        let server="/usr/lib/openssh/sftp-server";
        if !Path::new(server).exists(){return;}
        let tmp=tempfile::tempdir().unwrap();
        let base=tmp.path();
        let src=base.join("source");
        fs::create_dir_all(src.join("nested/empty")).await.unwrap();
        fs::write(src.join("nested/data.txt"),vec![42u8;70_000]).await.unwrap();
        fs::write(src.join("empty.txt"),[]).await.unwrap();
        let remote_dst=base.join("remote");let local_dst=base.join("local");
        let child=tokio::process::Command::new(server).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true).spawn().unwrap();
        let remote=remote::RemoteSftp::from_child(child).await.unwrap();
        let path=|p:&Path|p.to_str().unwrap().to_string();
        check_upload_directory(&remote.client,&path(base)).await.unwrap();
        assert!(!std::fs::read_dir(base).unwrap().any(|e|e.unwrap().file_name().to_string_lossy().starts_with(".origamishell-write-test-")));
        assert!(check_upload_directory(&remote.client,&path(&base.join("missing"))).await.is_err());
        let cancel=AtomicBool::new(false);let mut progress=Vec::new();
        let up=transfer(&remote.client,Direction::Upload,&path(&src),&path(&remote_dst),&cancel,|p|progress.push(p)).await.unwrap();
        assert_eq!(up.bytes,70_000);assert_eq!(up.items,5);assert_eq!(progress.last().unwrap().done,5);
        let down=transfer(&remote.client,Direction::Download,&path(&remote_dst),&path(&local_dst),&cancel,|_|{}).await.unwrap();
        assert_eq!(down.bytes,70_000);assert!(local_dst.join("nested/empty").is_dir());
        assert_eq!(fs::read(local_dst.join("nested/data.txt")).await.unwrap(),vec![42u8;70_000]);
        assert!(transfer(&remote.client,Direction::Download,&path(&remote_dst),&path(&local_dst),&cancel,|_|{}).await.is_err());
        let forbidden=base.join("forbidden");
        std::os::unix::fs::symlink(src.join("empty.txt"),src.join("link")).unwrap();
        assert!(transfer(&remote.client,Direction::Upload,&path(&src),&path(&forbidden),&cancel,|_|{}).await.is_err());
        assert!(!forbidden.exists());
        // A cancelled queue retains only already-created entries.
        let interrupted=base.join("interrupted");
        assert!(transfer(&remote.client,Direction::Download,&path(&remote_dst),&path(&interrupted),&cancel,|p|{
            if p.done==1{cancel.store(true,Ordering::Relaxed);}
        }).await.is_err());
        assert!(interrupted.is_dir());
        assert_eq!(std::fs::read_dir(&interrupted).unwrap().count(),0);
        cancel.store(true,Ordering::Relaxed);
        assert!(transfer(&remote.client,Direction::Download,&path(&remote_dst),&path(&forbidden),&cancel,|_|{}).await.is_err());
        assert!(!forbidden.exists());
        // Tauri requires Send command futures.
        fn must_send<T: Send>(_:T){}
        must_send(transfer(&remote.client,Direction::Upload,&path(&src),&path(&forbidden),&cancel,|_|{}));
        cancel.store(false,Ordering::Relaxed);
        let full=base.join("full");let partial=base.join("partial");let download=base.join("download");
        let content:Vec<u8>=(0..100_001).map(|i|(i%251) as u8).collect();
        fs::write(&full,&content).await.unwrap();fs::write(&partial,&content[..38_123]).await.unwrap();
        assert_eq!(resume_file(&remote.client,Direction::Upload,&path(&full),&path(&partial),&cancel,|_|{}).await.unwrap().bytes,content.len() as u64);
        assert_eq!(fs::read(&partial).await.unwrap(),content);
        fs::write(&download,&content[..45_123]).await.unwrap();
        resume_file(&remote.client,Direction::Download,&path(&partial),&path(&download),&cancel,|_|{}).await.unwrap();assert_eq!(fs::read(&download).await.unwrap(),content);
        fs::write(&download,b"not the prefix").await.unwrap();
        assert!(resume_file(&remote.client,Direction::Download,&path(&partial),&path(&download),&cancel,|_|{}).await.is_err());
        assert_eq!(fs::read(&download).await.unwrap(),b"not the prefix");
        remote.finish().await;
    }
}

#[cfg(test)]
mod drop_tests{
    use super::*;
    #[tokio::test]
    async fn native_drop_resolves_files_and_directories(){
        let dir=tempfile::tempdir().unwrap();
        let file=dir.path().join("test.txt");fs::write(&file,b"test").await.unwrap();
        let folder=dir.path().join("folder");fs::create_dir(&folder).await.unwrap();
        let paths=vec![crate::platform::local_path_string(&file).unwrap(),crate::platform::local_path_string(&folder).unwrap()];
        let entries=local_drop_entries(paths.clone()).await.unwrap();
        assert_eq!(entries[0].kind,"file");assert_eq!(entries[1].kind,"directory");
        assert!(local_drop_entries(vec![paths[0].clone(),paths[0].clone()]).await.is_err());
        #[cfg(unix)]{
            let link=dir.path().join("link");std::os::unix::fs::symlink(&file,&link).unwrap();
            assert!(local_drop_entries(vec![link.to_str().unwrap().into()]).await.is_err());
        }
    }
}
