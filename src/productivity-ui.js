import {invoke} from '@tauri-apps/api/core';
import {THEMES,ANSI_KEYS,registerCustomThemes} from './model.js';
const el=(tag,cls,text)=>{const e=document.createElement(tag);if(cls)e.className=cls;if(text!==undefined)e.textContent=text;return e;};
const btn=(label,fn,cls='secondary-btn')=>{const b=el('button',cls,label);b.type='button';b.onclick=fn;return b;};
function dialog(title,description){
  const d=el('dialog','productivity-dialog'),head=el('div','dialog-head'),t=el('div');
  t.append(el('h2','',title),el('p','',description));head.append(t,btn('×',()=>d.close(),'icon-btn'));
  const body=el('div','fields');d.append(head,body);document.body.append(d);return {d,body};
}
function field(name,type='text'){const l=el('label','',name),i=el('input');i.type=type;l.append(i);return [l,i];}
function bytes(s){return new TextEncoder().encode(s).length;}
export function mountProductivity({getConfig,save,notify,activeTab,connect,actions,isDesktop,onThemeChanged}){
  const palette=dialog('Palette de commandes','Rechercher un serveur, un outil ou un snippet.');
  const search=el('input');search.placeholder='Rechercher…';search.setAttribute('aria-label','Rechercher une commande');const results=el('div','palette-results');
  palette.body.append(search,results,el('small','','↑ ↓ Naviguer · Entrée Ouvrir · Échap Fermer'));
  let items=[],selected=0;
  function refreshPalette(){
    const config=getConfig(),q=search.value.toLocaleLowerCase().trim().split(/\s+/).filter(Boolean);
    const all=[...actions(),...config.hosts.map(h=>({label:h.name,detail:(h.protocol||'ssh').toUpperCase()+' · '+h.address+' · '+(h.group||'Sans groupe'),run:()=>connect(h)})),...config.snippets.map(s=>({label:s.name,detail:'Snippet SSH',run:()=>openSnippets(s.id)}))];
    items=all.filter(x=>q.every(word=>(x.label+' '+x.detail).toLocaleLowerCase().includes(word))).slice(0,100);
    selected=0;paint();
  }
  function paint(){results.replaceChildren();items.forEach((item,i)=>{const b=btn('',()=>run(i),'palette-item');b.classList.toggle('selected',i===selected);b.append(el('strong','',item.label),el('small','',item.detail));results.append(b);});if(!items.length)results.append(el('p','empty-list','Aucun résultat.'));}
  function run(i){const item=items[i];if(item){palette.d.close();item.run();}}
  search.oninput=refreshPalette;
  search.onkeydown=e=>{if(['ArrowDown','ArrowUp','Enter'].includes(e.key)){e.preventDefault();if(e.key==='Enter')return run(selected);selected=Math.max(0,Math.min(items.length-1,selected+(e.key==='ArrowDown'?1:-1)));paint();results.children[selected]?.scrollIntoView({block:'nearest'});}};
  function openPalette(){if(palette.d.open)return;search.value='';refreshPalette();palette.d.showModal();search.focus();}
  const snippets=dialog('Snippets SSH','Commandes réutilisables, exécutées sur la session SSH sélectionnée.');
  const list=el('div','snippet-list'),edit=el('form','fields snippet-edit'),[nl,name]=field('Nom'),cmdLabel=el('label','','Commande'),cmd=el('textarea');
  cmd.rows=5;cmd.spellcheck=false;cmd.placeholder='systemctl status nginx --no-pager';cmdLabel.append(cmd);
  const target=el('div','info-panel'),output=el('pre','snippet-output');output.hidden=true;
  const append=el('div','dialog-actions');let editing=null,busy=false;
  const saveBtn=el('button','primary-btn','Enregistrer');saveBtn.type='submit';append.append(btn('Annuler',()=>{edit.hidden=true;}),saveBtn);edit.append(nl,cmdLabel,el('small','','Les snippets font partie de la configuration. N’y stockez aucun mot de passe ni jeton.'),append);
  snippets.body.append(target,btn('+ Nouveau snippet',()=>editSnippet()),list,edit,output);
  function editSnippet(s){editing=s?.id||null;name.value=s?.name||'';cmd.value=s?.command||'';edit.hidden=false;name.focus();}
  function renderSnippets(){
    const tab=activeTab();target.textContent=tab?.mode==='ssh'&&tab.state==='running'?'Session cible : '+tab.label+' · '+tab.host.address:'Ouvrez une session SSH pour exécuter un snippet.';
    list.replaceChildren();const values=getConfig().snippets;
    if(!values.length)list.append(el('p','empty-list','Aucun snippet enregistré.'));
    for(const s of values){const row=el('div','snippet-row'),info=el('div','snippet-info');info.append(el('strong','',s.name),el('code','',s.command));const runBtn=btn('Exécuter',()=>execute(s),'primary-btn');runBtn.disabled=busy||!isDesktop||tab?.mode!=='ssh'||tab.state!=='running';
      row.append(info,runBtn,btn('Modifier',()=>editSnippet(s)),btn('×',()=>{if(confirm('Supprimer le snippet « '+s.name+' » ?')){getConfig().snippets=getConfig().snippets.filter(x=>x.id!==s.id);save();renderSnippets();}},'danger-btn'));list.append(row);}
  }
  async function execute(s){
    const tab=activeTab();if(busy||!isDesktop||tab?.mode!=='ssh'||tab.state!=='running'||!tab.runId)return;
    const run=tab.runId;
    if(!confirm('Exécuter sur '+tab.label+' ('+tab.host.address+') ?\n\n'+s.command+'\n\nLa commande utilise un canal SSH non interactif.'))return;
    if(tab.runId!==run||tab.state!=='running')return;
    busy=true;renderSnippets();output.hidden=false;output.textContent='Exécution…';
    try{const r=await invoke('remote_exec',{sessionId:run,command:s.command});output.textContent='Code '+(r.code??'?')+'\n'+r.stdout+(r.stderr?'\n[stderr]\n'+r.stderr:'');}
    catch(e){output.textContent=String(e);}finally{busy=false;renderSnippets();}
  }
  edit.onsubmit=e=>{e.preventDefault();const title=name.value.trim(),command=cmd.value;if(!title||bytes(title)>200||!command.trim()||bytes(command)>16384||command.includes('\0'))return notify('Nom ou commande invalide.',true);const c=getConfig();if(!editing&&c.snippets.length>=500)return notify('Bibliothèque trop volumineuse.',true);const s={id:editing||crypto.randomUUID(),name:title,command};c.snippets=editing?c.snippets.map(x=>x.id===editing?s:x):[...c.snippets,s];save();edit.hidden=true;renderSnippets();};
  function openSnippets(id){if(snippets.d.open)return;edit.hidden=true;output.hidden=true;renderSnippets();snippets.d.showModal();if(id){const s=getConfig().snippets.find(x=>x.id===id);if(s){const i=getConfig().snippets.indexOf(s);list.children[i]?.scrollIntoView({block:'nearest'});list.children[i]?.querySelector('button')?.focus();}}}
  const custom=dialog('Créateur de thèmes','Personnalisez les couleurs de l’interface et du terminal.');
  const [nameLabel,themeName]=field('Nom du thème'),[bgLabel,bg]=field('Fond','color'),[fgLabel,fg]=field('Texte','color'),[accentLabel,accent]=field('Accent','color');
  const grid=el('div','custom-color-grid');grid.append(bgLabel,fgLabel,accentLabel);
  const ansiGrid=el('div','custom-color-grid'),ansi=ANSI_KEYS.map(k=>{const [l,i]=field(k,'color');ansiGrid.append(l);return i;});
  const preview=el('div','custom-theme-preview'),previewPrompt=el('strong','','user@serveur:~ $'),previewText=el('span','','● Service actif   ·   Échec : accès refusé');preview.append(previewPrompt,previewText);
  let customId=null;const form=el('form','fields');const bar=el('div','dialog-actions'),del=btn('Supprimer',()=>{if(!customId||!confirm('Supprimer ce thème personnalisé ?'))return;const c=getConfig();c.custom_themes=c.custom_themes.filter(t=>t.id!==customId);if(c.theme===customId)c.theme='midnight';for(const h of c.hosts)if(h.terminal_theme===customId)h.terminal_theme='';registerCustomThemes(c.custom_themes);onThemeChanged();save();custom.d.close();},'danger-btn');const submit=el('button','primary-btn','Enregistrer et appliquer');submit.type='submit';bar.append(del,btn('Annuler',()=>custom.d.close()),submit);form.append(nameLabel,grid,el('strong','','Palette ANSI'),ansiGrid,preview,bar);custom.body.append(form);
  function paintPreview(){preview.style.background=bg.value;preview.style.color=fg.value;previewPrompt.style.color=accent.value;previewText.style.color=ansi[2].value;}
  form.oninput=paintPreview;
  function openTheme(id=null){const c=getConfig(),s=c.custom_themes.find(t=>t.id===id),base=THEMES[c.theme]||THEMES.midnight;customId=s?.id||null;themeName.value=s?.label||'Mon thème';bg.value=s?.background||base.background;fg.value=s?.foreground||base.foreground;accent.value=s?.accent||base.cursor;ansi.forEach((i,n)=>i.value=s?.ansi[n]||base[ANSI_KEYS[n]]);del.hidden=!customId;paintPreview();custom.d.showModal();}
  form.onsubmit=e=>{e.preventDefault();const c=getConfig(),label=themeName.value.trim();if(!label||bytes(label)>100)return notify('Nom de thème invalide.',true);if(!customId&&c.custom_themes.length>=30)return notify('Nombre maximal de thèmes atteint.',true);const t={id:customId||'custom-'+crypto.randomUUID(),label,background:bg.value,foreground:fg.value,accent:accent.value,ansi:ansi.map(i=>i.value)};c.custom_themes=customId?c.custom_themes.map(x=>x.id===customId?t:x):[...c.custom_themes,t];c.theme=t.id;registerCustomThemes(c.custom_themes);onThemeChanged();save();custom.d.close();};
  return {openPalette,openSnippets,openTheme};
}
