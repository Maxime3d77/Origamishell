export function parseOsc7(value){
  if(typeof value!=='string'||value.length>24000)return null;
  const match=value.match(/^file:\/\/([^/]+)(\/.*)$/);
  if(!match||!/^[-a-zA-Z0-9._:\[\]]+$/.test(match[1]))return null;
  try{
    const path=decodeURIComponent(match[2]);
    if(!path.startsWith('/')||path.length>8192||/[\x00-\x1f\x7f]/.test(path)||path.includes('\\'))return null;
    return {host:match[1].toLowerCase().replace(/\.$/,'').replace(/^\[|\]$/g,''),path};
  }catch{return null;}
}
export function matchesOscHost(report,addresses){
  if(!report)return false;
  return addresses.some(address=>typeof address==='string'&&address.trim().toLowerCase().replace(/\.$/,'').replace(/^\[|\]$/g,'')===report.host);
}
export function dropPosition(position,scale){
  return position&&Number.isFinite(position.x)&&Number.isFinite(position.y)&&Number.isFinite(scale)&&scale>0
    ?{x:position.x/scale,y:position.y/scale}:null;
}
export const bashCwdHook="__origamishell_pwd() {\n  local LC_ALL=C p=\"$PWD\" out=\"\" c hex i\n  for ((i=0;i<${#p};i++)); do\n    c=${p:i:1}\n    case \"$c\" in [a-zA-Z0-9._~/-]) out+=\"$c\";; *) printf -v hex '%%%02X' \"'$c\"; out+=\"$hex\";; esac\n  done\n  printf '\\033]7;file://%s%s\\033\\\\' \"$(hostname)\" \"$out\"\n}\nif [[ $(declare -p PROMPT_COMMAND 2>/dev/null) == \"declare -a\"* ]]; then\n  [[ \" ${PROMPT_COMMAND[*]} \" == *\" __origamishell_pwd \"* ]] || PROMPT_COMMAND+=(__origamishell_pwd)\nelse\n  [[ \"${PROMPT_COMMAND:-}\" == *\"__origamishell_pwd\"* ]] || PROMPT_COMMAND=\"${PROMPT_COMMAND:+$PROMPT_COMMAND; }__origamishell_pwd\"\nfi\n__origamishell_pwd";
