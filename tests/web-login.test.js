import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import vm from 'node:vm';
const script=readFileSync(new URL('../core/src/web_login.js',import.meta.url),'utf8');
const origin='https://ilo.example.test';
const username='admin',password='synthetic\"\\secret';
function fixture({url=origin+'/',method='post',action='/login',target='',noForm=false,frame=false,override=false,otp=false}={}){
  class Form{
    constructor(){this.method=method;this.target=target;this.submitted=0;this.elements=[];}
    getAttribute(name){return name==='action'?action:null;}
    requestSubmit(){this.submitted++;}
  }
  class Input{
    constructor(type,name,form){Object.assign(this,{type,name,id:name,form,autocomplete:'',disabled:false,readOnly:false,isConnected:true,maxLength:-1,events:[],_value:'',overrides:[]});}
    get value(){return this._value;}
    set value(v){this._value=v;}
    closest(){return null;}
    getClientRects(){return [1];}
    dispatchEvent(event){this.events.push(event.type);}
    hasAttribute(name){return this.overrides.includes(name);}
  }
  const form=noForm?null:new Form();
  const user=new Input('text','login_username',form),pass=new Input('password','login_password',form);
  const fields=[user,pass];
  if(otp){const mfa=new Input('text','otp',form);mfa.autocomplete='one-time-code';fields.push(mfa);}
  if(form){form.elements=[...fields];if(override){const button=new Input('submit','login',form);button.overrides=['formaction'];form.elements.push(button);}}
  const location=new URL(url),window={};window.top=frame?{}:window;
  const document={readyState:'complete',baseURI:url,querySelectorAll:()=>fields};
  const context=vm.createContext({window,location,document,URL,HTMLInputElement:Input,HTMLFormElement:Form,
    getComputedStyle:()=>({visibility:'visible',display:'inline-block'}),Event:class{constructor(type){this.type=type;}}});
  return {user,pass,fields,form,Input,run:(submit=false)=>vm.runInContext('('+script+')(...'+JSON.stringify([origin,username,password,submit])+')',context)};
}
test('manual HTTPS fill sets two inputs but does not submit',()=>{
  const f=fixture();assert.equal(f.run(),'filled');assert.equal(f.user.value,username);assert.equal(f.pass.value,password);
  assert.deepEqual(f.pass.events,['input','change']);assert.equal(f.form.submitted,0);
});
test('opt-in auto-login requests only one same-origin POST submission',()=>{
  const f=fixture();assert.equal(f.run(true),'submitted');assert.equal(f.form.submitted,1);
  assert.equal(f.run(true),'occupied');assert.equal(f.form.submitted,1);
});
test('wrong scheme, origin, port or frame receives no credentials',()=>{
  for(const options of [{url:'http://ilo.example.test/'},{url:'https://other.example.test/'},{url:origin+':8443/'},{frame:true}]){
    const f=fixture(options);assert.equal(f.run(true),'unavailable');assert.equal(f.pass.value,'');assert.equal(f.user.value,'');
  }
});
test('cross-origin action, GET, other target or button overrides are refused',()=>{
  for(const options of [{action:'https://other.test/'},{action:'http://ilo.example.test/'},{method:'get'},{target:'_blank'},{override:true}]){
    const f=fixture(options);assert.equal(f.run(true),'unsafe_form');assert.equal(f.pass.value,'');assert.equal(f.form.submitted,0);
  }
});
test('AJAX and MFA logins are filled but never automatically submitted',()=>{
  const a=fixture({noForm:true});assert.equal(a.run(true),'filled');assert.equal(a.pass.value,password);
  const m=fixture({otp:true});assert.equal(m.run(true),'filled');assert.equal(m.form.submitted,0);
});
test('ambiguous, hidden or password-change forms refuse autofill',()=>{
  for(const mutate of [f=>f.fields.push(new f.Input('password','confirm_password',f.form)),
    f=>f.fields.push(new f.Input('text','username',f.form)), f=>f.pass.autocomplete='new-password',
    f=>f.pass.getClientRects=()=>[]]){
    const f=fixture();mutate(f);assert.equal(f.run(true),'no_form');assert.equal(f.pass.value,'');
  }
});
test('existing entries and maxlength restrictions prevent secret overwrite',()=>{
  for(const mutate of [f=>f.user.value='other',f=>f.pass.value='previous',f=>f.pass.maxLength=1]){
    const f=fixture();mutate(f);const old=f.pass.value;assert.equal(f.run(true),'occupied');
    assert.equal(f.pass.value,old);assert.equal(f.form.submitted,0);
  }
});
