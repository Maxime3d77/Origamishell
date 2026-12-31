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
// A stored exception is canonical, not a wildcard or a trust-on-first-use.
export function validCertificateSha256(value){
  return typeof value==='string'&&/^[a-f0-9]{64}$/.test(value);
}
export function normalizeCertificateSha256(value){
  const text=value.trim();
  if(!text)return '';
  if(/^[a-fA-F0-9]{64}$/.test(text))return text.toLowerCase();
  if(/^(?:[a-fA-F0-9]{2}:){31}[a-fA-F0-9]{2}$/.test(text))return text.replaceAll(':','').toLowerCase();
  throw Error('Empreinte SHA-256 attendue : 64 caractères hexadécimaux (avec ou sans deux-points).');
}
export function certificateExceptionNeedsConfirmation(previous,next){
  if(!next.web_certificate_sha256)return false;
  if(previous?.protocol!=='web'||previous.web_certificate_sha256!==next.web_certificate_sha256)return true;
  return new URL(webProfileUrl(previous)).origin!==new URL(webProfileUrl(next)).origin;
}
export function validWebUsername(value){
  return typeof value==='string'&&value.trim().length>0&&new TextEncoder().encode(value).length<=200&&!/[\x00-\x1f\x7f-\x9f]/.test(value);
}
export function webLoginNeedsConfirmation(previous,next){
  if(!next.credential_id)return false;
  if(previous?.protocol!=='web'||previous.credential_id!==next.credential_id||
    previous.username!==next.username||!!previous.web_auto_login!==!!next.web_auto_login||
    (previous.web_certificate_sha256||'')!==(next.web_certificate_sha256||''))return true;
  return webProfileUrl(previous)!==webProfileUrl(next);
}
export function webProfileConnectable(host){
  if(host.protocol!=='web')throw Error('Profil d’administration web requis.');
  if(host.web_certificate_sha256!==undefined&&host.web_certificate_sha256!==''&&!validCertificateSha256(host.web_certificate_sha256))throw Error('Empreinte de certificat HTTPS invalide.');
  if(host.quantum_policy==='require')throw Error('Le navigateur ne permet pas de vérifier un échange post-quantique obligatoire.');
  return webProfileUrl(host);
}

// Convert the local content rectangle to physical coordinates, without
// exposing native browser pixels outside the visible local application pane.
export function webViewport(rect,scale,viewport,visible){
  const hidden={x:0,y:0,width:1,height:1,visible:false};
  if(!visible||!rect||!viewport||!Number.isFinite(scale)||scale<=0||scale>8)return hidden;
  const values=[rect.left,rect.top,rect.right,rect.bottom,viewport.width,viewport.height];
  if(!values.every(Number.isFinite)||viewport.width<=0||viewport.height<=0)return hidden;
  const x=Math.max(0,Math.ceil((rect.left+3)*scale));
  const y=Math.max(0,Math.ceil((rect.top+3)*scale));
  const right=Math.floor(Math.min(viewport.width,rect.right-3)*scale);
  const bottom=Math.floor(Math.min(viewport.height,rect.bottom-3)*scale);
  const width=right-x,height=bottom-y;
  if(width<8||height<8||width>32768||height>32768||x>2147483647||y>2147483647)return hidden;
  return {x,y,width,height,visible:true};
}
export function webPaneVisible({panelHidden,documentHidden,dialogOpen,menuOpen,dragging,closing,restarting,running}){
  return !!running&&!panelHidden&&!documentHidden&&!dialogOpen&&!menuOpen&&!dragging&&!closing&&!restarting;
}
