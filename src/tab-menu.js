// The duplicated connection gets a fresh SSH process and a fresh PTY.
// A tmux attachment is shared only when explicitly selected.
export function duplicateSshHost(tab, shareTmux=false){
  if(tab?.mode!=='ssh'||!tab.host)return null;
  const host=structuredClone(tab.host);
  if(!shareTmux)host.tmux=false;
  return host;
}

export function mountTabMenu({duplicate,reconnect,closeTab}){
  const menu=document.createElement('div');
  menu.className='tab-context-menu';menu.hidden=true;menu.setAttribute('role','menu');menu.setAttribute('aria-label','Actions de l’onglet');
  document.body.append(menu);
  let anchor=null;
  function close(restoreFocus=false){
    if(menu.hidden)return;
    menu.hidden=true;anchor?.setAttribute('aria-expanded','false');
    if(restoreFocus&&anchor?.isConnected)anchor.focus();
    anchor=null;
  }
  function show(tab,x,y,trigger){
    close();
    anchor=trigger;anchor.setAttribute('aria-expanded','true');
    menu.replaceChildren();
    function item(label,action){
      const b=document.createElement('button');b.type='button';b.setAttribute('role','menuitem');b.textContent=label;
      b.onclick=()=>{close();action();};menu.append(b);
    }
    if(tab.mode==='ssh'){
      item('Dupliquer la connexion SSH',()=>duplicate(tab,false));
      if(tab.host?.tmux)item('Ouvrir la même session tmux',()=>duplicate(tab,true));
      const divider=document.createElement('div');divider.className='tab-menu-divider';divider.setAttribute('role','separator');menu.append(divider);
    }
    item('Reconnecter',()=>reconnect(tab));
    item('Fermer l’onglet',()=>closeTab(tab.id));
    menu.hidden=false;
    const rect=menu.getBoundingClientRect();
    menu.style.left=Math.max(4,Math.min(x,window.innerWidth-rect.width-4))+'px';
    menu.style.top=Math.max(4,Math.min(y,window.innerHeight-rect.height-4))+'px';
    menu.querySelector('button')?.focus();
  }
  menu.onkeydown=e=>{
    const buttons=[...menu.querySelectorAll('button')];
    const current=buttons.indexOf(document.activeElement);
    if(e.key==='Escape'){e.preventDefault();e.stopPropagation();close(true);}
    else if(e.key==='Tab'){close(true);}
    else if(['ArrowDown','ArrowUp','Home','End'].includes(e.key)){
      e.preventDefault();
      const next=e.key==='Home'?0:e.key==='End'?buttons.length-1:(current+(e.key==='ArrowDown'?1:-1)+buttons.length)%buttons.length;
      buttons[next]?.focus();
    }
  };
  document.addEventListener('pointerdown',e=>{if(!menu.hidden&&!menu.contains(e.target))close();},true);
  document.addEventListener('contextmenu',e=>{if(!menu.hidden&&!menu.contains(e.target)&&!e.target.closest?.('.tab'))close();},true);
  window.addEventListener('resize',()=>close());
  window.addEventListener('blur',()=>close());
  return {show,close};
}
