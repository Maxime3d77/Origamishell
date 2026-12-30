// A file browser belongs to one authenticated SSH run, not to the mutable tab.
const pane=()=>({generation:0,path:null,selected:new Map()});
export function createScpWorkspace(sessionId){
  if(!sessionId)throw Error('Session SSH indisponible.');
  return {sessionId,panes:{local:pane(),remote:pane()}};
}
export function beginScpBrowse(workspace,side){
  const p=workspace.panes[side];
  p.path=null;p.selected.clear();
  return ++p.generation;
}
export function scpBrowseIsCurrent(workspace,side,generation){
  return workspace.panes[side].generation===generation;
}
export function completeScpBrowse(workspace,side,generation,path){
  if(!scpBrowseIsCurrent(workspace,side,generation))return false;
  const absolute=typeof path==='string'&&(path.startsWith('/')||
    (side==='local'&&/^[A-Za-z]:[\\/]/.test(path)));
  if(!absolute)throw Error('Chemin de dossier absolu requis.');
  workspace.panes[side].path=path;
  return true;
}
export function assertScpSession(workspace,sessionId){
  if(!workspace||workspace.sessionId!==sessionId)
    throw Error('La session SSH a changé. Fermez puis rouvrez le transfert SCP.');
  return workspace.sessionId;
}
// Empty stdout is a valid result for an empty GNU find listing.
export function parseScpListing(stdout){
  if(stdout==='')return [];
  const parts=stdout.split('\0');
  if(parts.pop()!==''||parts.length%2)throw Error('Liste distante invalide.');
  const entries=[];
  for(let i=0;i<parts.length;i+=2){
    const kind=parts[i],name=parts[i+1];
    if(!['d','f'].includes(kind)||!name||name==='.'||name==='..'||/[\\/\x00-\x1f\x7f\ufffd]/.test(name))continue;
    entries.push({kind,name});
  }
  return entries;
}
function scpJobs(direction,entries,target){
  return entries.map(entry=>({
    direction,source:entry.path,dest:target.replace(/\/$/,'')+'/'+entry.name,status:'En attente'
  }));
}
export function scpSelectionJobs(workspace,side){
  const source=workspace.panes[side],target=workspace.panes[side==='local'?'remote':'local'];
  if(!source.path||!target.path)throw Error('Ouvrez les dossiers source et destination avant de transférer.');
  return scpJobs(side==='local'?'upload':'download',[...source.selected.values()],target.path);
}
export function scpUploadJobs(workspace,entries){
  const target=workspace.panes.remote.path;
  if(!target)throw Error('Ouvrez le dossier distant avant de déposer des fichiers.');
  return scpJobs('upload',entries,target);
}
