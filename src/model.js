import {webProfileUrl,validCertificateSha256,validWebUsername} from './web-profile.js';
// Original palettes, shared by the shell, terminal, theme gallery and semantic colors.
const makeTheme=(label,background,foreground,cursor,selectionBackground,ansi)=>({
  label,background,foreground,cursor,selectionBackground,
  ...Object.fromEntries(['black','red','green','yellow','blue','magenta','cyan','white','brightBlack','brightRed','brightGreen','brightYellow','brightBlue','brightMagenta','brightCyan','brightWhite'].map((key,i)=>[key,ansi[i]]))
});
export const THEMES={
  graphite:makeTheme('Graphite Melon','#191c20','#ece9df','#ffca78','#4c4230',['#2c3036','#ff8591','#83d9a8','#ffca78','#88bbf3','#c9a8f3','#77d8dc','#f0ece4','#9b9eaa','#ffabb3','#a7f0c2','#ffe0ac','#b2d4ff','#e1caff','#b0eff1','#ffffff']),
  midnight:makeTheme('Midnight','#101722','#dce4ef','#47d9bb','#2e4a5d',['#182131','#f47783','#65d6a5','#e8bf72','#79aaff','#c19afa','#5cd7dd','#e3ecf7','#78879d','#ff9ba5','#8ef0c0','#ffdb9a','#a4c7ff','#d6b8ff','#92f0f3','#ffffff']),
  neon:makeTheme('Night Circuit','#211337','#eadcfb','#ff78dd','#59356f',['#2d2046','#ff718b','#68f5b5','#ffe081','#9ca7ff','#ff79dc','#58e9f8','#f3e5ff','#b19bd4','#ff9cae','#9affcd','#ffe9ac','#c3cbff','#ffb3ed','#a0f4ff','#ffffff']),
  phosphor:makeTheme('Phosphor 77','#0b1c12','#a6f5a1','#b5ff8b','#294d28',['#152b1b','#ff8d8d','#9bed83','#ffd780','#8ec7f2','#d3acfa','#9debe0','#d3f5c5','#6f9e75','#ffacac','#c4ffad','#ffe7ad','#aedcff','#e4caff','#b5ffeb','#efffe6']),
  amber:makeTheme('Amber Relay','#20170e','#ffdc9b','#ffc56b','#563c1d',['#342619','#f68b82','#b9df88','#ffd288','#a1bff7','#d7a8e8','#94e3d4','#ffe9c9','#ad926d','#ffae9f','#d6f7a4','#ffe4aa','#c3d8ff','#edc8fc','#bcf4e8','#fff5dc']),
  ocean:makeTheme('Deep Ocean','#0a1d2b','#d5edff','#64def2','#224a62',['#122e3f','#ff8099','#65e3b2','#f4ce80','#7eaeff','#c6a9ff','#71e6f4','#deefff','#829fbc','#ffa2b5','#a1f4cb','#ffe1a1','#afcbff','#e1cbff','#acf7ff','#ffffff']),
  sakura:makeTheme('Sakura Dusk','#251d2b','#f4e4ee','#ffaed1','#583d58',['#382b3e','#ff8499','#a8e3b2','#f3d09c','#a9bfff','#e8a9e3','#9de4e4','#f8e9f5','#b19cb7','#ffabbc','#c9f3cb','#ffe4b9','#d0dcff','#ffd0f6','#c9f4f4','#ffffff']),
  nord:makeTheme('Nord','#252e3d','#e5e9f0','#88c0d0','#43516a',['#3b4252','#f28b91','#a3be8c','#ebcb8b','#81a1c1','#b48ead','#88c0d0','#e5e9f0','#9cacc1','#ffacb0','#c3d9b1','#f5e1b4','#b0cae0','#d8b8d5','#b0dce4','#ffffff']),
  light:makeTheme('Clair','#f7f9fc','#253448','#0d8276','#c4e7e5',['#1a2331','#b91c3c','#007c51','#956700','#2457b0','#8558b5','#007985','#5b6573','#5c6877','#a61935','#087b4b','#805800','#214fa0','#7846a6','#08747c','#202d40'])
};
export const THEME_INFO={
  graphite:{description:'Anthracite mat · jaune melon',ui:['#191c20','#23262b','#2d3036','#373b41','#43474f','#f3eee3','#b2b1ad','#ffca78','#443a2b','#271c0c']},
  midnight:{description:'Ardoise et menthe',ui:['#0e1420','#141d2a','#1a2535','#223145','#28364a','#e5edf7','#91a1b7','#56d9b8','#173e39','#082c25']},
  neon:{description:'Violet profond · néons cyan et rose',ui:['#1b112c','#27183d','#32204c','#41295d','#50366d','#f2e7ff','#c0addd','#6eeaef','#353154','#102329']},
  phosphor:{description:'Écran monochrome vert phosphore',ui:['#0b1810','#13271a','#1a3422','#25442b','#35573a','#c8f5be','#97bf91','#a9f58c','#254728','#162b15']},
  amber:{description:'Terminal rétro ambre',ui:['#1c150f','#2b2014','#382a19','#47341e','#614728','#ffe5bb','#cdb68e','#ffc56b','#46321a','#291a0b']},
  ocean:{description:'Bleu abyssal et turquoise',ui:['#0b1a27','#122638','#1a3246','#224259','#365772','#e0f1ff','#a2bdd4','#70def4','#1d4655','#102e3a']},
  sakura:{description:'Rose poudré et prune',ui:['#211a29','#322539','#3d2c44','#4b3653','#62496a','#f7e9f4','#cdb5cd','#ffb1d4','#563650','#3c1831']},
  nord:{description:'Bleu polaire et gris froid',ui:['#252e3d','#2e394c','#354257','#42516a','#48566d','#eceff4','#b3bed0','#88c0d0','#344d5c','#132b35']},
  light:{description:'Clair et lisible en journée',ui:['#f4f7fb','#ffffff','#e9eff6','#dfe8f3','#d6e0ea','#202d40','#64758d','#087e6e','#d9f4ed','#ffffff'],light:true}
};
export const ANSI_KEYS=['black','red','green','yellow','blue','magenta','cyan','white','brightBlack','brightRed','brightGreen','brightYellow','brightBlue','brightMagenta','brightCyan','brightWhite'];
const validColor=c=>typeof c==='string'&&/^#[0-9a-f]{6}$/i.test(c);
function mix(a,b,f){return '#'+[1,3,5].map(i=>Math.round(parseInt(a.slice(i,i+2),16)*(1-f)+parseInt(b.slice(i,i+2),16)*f).toString(16).padStart(2,'0')).join('');}
function lightColor(c){return [.2126,.7152,.0722].reduce((r,w,i)=>r+w*parseInt(c.slice(1+i*2,3+i*2),16),0)>145;}
export function registerCustomThemes(themes=[]){
  for(const key of Object.keys(THEMES))if(key.startsWith('custom-')){delete THEMES[key];delete THEME_INFO[key];}
  for(const x of themes){
    if(!/^custom-[a-zA-Z0-9-]{1,57}$/.test(x.id)||!x.label||![x.background,x.foreground,x.accent].every(validColor)||x.ansi?.length!==16||!x.ansi.every(validColor))continue;
    const {background:bg,foreground:fg,accent}=x;
    THEMES[x.id]=makeTheme(x.label,bg,fg,accent,mix(bg,accent,.27),x.ansi);
    THEME_INFO[x.id]={description:'Thème personnalisé',light:lightColor(bg),ui:[bg,mix(bg,fg,.055),mix(bg,fg,.1),mix(bg,fg,.16),mix(bg,fg,.23),fg,mix(fg,bg,.32),accent,mix(bg,accent,.24),lightColor(accent)?'#171a20':'#ffffff']};
  }
}
export function connectionTree(groups){
  const root={name:'',path:'',hosts:[],children:new Map()};
  for(const [path,hosts] of groups){let node=root;
    for(const segment of path.split('/').map(s=>s.trim()).filter(Boolean)){const full=node.path?node.path+'/'+segment:segment;if(!node.children.has(segment))node.children.set(segment,{name:segment,path:full,hosts:[],children:new Map()});node=node.children.get(segment);}
    node.hosts.push(...hosts);
  }
  return root;
}
export function reorderIds(ids,from,to){if(from===to||!ids.includes(from)||!ids.includes(to))return ids.slice();const a=ids.slice(),at=a.indexOf(to);a.splice(a.indexOf(from),1);a.splice(at,0,from);return a;}
export function resolveTheme(key){return Object.hasOwn(THEMES,key)?key:'midnight';}
export function sessionTheme(globalTheme,hostTheme){return typeof hostTheme==='string'&&Object.hasOwn(THEMES,hostTheme)?hostTheme:resolveTheme(globalTheme);}
export function semanticPalette(key){
  const t=THEMES[resolveTheme(key)];
  return {error:t.red,warning:t.yellow,success:t.green,root:t.magenta,user:t.cyan,address:t.blue,comment:t.brightBlack};
}
export function defaultConfig() { return {hosts:[],workspaces:[],snippets:[],custom_themes:[],compact_mode:false,sidebar_width:260,split_ratio:50,theme:'midnight',font_size:14,language:'fr',smart_colors:true,auto_reconnect:false,copy_selection:true,crt_effects:false,vault_idle_minutes:30,cloud_url:"",cloud_username:"",cloud_mode:"nextcloud",cloud_folder:"",cloud_login_url:"",cloud_auto_backup:false,cloud_sync_minutes:0,cloud_keep_versions:0,cloud_quantum_required:false}; }
export function defaultRdp(){return {domain:'',width:1280,height:800,dynamic_resolution:true,smart_sizing:false,share_folder:'',share_drives:'',clipboard:true,fullscreen:false,multimon:false,audio:false,auto_reconnect:true,certificate:'strict',security:'nla',resolution_mode:'custom',color_depth:0,network:'auto',keyboard:'auto',monitors:'',microphone:false,compression:true,wallpaper:false,admin_session:false,notes:'',view_mode:'separate'};}
export function validateHost(host) {
  if(!['prefer','require'].includes(host.quantum_policy??'prefer'))return 'Politique post-quantique invalide.';
  if (!host.name.trim()) return 'Le nom est obligatoire.';
  if (!/^[a-zA-Z0-9._:-]+$/.test(host.address) || host.address.startsWith('-') || host.address.length > 253) return 'Adresse invalide.';
  if(!['ssh','rdp','vnc','web'].includes(host.protocol??'ssh'))return 'Protocole invalide.';
  if(host.web_embedded!==undefined&&typeof host.web_embedded!=='boolean')return 'Mode web intégré invalide.';
  if(host.web_embedded&&host.protocol!=='web')return 'Mode web intégré réservé aux profils HTTPS.';
  if(host.web_certificate_sha256!==undefined&&host.web_certificate_sha256!==''&&(host.protocol!=='web'||!validCertificateSha256(host.web_certificate_sha256)))return 'Empreinte de certificat HTTPS invalide.';
  if(host.web_auto_login!==undefined&&typeof host.web_auto_login!=='boolean')return 'Connexion web automatique invalide.';
  if(host.web_auto_login&&(host.protocol!=='web'||!host.credential_id))return 'Connexion web automatique réservée aux profils HTTPS associés au coffre.';
  if(host.protocol==='web'){
    if(host.identity||host.tmux)return 'Web : clé SSH et tmux non autorisés.';
    if(host.credential_id?!validWebUsername(host.username):!!host.username)return 'Utilisateur HTTPS du coffre invalide.';
    try{webProfileUrl(host);}catch(e){return String(e.message||e);}
  }else if(host.protocol==='vnc'){
    if(host.username||host.identity||host.credential_id||host.tmux)return 'VNC utilise uniquement les identifiants saisis dans TigerVNC.';
  }else if(host.protocol==='rdp'){
    const r={...defaultRdp(),...host.rdp};
    if(!host.username.trim()||host.username.length>100||host.username.startsWith('-')||/[\x00-\x1f\x7f/]/.test(host.username))return 'Utilisateur RDP invalide.';
    if(host.identity)return 'Une clé SSH ne peut pas être utilisée pour le RDP.';
    if(!Number.isInteger(r.width)||r.width<640||r.width>8192||!Number.isInteger(r.height)||r.height<480||r.height>8192)return 'Résolution RDP invalide.';
    if(r.share_folder&&(!r.share_folder.startsWith('/')||/[,\x00-\x1f\x7f]/.test(r.share_folder)))return 'Dossier partagé invalide (chemin absolu, sans virgule).';
    if(r.share_drives&&(!/^[A-Z](,[A-Z])*$/.test(r.share_drives)||new Set(r.share_drives.split(',')).size!==r.share_drives.split(',').length))return 'Lecteurs partagés invalides (lettres uniques, ex. D,E).';
    if(!['separate','embedded'].includes(r.view_mode)||!['custom','screen','window'].includes(r.resolution_mode)||![0,16,24,32].includes(r.color_depth)||!['auto','lan','wan','broadband','broadband-low','broadband-high','modem'].includes(r.network)||!['auto','fr','us','gb','de','be','ch','es','it'].includes(r.keyboard)||r.notes.length>4096)return 'Options avancées RDP invalides.';
    if(r.monitors&&(r.monitors.length>128||!r.monitors.split(',').every(i=>/^\d+$/.test(i)&&Number(i)<=63)))return 'Identifiants des écrans invalides (ex. 0,1).';
    if(r.domain.length>255||/[\s/\\]/.test(r.domain)||!['strict','tofu','ignore'].includes(r.certificate)||!['nla','tls','auto','rdp'].includes(r.security))return 'Options RDP invalides.';
  }else if (!/^[a-zA-Z0-9_.-]+$/.test(host.username) || host.username.startsWith('-')) return 'Utilisateur invalide.';
  if (!Number.isInteger(host.port) || host.port < 1 || host.port > 65535) return 'Le port doit être compris entre 1 et 65535.';
  return '';
}
export function groupedHosts(hosts, query='', favorites=false) {
  const groups = new Map(), q=query.toLocaleLowerCase().trim();
  for (const host of hosts) {
    if (favorites && !host.favorite) continue;
    if (q && ![host.name, host.address, host.username,host.group,host.environment,host.protocol||"ssh",host.rdp?.domain,host.web_path].some(v=>String(v||'').toLocaleLowerCase().includes(q))) continue;
    const group = host.group || 'Sans groupe';
    if (!groups.has(group)) groups.set(group, []);
    groups.get(group).push(host);
  }
  return [...groups.entries()].sort(([a],[b])=>a.localeCompare(b,'fr')).map(([name,hosts])=>[name,hosts.sort((a,b)=>a.name.localeCompare(b.name,'fr'))]);
}
export function bytesFromBase64(base64) { return Uint8Array.from(atob(base64), c => c.charCodeAt(0)); }
