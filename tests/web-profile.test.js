import test from 'node:test';
import assert from 'node:assert/strict';
import {webProfileUrl,webProfileConnectable} from '../src/web-profile.js';
import {validateHost,groupedHosts} from '../src/model.js';

const host={id:'web-a',name:'iLO de recette',protocol:'web',address:'ilo.example.org',port:443,username:'',identity:'',credential_id:'',tmux:false,group:'Administration',favorite:true};

test('HTTPS profiles use a restricted origin with optional initial path and port',()=>{
  assert.equal(webProfileUrl(host),'https://ilo.example.org/');
  assert.equal(webProfileConnectable({...host,address:'192.0.2.1',port:8006,web_path:'/login'}),'https://192.0.2.1:8006/login');
  assert.equal(webProfileUrl({...host,address:'2001:db8::1',port:8443,web_path:'/page de test'}),'https://[2001:db8::1]:8443/page%20de%20test');
  assert.equal(validateHost(host),'');
  assert.equal(groupedHosts([{...host,web_path:'/console'}],'console',true)[0][1].length,1);
});

test('reject ambiguous addresses, reserved webview origins and unsafe initial paths',()=>{
  for(const address of ['https://ilo.example.org','foo/bar','admin@host','foo:443','-foo','tauri.localhost.','ipc.localhost','asset.localhost','[::1]','']){
    assert.throws(()=>webProfileUrl({...host,address}),undefined,address);
    assert.ok(validateHost({...host,address}),address);
  }
  for(const web_path of ['relative','//other.example.org','/login?token=secret','/login#fragment','/path\\else','/line\n','/control\u007f']){
    assert.throws(()=>webProfileUrl({...host,web_path}),undefined,JSON.stringify(web_path));
  }
  for(const port of [0,65536,443.5,'443'])assert.throws(()=>webProfileUrl({...host,port}));
});

test('web cannot use a vault account, SSH key, username or tmux; strict PQ fails closed',()=>{
  for(const patch of [{credential_id:'vault-id'},{username:'admin'},{identity:'/path/key'},{tmux:true}])assert.ok(validateHost({...host,...patch}));
  assert.equal(validateHost({...host,quantum_policy:'require'}),'');
  assert.throws(()=>webProfileConnectable({...host,quantum_policy:'require'}),/post-quantique/);
  assert.throws(()=>webProfileConnectable({...host,protocol:'ssh'}),/profil/i);
  assert.equal(validateHost({id:'ssh',name:'SSH',address:'server',port:22,username:'root'}),'');
  assert.ok(validateHost({...host,protocol:'unknown'}));
});
