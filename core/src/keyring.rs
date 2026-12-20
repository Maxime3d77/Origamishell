//! Optional freedesktop Secret Service integration via the system libsecret CLI.
//! The derived vault key is never put in an argument, environment or local file.
use crate::{err,Result};
use std::{io::{Read,Write},path::Path,process::{Command,Stdio},time::{Duration,Instant},thread};
use zeroize::Zeroizing;
const TOOL:&str="/usr/bin/secret-tool";
pub fn available()->bool{Path::new(TOOL).is_file()}
fn valid_id(id:&str)->bool{id.len()==64&&id.bytes().all(|b|b.is_ascii_hexdigit())}
fn run(action:&str,id:&str,input:Option<&[u8]>)->Result<Zeroizing<Vec<u8>>>{
    if !valid_id(id){return Err("Identifiant du trousseau invalide".into())}
    if !available(){return Err("Installez libsecret-tools (secret-tool) et activez un trousseau Linux.".into())}
    let mut command=Command::new(TOOL);
    command.arg(action);
    if action=="store"{command.arg("--label=OrigamiShell — accès au coffre");}
    command.args(["application","OrigamiShell","vault",id])
        .stdin(if input.is_some(){Stdio::piped()}else{Stdio::null()})
        .stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child=command.spawn().map_err(err)?;
    if let Some(value)=input{
        let result=child.stdin.take().ok_or("Trousseau indisponible").and_then(|mut s|s.write_all(value).map_err(|_|"Écriture du trousseau impossible"));
        if result.is_err(){let _=child.kill();let _=child.wait();return Err("Écriture du trousseau impossible".into())}
    }
    let deadline=Instant::now()+Duration::from_secs(30);
    loop{
        match child.try_wait(){
            Ok(Some(status))=>{
                if !status.success(){return Err("Le trousseau Linux est verrouillé ou indisponible.".into())}
                let mut out=Zeroizing::new(Vec::new());
                if let Some(stdout)=child.stdout.take(){stdout.take(256).read_to_end(&mut *out).map_err(err)?;}
                return Ok(out)
            }
            Ok(None) if Instant::now()<deadline=>thread::sleep(Duration::from_millis(50)),
            _=>{let _=child.kill();let _=child.wait();return Err("Autorisation du trousseau non obtenue à temps.".into())}
        }
    }
}
pub fn store(id:&str,key:&[u8])->Result<()>{run("store",id,Some(key)).map(|_|())}
pub fn lookup(id:&str)->Result<Zeroizing<Vec<u8>>>{run("lookup",id,None)}
pub fn clear(id:&str)->Result<()>{run("clear",id,None).map(|_|())}
