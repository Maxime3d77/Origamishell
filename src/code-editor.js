import {invoke} from '@tauri-apps/api/core';
import {getCurrentWindow} from '@tauri-apps/api/window';
import {basicSetup} from 'codemirror';
import {Compartment,EditorState,Prec} from '@codemirror/state';
import {EditorView,keymap} from '@codemirror/view';
import {HighlightStyle,syntaxHighlighting} from '@codemirror/language';
import {tags} from '@lezer/highlight';
import {lineComment,lineUncomment,blockComment,blockUncomment,toggleComment,indentWithTab,undo,redo} from '@codemirror/commands';
import {languages,detectLanguage,languageExtension} from './editor-language.js';
import {THEMES,THEME_INFO,resolveTheme,registerCustomThemes} from './model.js';
import logo from './origami.png';
export async function mountEditor(){
  const root=document.documentElement,app=document.querySelector('#app'),win=getCurrentWindow();
  app.className='code-editor-page';
  app.innerHTML=`<header class="code-editor-head"><img src="${logo}" alt=""><div><h2 id="editor-file">Éditeur distant</h2><p id="editor-path"></p></div><span id="editor-dirty"></span><button class="primary-btn" id="editor-save" disabled>Enregistrer</button><button class="secondary-btn" id="editor-close">Fermer</button></header>
  <div class="code-editor-toolbar"><label>Langage <select id="editor-language"></select></label><div class="editor-tools"><button class="secondary-btn" id="editor-comment" title="Commenter la sélection">Commenter</button><button class="secondary-btn" id="editor-uncomment">Décommenter</button><button class="secondary-btn" id="editor-undo" title="Ctrl+Z">Annuler</button><button class="secondary-btn" id="editor-redo">Rétablir</button><button class="secondary-btn" id="editor-reload">Recharger</button></div></div>
  <div id="code-editor-host" class="code-editor-host"></div><footer class="code-editor-footer"><span id="editor-status" role="status">Chargement du fichier distant…</span><span id="editor-position">UTF-8</span></footer>`;
  const $=s=>app.querySelector(s),ctx=await invoke('editor_context');try{registerCustomThemes((await invoke('load_config')).custom_themes);}catch{}const theme=resolveTheme(ctx.theme),t=THEMES[theme],info=THEME_INFO[theme];
  ['bg','surface','surface2','surface3','border','text','muted','accent','accent-deep','accent-ink'].forEach((key,i)=>root.style.setProperty('--'+key,info.ui[i]));
  root.style.colorScheme=info.light?'light':'dark';
  $('#editor-file').textContent=ctx.path.split('/').pop();$('#editor-path').textContent=ctx.path;
  const args={sessionId:ctx.sessionId,path:ctx.path},language=new Compartment();
  let view,revision,savedText='',loading=true,saving=false,chosen='plain',lineEnding='\n';
  const select=$('#editor-language');for(const [id,[label]] of Object.entries(languages))select.add(new Option(label,id));
  const style=HighlightStyle.define([
    {tag:tags.comment,color:t.brightBlack,fontStyle:'italic'},
    {tag:[tags.keyword,tags.controlKeyword,tags.modifier,tags.definitionKeyword],color:t.magenta,fontWeight:'600'},
    {tag:[tags.string,tags.special(tags.string),tags.character,tags.regexp],color:t.green},
    {tag:[tags.variableName,tags.propertyName,tags.attributeName],color:t.cyan},
    {tag:[tags.function(tags.variableName),tags.function(tags.propertyName),tags.definition(tags.variableName)],color:t.blue},
    {tag:[tags.number,tags.bool,tags.null,tags.atom],color:t.yellow},
    {tag:[tags.typeName,tags.className,tags.tagName],color:t.blue},
    {tag:tags.operator,color:t.foreground},
    {tag:tags.invalid,color:t.red,textDecoration:'underline'}
  ]);
  const editorTheme=EditorView.theme({
    '&':{height:'100%',backgroundColor:t.background,color:t.foreground,fontSize:'14px'},
    '.cm-scroller':{fontFamily:'"JetBrains Mono", "Fira Code", monospace',lineHeight:'1.6'},
    '.cm-content':{caretColor:t.cursor,padding:'12px 0'},
    '.cm-cursor':{borderLeftColor:t.cursor},
    '.cm-gutters':{backgroundColor:info.ui[1],color:t.brightBlack,borderRight:'1px solid '+info.ui[4]},
    '.cm-activeLine':{backgroundColor:info.ui[2]+'88'},
    '.cm-activeLineGutter':{backgroundColor:info.ui[2],color:t.foreground},
    '&.cm-focused .cm-selectionBackground, .cm-selectionBackground, ::selection':{backgroundColor:t.selectionBackground+' !important'}
  },{dark:!info.light});
  const dirty=()=>!!view&&view.state.doc.toString()!==savedText;
  function status(text,error=false){$('#editor-status').textContent=text;$('#editor-status').classList.toggle('form-error',error);}
  function refresh(){
    $('#editor-dirty').textContent=dirty()?'Modifications non enregistrées':'';
    $('#editor-save').disabled=loading||saving||!dirty();
    for(const id of ['comment','uncomment'])$('#editor-'+id).disabled=loading||saving||!languages[chosen][2];
    for(const id of ['undo','redo','reload','language'])$('#editor-'+id).disabled=loading||saving;
    if(view){const pos=view.state.selection.main.head,line=view.state.doc.lineAt(pos);$('#editor-position').textContent='Ln '+line.number+', Col '+(pos-line.from+1)+' · '+view.state.doc.lines+' lignes · UTF-8 · '+(lineEnding==='\r\n'?'CRLF':'LF');}
  }
  async function save(){
    if(!view||loading||saving||!dirty())return;
    saving=true;refresh();status('Enregistrement distant…');
    const text=view.state.doc.toString();
    try{const r=await invoke('sftp_save_text',{...args,revision,text:lineEnding==='\r\n'?text.replace(/\n/g,'\r\n'):text});revision=r.revision;savedText=text;status('Enregistré · copie distante : '+r.backup);}
    catch(e){status(String(e),true);}finally{saving=false;refresh();}
  }
  async function load(){
    if(saving||(dirty()&&!confirm('Recharger et abandonner les modifications non enregistrées ?')))return;
    loading=true;refresh();status('Lecture distante…');
    try{
      const data=await invoke('sftp_read_text',args);revision=data.revision;
      lineEnding=data.text.includes('\r\n')&&!/(^|[^\r])\n/.test(data.text)?'\r\n':'\n';
      savedText=data.text.replace(/\r\n/g,'\n');chosen=detectLanguage(ctx.path,data.text);select.value=chosen;
      view?.destroy();
      view=new EditorView({parent:$('#code-editor-host'),state:EditorState.create({doc:savedText,extensions:[
        basicSetup, language.of(languageExtension(chosen)),editorTheme,syntaxHighlighting(style),
        EditorState.tabSize.of(4),Prec.high(keymap.of([{key:'Mod-s',run:()=>{save();return true;}},{key:'Mod-/',run:toggleComment},indentWithTab])),
        EditorView.updateListener.of(()=>refresh())
      ]})});status('Prêt · Ctrl+S enregistrer · Ctrl+/ commenter / décommenter');view.focus();
    }catch(e){status(String(e),true);}finally{loading=false;refresh();if(!view)$('#editor-reload').disabled=false;}
  }
  select.onchange=()=>{if(!view)return;chosen=select.value;view.dispatch({effects:language.reconfigure(languageExtension(chosen))});refresh();view.focus();};
  function comment(add){if(!view)return;const tokens=languages[chosen][2];if(!tokens)return;(typeof tokens==='string'?(add?lineComment:lineUncomment):(add?blockComment:blockUncomment))(view);view.focus();}
  $('#editor-comment').onclick=()=>comment(true);$('#editor-uncomment').onclick=()=>comment(false);$('#editor-save').onclick=save;$('#editor-reload').onclick=load;
  $('#editor-undo').onclick=()=>{if(view){undo(view);view.focus();}};$('#editor-redo').onclick=()=>{if(view){redo(view);view.focus();}};
  $('#editor-close').onclick=()=>win.close();
  await win.onCloseRequested(e=>{if(saving||(dirty()&&!confirm('Fermer sans enregistrer les modifications ?')))e.preventDefault();});
  await load();
}
