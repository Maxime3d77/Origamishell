//! Shared HTTPS transport: native rustls, OS trust store, bounded responses.
//! Strict mode permits only TLS 1.3 with the X25519+ML-KEM-768 hybrid.
use crate::{err,Result};
use reqwest::{blocking::{Client,Response},redirect::Policy};
use rustls::{ClientConfig,RootCertStore,NamedGroup};
use std::{io::Read,sync::Arc,time::{Duration,Instant}};

fn tls_config(required:bool,roots:RootCertStore)->Result<ClientConfig>{
    if roots.is_empty(){return Err("Aucune autorité de confiance TLS disponible dans le système.".into())}
    let mut provider=rustls::crypto::aws_lc_rs::default_provider();
    // Prefer hybrid even when classical interoperability is allowed.
    provider.kx_groups.sort_by_key(|g|g.name()!=NamedGroup::X25519MLKEM768);
    if required {
        provider.kx_groups.retain(|g|g.name()==NamedGroup::X25519MLKEM768);
        if provider.kx_groups.len()!=1{return Err("Groupe TLS hybride indisponible.".into())}
    }
    let protocols=if required{&[&rustls::version::TLS13][..]}else{rustls::DEFAULT_VERSIONS};
    let mut config=ClientConfig::builder_with_provider(Arc::new(provider))
        .with_protocol_versions(protocols).map_err(err)?
        .with_root_certificates(roots).with_no_client_auth();
    // Every strict connection must perform an actual authenticated hybrid exchange.
    if required{config.resumption=rustls::client::Resumption::disabled();}
    Ok(config)
}
fn roots()->Result<RootCertStore>{
    let loaded=rustls_native_certs::load_native_certs();
    let mut roots=RootCertStore::empty();
    roots.add_parsable_certificates(loaded.certs);
    if roots.is_empty(){return Err("Impossible de charger les certificats racines du système.".into())}
    Ok(roots)
}
fn github_redirect()->Policy{
    Policy::custom(|attempt|{
        let url=attempt.url();
        if attempt.previous().len()>=5 || url.scheme()!="https" || !url.username().is_empty() || url.password().is_some() ||
            !matches!(url.host_str(),Some("github.com"|"release-assets.githubusercontent.com"|"objects.githubusercontent.com"|"github-releases.githubusercontent.com")) {
            attempt.error("Redirection GitHub non autorisée")
        }else{attempt.follow()}
    })
}
pub fn client(required:bool,timeout:Duration,github:bool)->Result<Client>{
    build_client(tls_config(required,roots()?)?,timeout,if github{github_redirect()}else{Policy::none()})
}
fn build_client(config:ClientConfig,timeout:Duration,policy:Policy)->Result<Client>{
    Client::builder().tls_backend_preconfigured(config)
        .https_only(true).redirect(policy)
        .connect_timeout(Duration::from_secs(10)).timeout(timeout)
        .user_agent("OrigamiShell").build().map_err(|_|"Initialisation du moteur HTTPS natif impossible.".into())
}
/// Avoid exposing URLs, query parameters, authorization headers or credentials in logs/UI.
pub fn send_error(e:reqwest::Error,required:bool)->String{
    if e.is_timeout(){"Délai de connexion HTTPS dépassé.".into()}
    else if required{"Connexion TLS hybride obligatoire impossible (réseau, certificat ou serveur sans TLS 1.3 X25519MLKEM768). Aucun repli.".into()}
    else{"Connexion HTTPS impossible (réseau, certificat ou réponse invalide).".into()}
}
pub fn read_bounded(response:Response,limit:u64)->Result<Vec<u8>>{
    if response.content_length().is_some_and(|n|n>limit){return Err("Réponse HTTPS trop volumineuse.".into())}
    let mut bytes=Vec::new();
    let mut stream=response.take(limit+1);
    let deadline=Instant::now()+Duration::from_secs(30);
    let mut chunk=[0u8;8192];
    loop{
        if Instant::now()>deadline{return Err("Délai de lecture HTTPS dépassé.".into())}
        let n=stream.read(&mut chunk).map_err(|_|"Lecture de la réponse HTTPS interrompue.")?;
        if n==0{break}bytes.extend_from_slice(&chunk[..n]);
    }
    if bytes.len() as u64>limit{return Err("Réponse HTTPS trop volumineuse.".into())}
    Ok(bytes)
}
#[cfg(test)]
mod tests{
    use super::*;
    use std::{io::{Read,Write},net::TcpListener,thread};
    use rustls::{ServerConfig,ServerConnection,StreamOwned,pki_types::{PrivateKeyDer,PrivatePkcs8KeyDer}};
    fn handshake(required:bool,hybrid:bool,trust:bool)->(bool,Option<NamedGroup>){
        let key=rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
        let cert=key.cert.der().clone();
        let mut roots=RootCertStore::empty();
        if trust{roots.add(cert.clone()).unwrap();}else{
            roots.add(rcgen::generate_simple_self_signed(vec!["other".into()]).unwrap().cert.der().clone()).unwrap();
        }
        let mut provider=rustls::crypto::aws_lc_rs::default_provider();
        provider.kx_groups.retain(|g|g.name()==if hybrid{NamedGroup::X25519MLKEM768}else{NamedGroup::X25519});
        let server=ServerConfig::builder_with_provider(Arc::new(provider))
            .with_protocol_versions(&[&rustls::version::TLS13]).unwrap().with_no_client_auth()
            .with_single_cert(vec![cert],PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.signing_key.serialize_der()))).unwrap();
        let listener=TcpListener::bind("127.0.0.1:0").unwrap();
        let port=listener.local_addr().unwrap().port();
        let th=thread::spawn(move||{
            let (socket,_)=listener.accept().unwrap();
            socket.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            socket.set_write_timeout(Some(Duration::from_secs(5))).unwrap();
            let mut stream=StreamOwned::new(ServerConnection::new(Arc::new(server)).unwrap(),socket);
            let mut request=Vec::new();let mut b=[0u8;1];
            while request.len()<8192 && !request.ends_with(b"\r\n\r\n"){
                if stream.read_exact(&mut b).is_err(){return None}request.push(b[0]);
            }
            let negotiated=stream.conn.negotiated_key_exchange_group().map(|g|g.name());
            let _=stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nOK");
            let _=stream.flush();negotiated
        });
        let client=Client::builder().tls_backend_preconfigured(tls_config(required,roots).unwrap())
            .https_only(true).no_proxy().timeout(Duration::from_secs(5)).build().unwrap();
        let good=client.get(format!("https://localhost:{port}/")).send().ok().and_then(|r|read_bounded(r,16).ok()).is_some_and(|b|b==b"OK");
        (good,th.join().unwrap())
    }
    #[test]fn real_hybrid_tls_and_no_classical_fallback(){
        assert_eq!(handshake(true,true,true),(true,Some(NamedGroup::X25519MLKEM768)));
        assert_eq!(handshake(true,false,true),(false,None));
        assert_eq!(handshake(false,false,true),(true,Some(NamedGroup::X25519)));
        assert_eq!(handshake(true,true,false),(false,None));
    }
}
