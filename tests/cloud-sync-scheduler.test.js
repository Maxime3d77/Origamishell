import test from 'node:test';
import assert from 'node:assert/strict';
import {syncDestination,syncJob} from '../src/cloud-sync-scheduler.js';
const ready={enabled:true,conflict:false,busy:false,dialog:false,tabs:0,deferred:false,next:100,now:100};
test('Nextcloud automatic compare/push continues during sessions',()=>{
  assert.equal(syncJob({...ready,tabs:6}),'background');
  assert.equal(syncJob(ready),'background');
  assert.equal(syncJob({...ready,now:99,tabs:2}),null);
});
test('remote apply is deferred while sessions or dialogs are active',()=>{
  assert.equal(syncJob({...ready,deferred:true,tabs:4}),'background');
  assert.equal(syncJob({...ready,deferred:true,tabs:1,now:99}),null);
  assert.equal(syncJob({...ready,deferred:true,dialog:true}),null);
  assert.equal(syncJob({...ready,deferred:true,now:99}),'apply');
});
test('disabled, conflicting and busy schedules do not run',()=>{
  for(const guard of [{enabled:false},{conflict:true},{busy:true},{dialog:true}]){
    assert.equal(syncJob({...ready,deferred:true,...guard}),null);
  }
});
test('destination scope changes clear pending decisions, not interval changes',()=>{
  const config={cloud_mode:'nextcloud',cloud_url:'https://cloud.example/one',cloud_username:'user',cloud_quantum_required:false,cloud_sync_minutes:5};
  assert.equal(syncDestination(config),syncDestination({...config,cloud_sync_minutes:30}));
  for(const different of [{cloud_mode:'folder'},{cloud_url:'https://cloud.example/two'},{cloud_username:'other'},{cloud_quantum_required:true}]){
    assert.notEqual(syncDestination(config),syncDestination({...config,...different}));
  }
});
