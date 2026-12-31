//! Local/distant transfer planning, copying and explicitly verified resume.
use crate::{err, Result, remote::{self,Directory,Entry}};
use bytes::BytesMut;
use openssh_sftp_client::{Sftp,metadata::Permissions};
use serde::{Deserialize,Serialize};
use std::{collections::{HashMap,HashSet},path::{Path,PathBuf},sync::atomic::{AtomicBool,Ordering},time::{Instant,Duration}};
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
pub async fn resume_file(sftp:&Sftp,direction:Direction,source:&str,dest:&str,cancel:&AtomicBool,emit:impl FnMut(Progress))->Result<TransferResult>{
    compare_or_resume(sftp,direction,source,dest,cancel,None,true,emit).await
}
// In preflight mode both files are opened read-only. For actual resume the
// planned sizes must still match, and the prefix is checked again before append.
async fn compare_or_resume(sftp:&Sftp,direction:Direction,source:&str,dest:&str,cancel:&AtomicBool,expected_sizes:Option<(u64,u64)>,append:bool,mut emit:impl FnMut(Progress))->Result<TransferResult>{
    use sha2::{Digest,Sha256};
    use tokio::io::AsyncSeekExt;
    use std::io::SeekFrom;
    check_cancel(cancel)?;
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
    if expected_sizes.is_some_and(|sizes|sizes!=(total,offset)){return Err("Un fichier a changé depuis la préparation : reprise refusée".into())}
    let writing=append&&offset<total;
    let mut local=if direction==Direction::Upload||!writing{fs::File::open(local_path).await.map_err(err)?}else{
        fs::OpenOptions::new().read(true).append(true).open(local_path).await.map_err(err)?
    };
    let mut remote=if direction==Direction::Upload&&writing{sftp.options().read(true).append(true).open(remote_path).await.map_err(err)?}else{sftp.open(remote_path).await.map_err(err)?};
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
        if buf.as_slice()!=&bytes[..]{return Err("Le fichier partiel ne correspond pas au début de la source. Aucune écriture sur ce fichier.".into())}
        digest.update(&buf);compared+=bytes.len() as u64;
        if last.elapsed()>=Duration::from_millis(150)||compared==offset{emit(Progress{phase:"verifying",current:source.into(),bytes:compared,total_bytes:total,done:0,total_items:1});last=Instant::now();}
    }
    if local.metadata().await.map_err(err)?.len()!=lm.len()||remote.metadata().await.map_err(err)?.len()!=Some(remote_size){return Err("Un fichier a changé pendant la vérification".into())}
    check_cancel(cancel)?;
    if !writing{
        if lm.modified().ok()!=local.metadata().await.map_err(err)?.modified().ok(){return Err("Le fichier local a changé pendant la vérification".into())}
        remote.close().await.map_err(err)?;
        return Ok(TransferResult{bytes:offset,items:1});
    }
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

/// Inspect a directory without traversing a symlink or reparse point at its leaf.
async fn transfer_directory(sftp:&Sftp,local:bool,path:&Path)->Result<()>{
    if local{
        let m=fs::symlink_metadata(path).await.map_err(err)?;
        if crate::platform::local_reparse_point(&m)||!m.is_dir(){return Err(unsupported(path))}
    }else{
        let m=sftp.fs().symlink_metadata(path).await.map_err(err)?;
        if !m.file_type().is_some_and(|t|t.is_dir()){return Err(unsupported(path))}
    }
    Ok(())
}
async fn resume_listing(sftp:&Sftp,local:bool,path:&Path)->Result<Directory>{
    transfer_directory(sftp,local,path).await?;
    let path=remote::path_string(path)?;
    let dir=if local{local_list(&path).await?}else{remote::list(sftp,&path).await?};
    if dir.omitted!=0{return Err("Le dossier de destination contient des noms non pris en charge : reprise refusée.".into())}
    Ok(dir)
}
fn leaf(path:&Path)->Result<String>{
    remote::path_string(Path::new(path.file_name().ok_or("Nom de destination requis")?))
}
fn name_key(name:&str,local:bool)->String{
    // Do not match different case spellings on Windows, even when the file
    // system permits them. Ambiguous source siblings must fail before writing.
    if cfg!(windows)&&local{name.to_lowercase()}else{name.into()}
}
fn resume_entry(e:&Entry,p:&Planned)->Result<u64>{
    if e.kind!=(if p.dir{"directory"}else{"file"}){return Err(format!("Type incompatible à destination : {}",p.dest.display()))}
    if p.dir{return Ok(0)}
    let n=e.size.ok_or("Taille de destination indisponible")?;
    if n>p.size{return Err(format!("Destination plus grande que la source : {}",p.dest.display()))}
    Ok(n)
}
/// Read-only inventory of the destination. An absent parent means all of its
/// descendants are absent. An existing subtree must not contain unrelated
/// entries, different types, ambiguous filenames or unsupported objects.
async fn resume_inventory(sftp:&Sftp,local:bool,items:&[Planned],cancel:&AtomicBool)->Result<Vec<Option<u64>>>{
    let mut children:HashMap<PathBuf,HashMap<String,usize>>=HashMap::new();
    for (i,p) in items.iter().enumerate().skip(1){
        check_cancel(cancel)?;
        let parent=p.dest.parent().ok_or("Dossier parent requis")?;
        let key=name_key(&leaf(&p.dest)?,local);
        if children.entry(parent.to_owned()).or_default().insert(key,i).is_some(){
            return Err("Noms de destination ambigus : reprise refusée".into())
        }
    }
    let root=&items[0];
    let name=leaf(&root.dest)?;
    let mut existing=vec![None;items.len()];
    let parent=root.dest.parent().ok_or("Dossier parent requis")?;
    let mut matched=false;
    for e in resume_listing(sftp,local,parent).await?.entries{
        if name_key(&e.name,local)==name_key(&name,local){
            if matched||e.name!=name{return Err("Nom de destination ambigu : reprise refusée".into())}
            matched=true;existing[0]=Some(resume_entry(&e,root)?);
        }
    }
    for (i,p) in items.iter().enumerate(){
        check_cancel(cancel)?;
        if !p.dir||existing[i].is_none(){continue}
        let mut seen=HashSet::new();
        for e in resume_listing(sftp,local,&p.dest).await?.entries{
            check_cancel(cancel)?;
            let key=name_key(&e.name,local);
            let j=*children.get(&p.dest).and_then(|c|c.get(&key)).ok_or_else(||format!("Élément supplémentaire à destination : {}/{}",p.dest.display(),e.name))?;
            if !seen.insert(key)||e.name!=leaf(&items[j].dest)?{return Err("Nom de destination ambigu : reprise refusée".into())}
            existing[j]=Some(resume_entry(&e,&items[j])?);
        }
    }
    Ok(existing)
}
async fn create_transfer_directory(sftp:&Sftp,direction:Direction,p:&Planned)->Result<()>{
    transfer_directory(sftp,direction==Direction::Upload,&p.source).await?;
    if direction==Direction::Upload{
        let mut perms=Permissions::new();perms.set_read_by_owner(true).set_write_by_owner(true).set_execute_by_owner(true);
        sftp.fs().dir_builder().permissions(perms).create(&p.dest).await.map_err(err)
    }else{crate::platform::private_mkdir(&p.dest).await.map_err(err)}
}
/// Resume a file or a directory explicitly. Verify EVERY existing prefix before
/// the first write, then append only validated suffixes and create missing
/// entries exclusively. The source/destination must not be changed concurrently.
pub async fn resume_transfer(sftp:&Sftp,direction:Direction,source:&str,dest:&str,cancel:&AtomicBool,mut emit:impl FnMut(Progress))->Result<TransferResult>{
    let remote_absolute=|s:&str|->Result<PathBuf>{
        if !s.starts_with('/')||s.split('/').any(|c|matches!(c,"."|"..")){return Err("Chemin distant absolu requis (hors . et ..)".into())}
        Ok(remote::checked(s)?.to_owned())
    };
    let (src,dst)=match direction{
        Direction::Upload=>(absolute(source)?.to_owned(),remote_absolute(dest)?),
        Direction::Download=>(remote_absolute(source)?,absolute(dest)?.to_owned()),
    };
    if src.file_name().is_none()||dst.file_name().is_none()||src.components().chain(dst.components()).any(|c|matches!(c,std::path::Component::ParentDir)){
        return Err("Sélectionnez un fichier ou un sous-dossier, pas la racine ni ..".into())
    }
    let local_dest=direction==Direction::Download;
    emit(Progress{phase:"planning",current:source.into(),bytes:0,total_bytes:0,done:0,total_items:0});
    let (items,total_bytes)=plan(sftp,direction,&src,&dst,cancel).await?;
    let total_items=items.len();
    let existing=resume_inventory(sftp,local_dest,&items,cancel).await.map_err(|e|format!("{e}. Aucune écriture effectuée."))?;
    let preflight_total=items.iter().zip(&existing).filter_map(|(p,n)|if p.dir{None}else{*n}).sum::<u64>();
    emit(Progress{phase:"preflight",current:source.into(),bytes:0,total_bytes:preflight_total,done:0,total_items});
    let mut checked=0u64;
    for (p,n) in items.iter().zip(&existing){
        check_cancel(cancel)?;
        if p.dir{continue}
        if let Some(offset)=n{
            let source=remote::path_string(&p.source)?;let dest=remote::path_string(&p.dest)?;
            compare_or_resume(sftp,direction,&source,&dest,cancel,Some((p.size,*offset)),false,|event|{
                emit(Progress{phase:"preflight",current:source.clone(),bytes:checked+event.bytes,total_bytes:preflight_total,done:0,total_items});
            }).await.map_err(|e|format!("{} : {e}. Aucune écriture effectuée.",p.dest.display()))?;
            checked+=*offset;
        }
    }
    // Existing entries are checked again when processed. Missing files use
    // exclusive creation, never opening an unexpected file for overwrite.
    let mut bytes=0u64;let mut done=0usize;
    for (p,n) in items.iter().zip(&existing){
        check_cancel(cancel)?;
        let source=remote::path_string(&p.source)?;let dest=remote::path_string(&p.dest)?;
        let mut last=Instant::now();
        emit(Progress{phase:"copying",current:source.clone(),bytes,total_bytes,done,total_items});
        let result=async{
            transfer_directory(sftp,!local_dest,p.source.parent().ok_or("Dossier parent requis")?).await?;
            transfer_directory(sftp,local_dest,p.dest.parent().ok_or("Dossier parent requis")?).await?;
            check_cancel(cancel)?;
            if p.dir{
                if n.is_some(){transfer_directory(sftp,!local_dest,&p.source).await?;transfer_directory(sftp,local_dest,&p.dest).await?;}
                else{create_transfer_directory(sftp,direction,p).await?;}
            }else if let Some(offset)=n{
                compare_or_resume(sftp,direction,&source,&dest,cancel,Some((p.size,*offset)),true,|event|{
                    emit(Progress{phase:event.phase,current:source.clone(),bytes:bytes+event.bytes,total_bytes,done,total_items});
                }).await?;
            }else{
                copy_file(sftp,direction,p,cancel,|count|{
                    if last.elapsed()>=Duration::from_millis(150){
                        emit(Progress{phase:"copying",current:source.clone(),bytes:bytes+count,total_bytes,done,total_items});last=Instant::now();
                    }
                }).await?;
                // Freshly created files also receive an independent byte-for-byte
                // read-back in resume mode, including empty files.
                compare_or_resume(sftp,direction,&source,&dest,cancel,Some((p.size,p.size)),false,|event|{
                    emit(Progress{phase:"validating",current:source.clone(),bytes:bytes+event.bytes,total_bytes,done,total_items});
                }).await?;
            }
            Ok::<(),String>(())
        }.await;
        result.map_err(|e|format!("{} → {} : {e}. Vérifiez les éléments éventuellement partiels.",p.source.display(),p.dest.display()))?;
        bytes+=p.size;done+=1;
        emit(Progress{phase:"copying",current:source,bytes,total_bytes,done,total_items});
    }
    Ok(TransferResult{bytes,items:done})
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
    #[tokio::test]
    async fn recursive_resume_real_sftp(){
        let server="/usr/lib/openssh/sftp-server";
        if !Path::new(server).exists(){return;}
        let tmp=tempfile::tempdir().unwrap();
        let base=tmp.path();
        let src=base.join("source");
        fs::create_dir_all(src.join("nested/empty")).await.unwrap();
        let content:Vec<u8>=(0..100_001).map(|i|(i%251) as u8).collect();
        fs::write(src.join("a-partial"),&content).await.unwrap();
        fs::write(src.join("b-complete"),b"identical").await.unwrap();
        fs::write(src.join("empty-file"),b"").await.unwrap();
        fs::write(src.join("nested/missing"),b"new").await.unwrap();
        fs::write(src.join("z-conflict"),b"matching").await.unwrap();
        let child=tokio::process::Command::new(server).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true).spawn().unwrap();
        let remote=remote::RemoteSftp::from_child(child).await.unwrap();
        let path=|p:&Path|p.to_str().unwrap().to_string();
        let cancel=AtomicBool::new(false);
        for direction in [Direction::Upload,Direction::Download]{
            let dst=base.join(if direction==Direction::Upload{"upload"}else{"download"});
            fs::create_dir(&dst).await.unwrap();
            fs::write(dst.join("a-partial"),&content[..38_123]).await.unwrap();
            fs::write(dst.join("b-complete"),b"identical").await.unwrap();
            let mut perms=fs::metadata(dst.join("b-complete")).await.unwrap().permissions();perms.set_readonly(true);fs::set_permissions(dst.join("b-complete"),perms).await.unwrap();
            let complete_before=fs::metadata(dst.join("b-complete")).await.unwrap().modified().unwrap();
            fs::write(dst.join("z-conflict"),b"bad").await.unwrap();
            // The late conflict must stop the entire selected tree before writes.
            assert!(resume_transfer(&remote.client,direction,&path(&src),&path(&dst),&cancel,|_|{}).await.is_err());
            assert_eq!(fs::read(dst.join("a-partial")).await.unwrap(),&content[..38_123]);
            assert!(!dst.join("nested").exists());
            assert_eq!(fs::read(dst.join("z-conflict")).await.unwrap(),b"bad");
            fs::write(dst.join("z-conflict"),b"match").await.unwrap();
            fs::write(dst.join("extra"),b"keep").await.unwrap();
            assert!(resume_transfer(&remote.client,direction,&path(&src),&path(&dst),&cancel,|_|{}).await.is_err());
            assert_eq!(fs::read(dst.join("extra")).await.unwrap(),b"keep");
            fs::remove_file(dst.join("extra")).await.unwrap();
            fs::create_dir(dst.join("nested")).await.unwrap();
            std::os::unix::fs::symlink(src.join("nested/missing"),dst.join("nested/missing")).unwrap();
            assert!(resume_transfer(&remote.client,direction,&path(&src),&path(&dst),&cancel,|_|{}).await.is_err());
            fs::remove_file(dst.join("nested/missing")).await.unwrap();
            fs::create_dir(dst.join("nested/missing")).await.unwrap();
            assert!(resume_transfer(&remote.client,direction,&path(&src),&path(&dst),&cancel,|_|{}).await.is_err());
            fs::remove_dir(dst.join("nested/missing")).await.unwrap();
            fs::write(dst.join("z-conflict"),b"matching extra").await.unwrap();
            assert!(resume_transfer(&remote.client,direction,&path(&src),&path(&dst),&cancel,|_|{}).await.is_err());
            fs::write(dst.join("z-conflict"),b"match").await.unwrap();
            assert_eq!(fs::read(dst.join("a-partial")).await.unwrap(),&content[..38_123]);
            // Cancellation during read-only preflight cannot create or append.
            assert!(resume_transfer(&remote.client,direction,&path(&src),&path(&dst),&cancel,|p|{
                if p.phase=="preflight"{cancel.store(true,Ordering::Relaxed);}
            }).await.is_err());
            cancel.store(false,Ordering::Relaxed);
            assert_eq!(fs::read(dst.join("a-partial")).await.unwrap(),&content[..38_123]);
            assert!(!dst.join("nested/missing").exists());
            let mut progress=Vec::new();
            let result=resume_transfer(&remote.client,direction,&path(&src),&path(&dst),&cancel,|p|progress.push(p)).await.unwrap();
            assert_eq!(result.bytes,100_001+9+3+8);
            assert_eq!(result.items,8);
            assert_eq!(progress.last().unwrap().done,8);
            assert_eq!(progress.last().unwrap().bytes,result.bytes);
            assert_eq!(fs::read(dst.join("a-partial")).await.unwrap(),content);
            assert_eq!(fs::read(dst.join("z-conflict")).await.unwrap(),b"matching");
            assert_eq!(fs::read(dst.join("nested/missing")).await.unwrap(),b"new");
            assert!(dst.join("nested/empty").is_dir());
            assert_eq!(fs::metadata(dst.join("empty-file")).await.unwrap().len(),0);
            assert_eq!(fs::metadata(dst.join("b-complete")).await.unwrap().modified().unwrap(),complete_before);
            // Re-running a completed tree is safe and does not change contents.
            resume_transfer(&remote.client,direction,&path(&src),&path(&dst),&cancel,|_|{}).await.unwrap();
        }
        let fresh=base.join("fresh");
        assert!(resume_transfer(&remote.client,Direction::Download,&path(&src),&path(&fresh),&cancel,|p|{
            if p.phase=="copying"&&p.done==1{cancel.store(true,Ordering::Relaxed);}
        }).await.is_err());
        cancel.store(false,Ordering::Relaxed);
        resume_transfer(&remote.client,Direction::Download,&path(&src),&path(&fresh),&cancel,|_|{}).await.unwrap();
        assert_eq!(fs::read(fresh.join("a-partial")).await.unwrap(),content);
        fn must_send<T:Send>(_:T){}
        must_send(resume_transfer(&remote.client,Direction::Upload,&path(&src),&path(&fresh),&cancel,|_|{}));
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
