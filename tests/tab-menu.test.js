import test from 'node:test';
import assert from 'node:assert/strict';
import {duplicateSshHost} from '../src/tab-menu.js';
test('duplicate creates an independent SSH profile snapshot',()=>{
  const t={mode:'ssh',host:{id:'saved-host',address:'test.example.org',credential_id:'account',tmux:true,rdp:{notes:'test'}}};
  const h=duplicateSshHost(t);
  assert.notEqual(h,t.host);assert.notEqual(h.rdp,t.host.rdp);
  assert.equal(h.id,t.host.id);assert.equal(h.credential_id,'account');assert.equal(h.tmux,false);assert.equal(t.host.tmux,true);
  assert.equal(duplicateSshHost(t,true).tmux,true);
  assert.equal(duplicateSshHost({mode:'rdp',host:t.host}),null);
});
