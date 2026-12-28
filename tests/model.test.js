import test from 'node:test';
import assert from 'node:assert/strict';
import {defaultConfig,validateHost,groupedHosts,bytesFromBase64,THEMES} from '../src/model.js';
const host={id:'a',name:'Prod',address:'sd-cardano',username:'root',port:22,group:'SD',favorite:true};
test('host validation',()=>{assert.equal(validateHost(host),'');assert.ok(validateHost({...host,address:'-oProxyCommand'}));assert.ok(validateHost({...host,port:65536}));assert.equal(validateHost({...host,address:'2001:db8::1'}),'');});
test('groups and search',()=>{assert.equal(groupedHosts([host],'cardano',true)[0][0],'SD');assert.deepEqual(groupedHosts([host],'missing'),[]);assert.deepEqual(groupedHosts([{...host,favorite:false}],'',true),[]);});
test('base64 preserves UTF-8 bytes',()=>assert.deepEqual([...bytesFromBase64('w6k=')],[195,169]));
test('default theme valid',()=>assert.ok(THEMES[defaultConfig().theme]));
import {semanticRanges,transportLost} from '../src/smart-color.js';
import {parseMonitor} from '../src/remote-ui.js';
test('semantic coloring prioritizes failures over success',()=>{const text='not running; enabled; ERROR; root@server: 10.1.2.3';const found=semanticRanges(text).map(x=>[text.slice(x.start,x.end),x.kind]);assert.deepEqual(found,[['not running','error'],['enabled','success'],['ERROR','error'],['root@server','root'],['10.1.2.3','address']]);});
test('reconnect only after recognized transport loss',()=>{assert.equal(transportLost(255,'client_loop: send disconnect: Broken pipe'),true);assert.equal(transportLost(255,'Permission denied'),false);assert.equal(transportLost(0,'Broken pipe'),false)});
test('monitoring parses CPU, memory, disk, uptime and load',()=>{const output='LOAD 1.0 0.5 0.2\nUPTIME 86500\nMEM 1000 300\nDISK 1000 800\nCPU1 1 1 1 10 0 0 0 0\nCPU2 3 2 2 16 0 0 0 0\n';let m=parseMonitor(output);assert.equal(m.find(x=>x.label==='RAM').percent,70);assert.equal(m.find(x=>x.label==='CPU').percent,40);assert.equal(m.find(x=>x.label==='Disque /').percent,80);});

import {THEME_INFO,resolveTheme,semanticPalette} from '../src/model.js';
function luminance(hex){const values=hex.slice(1).match(/../g).map(x=>parseInt(x,16)/255).map(x=>x<=.04045?x/12.92:((x+.055)/1.055)**2.4);return values[0]*.2126+values[1]*.7152+values[2]*.0722;}
function contrast(a,b){const x=luminance(a),y=luminance(b);return (Math.max(x,y)+.05)/(Math.min(x,y)+.05);}
test('all themes have 16 ANSI colors and readable semantic diagnostics',()=>{
 for(const [key,t] of Object.entries(THEMES)){
   assert.equal(THEME_INFO[key].ui.length,10);
   for(const color of Object.values(t).slice(1))assert.match(color,/^#[0-9a-f]{6}$/i);
   assert.equal(Object.keys(t).length,21);
   for(const [kind,color] of Object.entries(semanticPalette(key)))assert.ok(contrast(color,t.background)>=4.5,key+': '+kind);
   assert.ok(contrast(t.foreground,t.background)>=4.5,key+': terminal');
   assert.ok(contrast(THEME_INFO[key].ui[7],THEME_INFO[key].ui[9])>=4.5,key+': primary button');
 }
 assert.equal(resolveTheme('missing'),'midnight');
 assert.equal(resolveTheme('__proto__'),'midnight');
 assert.equal(defaultConfig().crt_effects,false);
});

import {sessionTheme} from '../src/model.js';
test('profile theme overrides the global palette, unset and unknown inherit safely',()=>{
  assert.equal(sessionTheme('graphite','neon'),'neon');
  assert.equal(sessionTheme('graphite',''),'graphite');
  assert.equal(sessionTheme('graphite','old-theme'),'graphite');
  assert.equal(sessionTheme('unknown','__proto__'),'midnight');
  assert.equal(sessionTheme('light',undefined),'light');
});

import {defaultRdp} from '../src/model.js';
test('RDP profiles accept Active Directory accounts and safe display defaults',()=>{
 const rdp={...host,protocol:'rdp',username:'alice@example.org',port:3389,rdp:defaultRdp()};
 assert.equal(validateHost(rdp),'');
 assert.equal(groupedHosts([rdp],'rdp')[0][1].length,1);
 assert.ok(rdp.rdp.clipboard&&rdp.rdp.dynamic_resolution);
 assert.ok(validateHost({...rdp,rdp:{...rdp.rdp,width:1}}));
 assert.equal(rdp.rdp.certificate,'strict');
 assert.equal(validateHost({...rdp,rdp:{...rdp.rdp,certificate:'ignore'}}),'');
 assert.ok(validateHost({...rdp,rdp:{...rdp.rdp,certificate:'arbitrary'}}));
 assert.ok(validateHost({...rdp,rdp:{...rdp.rdp,share_folder:'relative'}}));
 assert.ok(validateHost({...rdp,identity:'/home/user/.ssh/id_ed25519'}));
});

test('advanced RDP display and security options are validated',()=>{
 const rdp={...host,protocol:'rdp',username:'alice',port:3389,rdp:{...defaultRdp(),resolution_mode:'screen',color_depth:32,keyboard:'fr',network:'lan',monitors:'0,1',security:'auto'}};
 assert.equal(validateHost(rdp),'');
 assert.equal(validateHost({...rdp,rdp:{...rdp.rdp,security:'rdp'}}),'');
 for(const patch of [{security:'bogus'},{color_depth:128},{monitors:'0,/cert:ignore'},{keyboard:'bogus'},{network:'bogus'}]){
  assert.ok(validateHost({...rdp,rdp:{...rdp.rdp,...patch}}));
 }
});

import {connectionTree,reorderIds,registerCustomThemes,ANSI_KEYS} from '../src/model.js';
test('nested server groups preserve hosts at intermediate levels',()=>{
  const tree=connectionTree(groupedHosts([{...host,group:'Production'},{...host,id:'b',group:'Production/Linux/Mail'},{...host,id:'c',group:'Recette/Windows'}]));
  assert.equal(tree.children.get('Production').hosts.length,1);
  assert.equal(tree.children.get('Production').children.get('Linux').children.get('Mail').hosts[0].id,'b');
});
test('tab drag reorders without duplicating or losing sessions',()=>{
  assert.deepEqual(reorderIds(['a','b','c'],'a','c'),['b','c','a']);
  assert.deepEqual(reorderIds(['a','b','c'],'c','a'),['c','a','b']);
  assert.deepEqual(reorderIds(['a','b'],'x','b'),['a','b']);
});
test('custom themes support host overrides and preserve built-ins',()=>{
  const theme={id:'custom-test',label:'My theme',background:'#111122',foreground:'#efefef',accent:'#ffca78',ansi:ANSI_KEYS.map(k=>THEMES.graphite[k])};
  registerCustomThemes([theme,{...theme,id:'graphite'}]);assert.equal(THEMES['custom-test'].background,'#111122');assert.equal(sessionTheme('midnight','custom-test'),'custom-test');assert.equal(THEMES.graphite.label,'Graphite Melon');registerCustomThemes([]);assert.equal(sessionTheme('midnight','custom-test'),'midnight');
});

test('RDP Windows : partage de lecteurs explicites uniquement',()=>{
 const rdp={...host,protocol:'rdp',port:3389};
 for(const drives of ['','D,E','C'])assert.equal(validateHost({...rdp,rdp:{share_drives:drives}}),'');
 for(const drives of ['*','C:','D,D','d','D,','C\nredirectclipboard:i:1'])assert.ok(validateHost({...rdp,rdp:{share_drives:drives}}));
});

test('VNC profile requires viewer authentication only',()=>{
 const vnc={...host,protocol:'vnc',username:'',port:5900,credential_id:'',identity:'',tmux:false};
 assert.equal(validateHost(vnc),'');
 assert.ok(validateHost({...vnc,username:'root'}));
 assert.ok(validateHost({...vnc,credential_id:'secret'}));
 assert.ok(validateHost({...vnc,tmux:true}));
});
