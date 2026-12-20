import {StreamLanguage} from '@codemirror/language';
import {shell} from '@codemirror/legacy-modes/mode/shell';
import {perl} from '@codemirror/legacy-modes/mode/perl';
import {toml} from '@codemirror/legacy-modes/mode/toml';
import {python} from '@codemirror/lang-python';
import {javascript} from '@codemirror/lang-javascript';
import {json} from '@codemirror/lang-json';
import {yaml} from '@codemirror/lang-yaml';
import {rust} from '@codemirror/lang-rust';
import {html} from '@codemirror/lang-html';
import {css} from '@codemirror/lang-css';
import {sql} from '@codemirror/lang-sql';
import {EditorState} from '@codemirror/state';
export const languages={
  plain:['Texte brut',()=>[],null], shell:['Bash / Shell',()=>StreamLanguage.define(shell),'#'],
  perl:['Perl',()=>StreamLanguage.define(perl),'#'], python:['Python',python,'#'],
  javascript:['JavaScript',javascript,'//'], typescript:['TypeScript',()=>javascript({typescript:true}),'//'],
  json:['JSON',json,null], yaml:['YAML',yaml,'#'], toml:['TOML',()=>StreamLanguage.define(toml),'#'],
  rust:['Rust',rust,'//'], html:['HTML',html,{open:'<!--',close:'-->'}],
  css:['CSS',css,{open:'/*',close:'*/'}], sql:['SQL',sql,'--'],
  config:['Configuration',()=>StreamLanguage.define(toml),'#']
};
export function detectLanguage(path,text=''){
  const name=path.split('/').pop().toLowerCase(),ext=name.split('.').pop();
  const byExt={sh:'shell',bash:'shell',zsh:'shell',ksh:'shell',pl:'perl',pm:'perl',t:'perl',py:'python',js:'javascript',mjs:'javascript',cjs:'javascript',ts:'typescript',json:'json',yaml:'yaml',yml:'yaml',toml:'toml',rs:'rust',html:'html',htm:'html',css:'css',sql:'sql',conf:'config',ini:'config',service:'config',timer:'config',env:'config'};
  if(byExt[ext])return byExt[ext];
  if(['.bashrc','.bash_profile','.profile','.zshrc'].includes(name))return 'shell';
  const first=text.split('\n',1)[0];
  if(first.startsWith('#!')){if(/\bperl\b/.test(first))return 'perl';if(/\bpython[\d.]*\b/.test(first))return 'python';if(/\b(?:bash|sh|zsh|ksh)\b/.test(first))return 'shell';}
  return 'plain';
}
export function languageExtension(id){
  const [,factory,tokens]=languages[id]||languages.plain;
  return [factory(), ...(tokens?[EditorState.languageData.of(()=>[{commentTokens:typeof tokens==='string'?{line:tokens}:{block:tokens}}])]:[])];
}
