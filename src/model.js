export const THEMES = {
  midnight: {label:'Midnight', background:'#101722', foreground:'#dce4ef', cursor:'#47d9bb', selectionBackground:'#2e4a5d', black:'#182131', red:'#f47783', green:'#65d6a5', yellow:'#e8bf72', blue:'#79aaff', magenta:'#c19afa', cyan:'#5cd7dd', white:'#e3ecf7', brightBlack:'#718096', brightRed:'#ff9ba5', brightGreen:'#8ef0c0', brightYellow:'#ffdb9a', brightBlue:'#a4c7ff', brightMagenta:'#d6b8ff', brightCyan:'#92f0f3', brightWhite:'#ffffff'},
  nord: {label:'Nord',background:'#252e3d',foreground:'#e5e9f0',cursor:'#88c0d0',selectionBackground:'#43516a',black:'#3b4252',red:'#bf616a',green:'#a3be8c',yellow:'#ebcb8b',blue:'#81a1c1',magenta:'#b48ead',cyan:'#88c0d0',white:'#e5e9f0'},
  light: {label:'Clair',background:'#f7f9fc',foreground:'#253448',cursor:'#0d9488',selectionBackground:'#c4e7e5',black:'#1a2331',red:'#b91c3c',green:'#007c51',yellow:'#956700',blue:'#2457b0',magenta:'#8558b5',cyan:'#00818b',white:'#6b7280'}
};
export function defaultConfig() { return {hosts:[],workspaces:[],theme:'midnight',font_size:14,language:'fr',smart_colors:true,auto_reconnect:false}; }
export function validateHost(host) {
  if (!host.name.trim()) return 'Le nom est obligatoire.';
  if (!/^[a-zA-Z0-9._:-]+$/.test(host.address) || host.address.startsWith('-') || host.address.length > 253) return 'Adresse SSH invalide.';
  if (!/^[a-zA-Z0-9_.-]+$/.test(host.username) || host.username.startsWith('-')) return 'Utilisateur invalide.';
  if (!Number.isInteger(host.port) || host.port < 1 || host.port > 65535) return 'Le port doit être compris entre 1 et 65535.';
  return '';
}
export function groupedHosts(hosts, query='', favorites=false) {
  const groups = new Map(), q=query.toLocaleLowerCase().trim();
  for (const host of hosts) {
    if (favorites && !host.favorite) continue;
    if (q && ![host.name, host.address, host.username,host.group,host.environment].some(v=>String(v||'').toLocaleLowerCase().includes(q))) continue;
    const group = host.group || 'Sans groupe';
    if (!groups.has(group)) groups.set(group, []);
    groups.get(group).push(host);
  }
  return [...groups.entries()].sort(([a],[b])=>a.localeCompare(b,'fr')).map(([name,hosts])=>[name,hosts.sort((a,b)=>a.name.localeCompare(b.name,'fr'))]);
}
export function bytesFromBase64(base64) { return Uint8Array.from(atob(base64), c => c.charCodeAt(0)); }
