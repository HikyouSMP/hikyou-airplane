// Test the deployment handler locally, never writing to the group store.
import worker,{metadata} from "./worker.ts";
import {ticket} from "./ticket.ts";
import {initWasm} from "@resvg/resvg-wasm";
await initWasm(await Bun.file(import.meta.dir+"/node_modules/@resvg/resvg-wasm/index_bg.wasm").arrayBuffer());
import {createHash} from "node:crypto";
const data = Buffer.from(JSON.stringify({
  format:"hikyou-invite/0",group:{id:crypto.randomUUID(),name:"Demo"},
  world:{id:crypto.randomUUID(),name:"Relay Preview",mcVersion:"26.4",address:null},
  inviter:null,members:[],issuedAt:"2026-12-21T00:00:00Z"
}));
const id=createHash("sha256").update(data).digest("hex");
const path="/invite/"+id;
const link=path+"?lang=en&world=Relay+Preview#"+data.toString("base64url");
const server=Bun.serve({
  hostname:"127.0.0.1",port:0,
  async fetch(request){
    const url=new URL(request.url);
    if(url.host!=="127.0.0.1:"+server.port || request.method!=="GET")return new Response(null,{status:403});
    if(url.pathname==="/")return new Response('<meta charset="utf-8"><a href="'+link+'">Hikyou Airplane: Relay Preview</a>',{headers:{"Content-Type":"text/html"}});
    if(url.pathname===path+".png"){
      const info=metadata(new URL("https://hikyou.net"+url.pathname+url.search));
      if(!info)return new Response(null,{status:400});
      return new Response(await ticket(info,slug=>Bun.file(import.meta.dir+"/public/invite/fonts/"+slug+".ttf").bytes()),{headers:{"Content-Type":"image/png"}});
    }
    if(url.pathname!==path)return new Response(null,{status:404});
    const page=worker.fetch(new Request("https://hikyou.net"+path+url.search));
    return new Response((await page.text()).replaceAll("https://hikyou.net",url.origin),{headers:page.headers});
  }
});
console.log("http://127.0.0.1:"+server.port+"/");
setTimeout(()=>server.stop(true),180000);
