// UUID.hashCode folds four 32-bit words. Match the game's single-precision
// RGB -> HSV -> RGB conversion, including rounding at half-channel boundaries.
export function locatorColor(uuid:string):number[]|null {
  if(!/^(?:[a-f0-9]{32}|[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12})$/i.test(uuid))return null;
  const hex=uuid.replace(/-/g,"");
  let hash=0;
  for(let i=0;i<32;i+=8)hash^=parseInt(hex.slice(i,i+8),16);
  const r=hash>>>16&255,g=hash>>>8&255,b=hash&255;
  const max=Math.max(r,g,b),delta=max-Math.min(r,g,b);
  if(!delta)return [230,230,230];
  const f=Math.fround,v=f(.9),s=f(delta/max);
  const rc=f((max-r)/delta),gc=f((max-g)/delta),bc=f((max-b)/delta);
  const hue=max===r?f(bc-gc):max===g?f(f(2+rc)-bc):f(f(4+gc)-rc);
  const h=f(hue/6),sector=f(f(h-Math.floor(h))*6),i=Math.floor(sector),frac=f(sector-i);
  const p=f(v*f(1-s)),q=f(v*f(1-f(s*frac))),t=f(v*f(1-f(s*f(1-frac))));
  return [[v,t,p],[q,v,p],[p,v,t],[p,q,v],[t,p,v],[v,p,q]][i%6].map(x=>Math.round(f(x*255)));
}

export function loginIds(lines:string[]){
  const result:Record<string,string>=Object.create(null);
  for(const line of lines){
    const match=/^\[\d\d:\d\d:\d\d(?: INFO|\] \[Server thread\/INFO)\]: UUID of player (\w{1,16}) is ([a-f\d-]+)$/i.exec(line);
    if(!match)continue;
    if(locatorColor(match[2]))result[match[1].toLowerCase()]=match[2];
  }
  return result;
}
export function loginColors(lines:string[]){
  const result:Record<string,number[]>=Object.create(null);
  for(const [name,id] of Object.entries(loginIds(lines))){
    const color=locatorColor(id);
    if(color)result[name]=color;
  }
  return result;
}
