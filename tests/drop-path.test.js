import test from 'node:test';
import assert from 'node:assert/strict';
import {parseOsc7,matchesOscHost,dropPosition,bashCwdHook} from '../src/drop-path.js';
test('OSC7 reports only valid absolute URI paths',()=>{
  assert.deepEqual(parseOsc7('file://server.example/var/www/mes%20fichiers/%C3%A9%25'),{host:'server.example',path:'/var/www/mes fichiers/é%'});
  for(const s of ['file:///tmp','file://host','https://host/tmp','file://host/%00','file://host/%1B','file://host/%','file://host/%5Ctmp','file://host:abc'])assert.equal(parseOsc7(s),null);
  assert.deepEqual(parseOsc7('file://[2001:db8::1]/tmp'),{host:'2001:db8::1',path:'/tmp'});
});
test('reported host must match connection address or verified hostname',()=>{
  const report=parseOsc7('file://db01.example./tmp');
  assert.equal(matchesOscHost(report,['10.1.1.10','DB01.EXAMPLE']),true);
  assert.equal(matchesOscHost(report,['db02.example']),false);
  assert.equal(matchesOscHost(null,['db01']),false);
});
test('native drop physical coordinates follow webview scale',()=>{
  assert.deepEqual(dropPosition({x:300,y:150},1.5),{x:200,y:100});
  assert.equal(dropPosition({x:NaN,y:0},1),null);
  assert.match(bashCwdHook,/PROMPT_COMMAND/);
});
