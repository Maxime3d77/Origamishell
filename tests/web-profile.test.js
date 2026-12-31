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

test('web requires a bound username and password account, excludes SSH key and tmux; strict PQ fails closed',()=>{
  for(const patch of [{credential_id:'vault-id'},{username:'admin'},{identity:'/path/key'},{tmux:true}])assert.ok(validateHost({...host,...patch}));
  assert.equal(validateHost({...host,quantum_policy:'require'}),'');
  assert.throws(()=>webProfileConnectable({...host,quantum_policy:'require'}),/post-quantique/);
  assert.throws(()=>webProfileConnectable({...host,protocol:'ssh'}),/profil/i);
  assert.equal(validateHost({id:'ssh',name:'SSH',address:'server',port:22,username:'root'}),'');
  assert.ok(validateHost({...host,protocol:'unknown'}));
});

import {webViewport,webPaneVisible} from '../src/web-profile.js';
test('web embedding is opt-in and rejected on other protocols',()=>{
  assert.equal(validateHost(host),'');
  assert.equal(validateHost({...host,web_embedded:true}),'');
  assert.ok(validateHost({...host,web_embedded:'true'}));
  assert.ok(validateHost({...host,protocol:'ssh',username:'root',web_embedded:true}));
});
test('native web view is confined to the pane under DPI scaling and split layout',()=>{
  const rect={left:300,top:100,right:900,bottom:600},ext={width:800,height:500};
  assert.deepEqual(webViewport(rect,1.5,ext,true),{x:455,y:155,width:745,height:595,visible:true});
  for(const [r,scale,v,visible] of [[rect,1,ext,false],[{...rect,right:301},1,ext,true],[rect,0,ext,true],[{...rect,left:NaN},1,ext,true],[rect,1,{width:0,height:500},true]]){
    assert.equal(webViewport(r,scale,v,visible).visible,false);
  }
  const split=webViewport({left:500,top:100,right:800,bottom:500},1,ext,true);
  assert.deepEqual(split,{x:503,y:103,width:294,height:394,visible:true});
});
test('browser is hidden for dialogs, menus, hidden tabs, drag or teardown',()=>{
  assert.equal(webPaneVisible({running:true}),true);
  for(const flag of ['panelHidden','documentHidden','dialogOpen','menuOpen','dragging','closing','restarting']){
    assert.equal(webPaneVisible({running:true,[flag]:true}),false,flag);
  }
  assert.equal(webPaneVisible({running:false}),false);
});

import {normalizeCertificateSha256,validCertificateSha256,certificateExceptionNeedsConfirmation} from '../src/web-profile.js';
test('HTTPS exception uses canonical exact SHA-256, strict by default',()=>{
  const pin='ab'.repeat(32);
  assert.equal(normalizeCertificateSha256(''), '');
  assert.equal(normalizeCertificateSha256('AB'.repeat(32)),pin);
  assert.equal(normalizeCertificateSha256(Array(32).fill('AB').join(':')),pin);
  assert.equal(validCertificateSha256(pin),true);
  for(const wrong of ['*','ab','ab:'.repeat(32),'AB'.repeat(32),'z'.repeat(64),null]){
    assert.equal(validCertificateSha256(wrong),false);
    assert.ok(validateHost({...host,web_certificate_sha256:wrong}));
  }
  assert.equal(validateHost({...host,web_certificate_sha256:pin}),'');
  assert.ok(validateHost({...host,protocol:'ssh',username:'root',web_certificate_sha256:pin}));
  assert.throws(()=>normalizeCertificateSha256('SHA256:'+pin));
  assert.throws(()=>webProfileConnectable({...host,web_certificate_sha256:'*'}));
});
test('new or changed HTTPS certificate exception requires explicit confirmation',()=>{
  const saved={...host,web_certificate_sha256:'ab'.repeat(32)};
  assert.equal(certificateExceptionNeedsConfirmation(host,saved),true);
  assert.equal(certificateExceptionNeedsConfirmation(saved,{...saved,web_path:'/console'}),false);
  assert.equal(certificateExceptionNeedsConfirmation(saved,{...saved,address:'other.example.org'}),true);
  assert.equal(certificateExceptionNeedsConfirmation(saved,{...saved,port:8443}),true);
  assert.equal(certificateExceptionNeedsConfirmation(saved,{...saved,web_certificate_sha256:'cd'.repeat(32)}),true);
  assert.equal(certificateExceptionNeedsConfirmation(saved,{...saved,web_certificate_sha256:''}),false);
});

import {webLoginNeedsConfirmation,validWebUsername} from '../src/web-profile.js';
test('web credential binding and auto-login are opt-in and validated',()=>{
  const bound={...host,credential_id:'pw',username:'root@pam',web_auto_login:true};
  assert.equal(validateHost(bound),'');
  assert.equal(validateHost({...bound,web_auto_login:false}),'');
  assert.ok(validateHost({...bound,web_auto_login:'true'}));
  assert.ok(validateHost({...bound,credential_id:''}));
  assert.ok(validateHost({...bound,username:''}));
  assert.ok(validateHost({...host,web_auto_login:true}));
  assert.ok(validateHost({...bound,protocol:'ssh',username:'root'}));
  assert.ok(validWebUsername('admin@example.test'));
  assert.ok(!validWebUsername('admin\nroot'));
  assert.equal(webLoginNeedsConfirmation(host,bound),true);
  assert.equal(webLoginNeedsConfirmation(bound,{...bound,web_embedded:true}),false);
  for(const patch of [{credential_id:'other'},{username:'other'},{web_auto_login:false},{address:'other.test'},{port:8443},{web_path:'/other'},{web_certificate_sha256:'a'.repeat(64)}]){
    assert.equal(webLoginNeedsConfirmation(bound,{...bound,...patch}),true);
  }
  assert.equal(webLoginNeedsConfirmation(bound,{...bound,credential_id:'',username:'',web_auto_login:false}),false);
});
