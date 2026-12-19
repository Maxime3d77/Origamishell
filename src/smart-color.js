// Display-only decorations. Never insert escape sequences into terminal data.
const rules=[
  ['error',/\b(?:not running|not enabled|permission denied|connection refused|failed|failure|fatal|error|inactive|disabled|denied|unreachable|critical|oom)\b/gi],
  ['warning',/\b(?:warning|warn|deprecated|timeout|degraded|retrying|pending|activating|restarting)\b/gi],
  ['success',/\b(?:active \(running\)|success(?:ful|fully)?|ok|running|enabled|online|healthy|started|completed|passed)\b/gi],
  ['root',/\broot@[a-z0-9._-]+(?=[:\s#])/gi],
  ['user',/\b[a-z_][a-z0-9_.-]*@[a-z0-9._-]+(?=[:\s$#])/gi],
  ['address',/\b(?:\d{1,3}\.){3}\d{1,3}\b/g]
];
export function semanticRanges(text){
  const ranges=[];const add=(start,end,kind)=>{if(!ranges.some(r=>r.start<end&&r.end>start))ranges.push({start,end,kind});};
  // Comments are only whole lines or after whitespace and not an SSH prompt.
  if(/^\s*#(?:\s|$)/.test(text)){add(text.search(/#/),text.length,'comment');return ranges;}
  for(const [kind,re] of rules){
    re.lastIndex=0;
    for(const m of text.matchAll(re)){
      if(kind==='address'&&m[0].split('.').some(x=>Number(x)>255))continue;
      add(m.index,m.index+m[0].length,kind);
    }
  }
  return ranges.sort((a,b)=>a.start-b.start);
}
export function transportLost(code,text){
  return code===255&&/broken pipe|connection reset by peer|connection timed out|connection (?:to [^\n]+ )?closed by remote host|client_loop: send disconnect|operation timed out/i.test(text);
}
const dark={error:'#f47783',warning:'#e8bf72',success:'#65d6a5',root:'#c19afa',user:'#56d9b8',address:'#79aaff',comment:'#8595aa'};
const light={error:'#ae2342',warning:'#886000',success:'#087b4b',root:'#8752a8',user:'#007f70',address:'#245ca7',comment:'#627186'};
export class SmartColor {
  constructor(term,settings){this.term=term;this.settings=settings;this.markers=[];this.timer=null;this.disposed=false;this.scroll=term.onScroll(()=>this.schedule());}
  clear(){for(const marker of this.markers)marker.dispose();this.markers=[];}
  schedule(){if(this.disposed||this.timer!==null)return;this.timer=setTimeout(()=>{this.timer=null;this.paint()},100);}
  paint(){
    this.clear();if(this.disposed||!this.settings().smart_colors)return;
    const t=this.term,b=t.buffer.active;if(b.type!=='normal')return;
    const palette=this.settings().theme==='light'?light:dark;
    const first=b.viewportY, end=Math.min(b.length,first+t.rows), cursor=b.baseY+b.cursorY;
    try{
      for(let y=first;y<end;y++){
        const line=b.getLine(y);if(!line)continue;
        let text='',map=[];
        for(let x=0;x<t.cols;x++){
          const cell=line.getCell(x);if(!cell||cell.getWidth()===0)continue;
          const chars=cell.getChars()||' ';const w=cell.getWidth();
          for(let i=0;i<chars.length;i++)map.push({x,w,plain:cell.isFgDefault()&&!cell.isInverse()});
          text+=chars;
        }
        const ranges=semanticRanges(text.trimEnd());if(!ranges.length)continue;
        let marker;
        for(const r of ranges){
          const cells=map.slice(r.start,r.end);if(!cells.length||cells.some(c=>!c.plain))continue;
          marker??=t.registerMarker(y-cursor);if(!marker)break;
          const a=cells[0],z=cells.at(-1);
          t.registerDecoration({marker,x:a.x,width:z.x+z.w-a.x,foregroundColor:palette[r.kind],layer:'top'});
        }
        if(marker)this.markers.push(marker);
      }
    }catch{this.clear();}
  }
  dispose(){this.disposed=true;clearTimeout(this.timer);this.scroll.dispose();this.clear();}
}
