import test from 'node:test';
import assert from 'node:assert/strict';
import {EditorState,EditorSelection} from '@codemirror/state';
import {lineComment,lineUncomment} from '@codemirror/commands';
import {detectLanguage,languageExtension,languages} from '../src/editor-language.js';
test('detects shell, Perl, Python and config by filename or shebang',()=>{
  for(const [path,text,id] of [['script.sh','','shell'],['run.pl','','perl'],['script.py','','python'],['/usr/bin/run','#!/usr/bin/env python3','python'],['.bashrc','','shell'],['/etc/test.service','','config'],['thing.json','','json'],['README','','plain']])assert.equal(detectLanguage(path,text),id);
});
test('comment/uncomment selected lines in supported languages',()=>{
  for(const id of ['shell','perl','python','rust','javascript','sql']){
    const original='foo\n  bar\nbaz',prefix=languages[id][2];
    let state=EditorState.create({doc:original,selection:EditorSelection.range(0,original.length),extensions:languageExtension(id)});
    const target={get state(){return state},dispatch(tr){state=tr.state}};
    assert.equal(lineComment(target),true,id);
    assert.ok(state.doc.toString().startsWith(prefix+' foo'),id);
    assert.equal(lineUncomment(target),true,id);
    assert.equal(state.doc.toString(),original,id);
  }
});
