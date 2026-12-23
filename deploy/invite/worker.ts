import {isLanguage,languages,defaultLanguage,describe,escapeText} from "./languages.ts";

export function metadata(url:URL){
  if(url.origin!=="https://hikyou.net" || url.search.length>1800)return;
  const path=/^\/(invite|i)\/([a-f0-9]{64})(\.png)?$/.exec(url.pathname);
  if(!path)return;
  const q=url.searchParams;
  const lang=q.get("lang")??defaultLanguage,world=q.get("world")??"",from=q.get("from")??"";
  const skin=q.get("skin");
  if(skin!==null && !/^[\w-]{649}[AQgw]$/.test(skin))return;
  if(!isLanguage(lang)||[...q.keys()].some(k=>!["lang","world","from","skin"].includes(k)||q.getAll(k).length!==1))return;
  if([...world].length>64 || /[\p{Cc}\p{Cf}]/u.test(world)|| !/^[A-Za-z0-9_]{0,16}$/.test(from))return;
  return {id:path[2],skin,lang,world,from,image:!!path[3]};
}
export type TicketMetadata = NonNullable<ReturnType<typeof metadata>>;
// Route only hikyou.net/invite/* and (for older links) hikyou.net/i/*.
export default {
  fetch(request:Request) {
    const url = new URL(request.url);
    const meta=metadata(url);
    if(request.method!=="GET" || !meta || meta.image)return new Response("Not found",{status:404});
    const t=languages[meta.lang];
    const ui=(request.headers.get("accept-language")||meta.lang).startsWith("ja")?languages.ja:languages.en;
    const image=escapeText("https://hikyou.net/invite/"+meta.id+".png"+url.search);
    const nonce = crypto.randomUUID();
    return new Response(`<!doctype html><html lang="${ui.locale.slice(0,2)}"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Hikyou Airplane</title>
<meta property="og:type" content="website">
<meta property="og:site_name" content="Hikyou Airplane">
<meta property="og:locale" content="${t.locale}">
<meta property="og:title" content="${escapeText(meta.world||t.title)}">
<meta property="og:description" content="${escapeText(describe(meta))}">
<meta property="og:url" content="${escapeText(url.origin+url.pathname+url.search)}">
<meta property="og:image" content="${image}">
<meta property="og:image:type" content="image/png">
<meta property="og:image:width" content="1200"><meta property="og:image:height" content="630">
<meta name="twitter:card" content="summary_large_image">
<style nonce="${nonce}">
body{margin:0;min-height:100dvh;display:grid;place-items:center;background:#101413;color:#edf3ef;font:16px/1.6 system-ui}
main{padding:24px;max-width:42rem}h1{font-size:24px;font-weight:400}
a{display:inline-block;background:#83dfb4;color:#003823;text-decoration:none;border-radius:24px;padding:12px 24px}
img{width:100%;height:auto;border-radius:16px;margin-bottom:24px}p{color:#c2cec8}a[hidden]{display:none}
</style><main><h1><b>Hikyou</b> Airplane</h1>
<img src="${image}" width="1200" height="630" alt="${escapeText(meta.world||t.title)}"><a id="open" hidden>${ui.open}</a>
<p id="message">${ui.invalid}</p></main>
<script nonce="${nonce}">
const fragment=location.hash.slice(1);
if (/^[A-Za-z0-9_-]+$/.test(fragment) && location.href.length<=16384) {
  const openLink=document.getElementById("open");
  openLink.href="hikyou-airplane://invite/"+location.pathname.split("/")[2]+location.search+"#"+fragment;
  openLink.hidden=false;
  document.getElementById("message").textContent=${JSON.stringify(ui.help)};
  location.assign(openLink.href);
}
</script></html>`,{headers:{
      "Content-Type":"text/html; charset=utf-8",
      "Cache-Control":"no-store","Referrer-Policy":"no-referrer",
      "Content-Security-Policy":`default-src 'none'; img-src 'self'; script-src 'nonce-${nonce}'; style-src 'nonce-${nonce}'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'`,
      "X-Content-Type-Options":"nosniff",
    }});
  }
};
