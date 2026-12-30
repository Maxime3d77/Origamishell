import test from 'node:test';
import assert from 'node:assert/strict';
import {createScpWorkspace,beginScpBrowse,completeScpBrowse,assertScpSession,scpSelectionJobs,scpUploadJobs,parseScpListing} from '../src/scp-workspace.js';

const opened=(local='/home/test',remote='/var/tmp')=>{
  const w=createScpWorkspace('run-a');
  completeScpBrowse(w,'local',beginScpBrowse(w,'local'),local);
  completeScpBrowse(w,'remote',beginScpBrowse(w,'remote'),remote);
  return w;
};
test('SCP: navigation invalidates the old directory and selection immediately',()=>{
  const w=opened();
  w.panes.remote.selected.set('/var/tmp/test',{path:'/var/tmp/test',name:'test'});
  const g=beginScpBrowse(w,'remote');
  assert.equal(w.panes.remote.path,null);
  assert.equal(w.panes.remote.selected.size,0);
  assert.throws(()=>scpSelectionJobs(w,'local'),/source et destination/);
  assert.throws(()=>scpUploadJobs(w,[]),/dossier distant/);
  assert.equal(completeScpBrowse(w,'remote',g-1,'/stale'),false);
  assert.equal(w.panes.remote.path,null);
  assert.equal(completeScpBrowse(w,'remote',g,'/new'),true);
  assert.equal(w.panes.remote.path,'/new');
});
test('SCP: a new dialog or SSH reconnection cannot inherit a previous session',()=>{
  const old=opened(),fresh=createScpWorkspace('run-b');
  old.panes.local.selected.set('/home/test/file',{path:'/home/test/file',name:'file'});
  assert.equal(fresh.panes.local.selected.size,0);
  assert.equal(fresh.panes.remote.path,null);
  assert.equal(assertScpSession(old,'run-a'),'run-a');
  assert.throws(()=>assertScpSession(old,'run-b'),/session SSH a changé/);
  assert.throws(()=>assertScpSession(null,'run-a'),/session SSH a changé/);
});
test('SCP: selection generates paths for the confirmed directory, including Windows',()=>{
  const w=opened('C:/Users/Test','/');
  w.panes.local.selected.set('C:/Users/Test/File.txt',{path:'C:/Users/Test/File.txt',name:'File.txt'});
  w.panes.remote.selected.set('/Dossier',{path:'/Dossier',name:'Dossier'});
  assert.deepEqual(scpSelectionJobs(w,'local'),[{direction:'upload',source:'C:/Users/Test/File.txt',dest:'/File.txt',status:'En attente'}]);
  assert.deepEqual(scpSelectionJobs(w,'remote'),[{direction:'download',source:'/Dossier',dest:'C:/Users/Test/Dossier',status:'En attente'}]);
});
test('SCP: native drops use the confirmed distant directory without a local browsing requirement',()=>{
  const w=createScpWorkspace('run-a');
  completeScpBrowse(w,'remote',beginScpBrowse(w,'remote'),'/var/tmp');
  const items=[{path:'C:/Docs/Projet',name:'Projet',kind:'directory'}];
  assert.deepEqual(scpUploadJobs(w,items),[{direction:'upload',source:'C:/Docs/Projet',dest:'/var/tmp/Projet',status:'En attente'}]);
  beginScpBrowse(w,'remote');
  assert.throws(()=>scpUploadJobs(w,items),/dossier distant/);
});
test('SCP: GNU find empty output, file names, unsupported entries, malformed output',()=>{
  assert.deepEqual(parseScpListing(''),[]);
  const list=['d','dossier vide','f',"fichier é'",'l','lien','f','..','f','bad/name','f','bad\\name','f','bad\uFFFDname',''].join('\0');
  assert.deepEqual(parseScpListing(list),[{kind:'d',name:'dossier vide'},{kind:'f',name:"fichier é'"}]);
  assert.throws(()=>parseScpListing('f\0bad'),/Liste distante invalide/);
  assert.throws(()=>parseScpListing('f\0'),/Liste distante invalide/);
});
