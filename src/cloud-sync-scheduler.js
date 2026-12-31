// Scheduling policy shared by the UI and regression tests. Background passes
// never ask the backend to apply a remote snapshot; only an idle foreground
// pass after a deferred pull may do so.
export function syncDestination(config) {
  return JSON.stringify([config.cloud_mode,config.cloud_url,config.cloud_username,!!config.cloud_quantum_required]);
}

export function syncJob({enabled,conflict,busy,dialog,tabs,deferred,next,now}) {
  if(!enabled||conflict||busy||dialog)return null;
  if(deferred&&!tabs)return 'apply';
  return now>=next?'background':null;
}
