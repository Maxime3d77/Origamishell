// Display/validate the same restricted HTTPS address accepted by the Rust backend.
export function webProfileUrl(host){
  const address=host.address,port=host.port,path=host.web_path??'';
  if(typeof address!=='string'||!address||address.length>253||!/^[-a-zA-Z0-9._:]+$/.test(address)||address.startsWith('-'))throw Error('Adresse web invalide.');
  if(!Number.isInteger(port)||port<1||port>65535)throw Error('Port HTTPS invalide.');
  if(typeof path!=='string'||path.length>2048||(path&&(!path.startsWith('/')||path.startsWith('//')))||/[\\?#\x00-\x1f\x7f-\x9f]/.test(path))throw Error('Chemin web absolu requis, sans paramètres ni fragment.');
  const url=new URL('https://'+(address.includes(':')?'['+address+']':address)+':'+port+'/');
  if(['tauri.localhost','ipc.localhost','asset.localhost'].includes(url.hostname.replace(/\.$/,'').toLowerCase()))throw Error('Adresse interne OrigamiShell réservée.');
  url.pathname=path||'/';
  return url.href;
}
export function webProfileConnectable(host){
  if(host.protocol!=='web')throw Error('Profil d’administration web requis.');
  if(host.quantum_policy==='require')throw Error('Le navigateur ne permet pas de vérifier un échange post-quantique obligatoire.');
  return webProfileUrl(host);
}
