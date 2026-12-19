import test from 'node:test';
import assert from 'node:assert/strict';
import {defaultConfig,validateHost,groupedHosts,bytesFromBase64,THEMES} from '../src/model.js';
const host={id:'a',name:'Prod',address:'sd-cardano',username:'root',port:22,group:'SD',favorite:true};
test('host validation',()=>{assert.equal(validateHost(host),'');assert.ok(validateHost({...host,address:'-oProxyCommand'}));assert.ok(validateHost({...host,port:65536}));assert.equal(validateHost({...host,address:'2001:db8::1'}),'');});
test('groups and search',()=>{assert.equal(groupedHosts([host],'cardano',true)[0][0],'SD');assert.deepEqual(groupedHosts([host],'missing'),[]);assert.deepEqual(groupedHosts([{...host,favorite:false}],'',true),[]);});
test('base64 preserves UTF-8 bytes',()=>assert.deepEqual([...bytesFromBase64('w6k=')],[195,169]));
test('default theme valid',()=>assert.ok(THEMES[defaultConfig().theme]));
