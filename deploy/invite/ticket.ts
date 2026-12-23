import type {TicketMetadata} from "./worker.ts";
import {languages,describe,escapeText} from "./languages.ts";
import {Resvg} from "@resvg/resvg-wasm";
import glyphMap from "./glyphs.json" with {type:"json"};

const glyphs: Readonly<Record<string,string>> = glyphMap;
function terrain(id:string, layer:number, fill:string){
  const phase=parseInt(id.slice(layer*4,layer*4+4),16)/10000;
  let path="M48 592";
  for(let i=0;i<70;i++){
    const h=448+layer*48+Math.round(3*Math.sin(i*.14+phase)+1.3*Math.sin(i*.38+phase))*12;
    path+="V"+h+"h16";
  }
  return '<path fill="'+fill+'" d="'+path+'V592Z"/>';
}

function fit(str:string,units:number){
  let out="";
  for(const c of str){
    units-=c.charCodeAt(0)>255?1:.65;
    if(units<0)return out+"…";
    out+=c;
  }
  return out;
}

// A fixed palette and grid, never interpolated user SVG or external URLs.
function passenger(encoded:string){
  const raw=atob(encoded.replaceAll("-","+").replaceAll("_","/")+"==");
  if(raw.length!==487)throw new Error("Invalid ticket sprite");
  const paths=Array<string>(16).fill("");
  for(let i=0;i<26*34;i++){
    const index=(raw.charCodeAt(45+(i>>1))>>((i%2)*4))&15;
    if(index)paths[index]+="M"+(i%26)+" "+Math.floor(i/26)+"h1v1h-1Z";
  }
  const colors=paths.slice(1).map((d,i)=>{
    const rgb=Array.from(raw.slice(i*3,i*3+3),c=>c.charCodeAt(0).toString(16).padStart(2,"0")).join("");
    return d?'<path fill="#'+rgb+'" d="'+d+'"/>':"";
  }).join("");
  return '<g transform="translate(920 134) scale(6)">'+colors+'</g>';
}

export async function ticket({id,lang,world,from,skin}:TicketMetadata,getFont:(slug:string)=>Promise<Uint8Array>){
  const t=languages[lang], label=fit(world||t.title,16), sender=describe({lang,from});
  const caption=from?sender:"Hikyou Airplane";
  const files=new Set(["google",t.file]);
  for(const c of caption+label+t.ticket+t.destination+"…"){
    if(c.charCodeAt(0)>127 && glyphs[c])files.add(glyphs[c]);
  }
  const fonts=await Promise.all([...files].map(getFont));
  const code=id.slice(0,8).toUpperCase();
  const bars=Array.from(id.slice(0,32),(c,i)=>'<rect x="'+(898+i*6)+'" y="'+(skin?428:316)+'" width="'+(parseInt(c,16)%4+1)+'" height="'+(skin?24:44)+'"/>').join("");
  const svg=`<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="630">
  <rect width="1200" height="630" fill="#102b26"/>
  <clipPath id="ticket"><rect x="48" y="48" width="1104" height="534" rx="32"/></clipPath>
  <g clip-path="url(#ticket)">
   <rect width="1200" height="630" fill="#e1efeb"/>
   <rect x="844" width="360" height="630" fill="#f8faf2"/>
   <circle cx="687" cy="415" r="71" fill="#ffcf83"/>
   ${terrain(id,0,"#a9cfc1")}${terrain(id,1,"#639889")}${terrain(id,2,"#2b6358")}
   <path d="M116 409 Q315 303 496 375 T785 326" fill="none" stroke="#37685a" stroke-width="3" stroke-dasharray="8 9"/>
   <circle cx="115" cy="409" r="8" fill="#184d42"/>
   <path d="M844 48V582" stroke="#102b26" opacity=".5" stroke-width="3" stroke-dasharray="10 10"/>
   <g fill="#102b26"><circle cx="844" cy="48" r="18"/><circle cx="844" cy="582" r="18"/></g>
   <g fill="#183e35" font-weight="700" font-family="Google Sans Flex">
    <path transform="translate(94 91) scale(2.25)" d="M22 2c-1-1-3 0-4 1l-5 5-10-1-2 2 9 4-5 5-3 0-1 1 4 2 2 3 1-1v-3l5-5 4 8 2-2-1-10 4-5c1-1 1-3 0-4Z"/>
    <text x="164" y="133" font-size="38">Hikyou Airplane</text>
    <text x="897" y="${skin?412:267}" font-size="36">${code}</text>
    ${skin?'<rect x="888" y="420" width="214" height="40" rx="5" fill="#f8faf2"/>':""}
    ${bars}${skin?passenger(skin):""}
    <g font-family="${t.face}, Noto Sans JP Thin" >
     <text x="98" y="218" font-size="30" fill="#406f62">${escapeText(caption)}</text>
     <text x="96" y="306" font-size="${Math.min(70,Math.floor(682/Math.max(1,[...label].reduce((n,c)=>n+(c.charCodeAt(0)>255?1:.71),0))))}">${escapeText(label)}</text>
     <text x="896" y="${skin?110:133}" font-size="27">${t.ticket}</text>
     <text x="897" y="${skin?370:217}" font-size="22" fill="#507166">${t.destination}</text>
    </g>
   </g>
  </g></svg>`;
  const renderer=new Resvg(svg,{font:{fontBuffers:fonts,defaultFontFamily:t.face}});
  try{
    const image=renderer.render();
    try{return image.asPng()}finally{image.free()}
  }finally{renderer.free()}
}
