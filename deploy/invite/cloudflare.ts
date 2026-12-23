import page,{metadata} from "./worker.ts";
import {initWasm} from "@resvg/resvg-wasm";
import module from "@resvg/resvg-wasm/index_bg.wasm";
import {ticket} from "./ticket.ts";

interface Env { ASSETS: Fetcher }
let initialized: ReturnType<typeof initWasm> | undefined;
export default {
  async fetch(request,env,ctx){
    const url=new URL(request.url);
    const info=metadata(url);
    if(request.method!=="GET" || !info?.image)return page.fetch(request);
    const cache=caches.default;
    const cached=await cache.match(request);
    if(cached)return cached;
    initialized??=initWasm(module).catch(error=>{initialized=undefined;throw error});
    await initialized;
    const bytes=await ticket(info,async slug=>{
      const response=await env.ASSETS.fetch(new URL("/invite/fonts/"+slug+".ttf",url));
      if(!response.ok)throw new Error("Missing ticket font");
      return new Uint8Array(await response.arrayBuffer());
    });
    const result=new Response(new Uint8Array(bytes),{headers:{"Content-Type":"image/png","Cache-Control":"public, max-age=86400","X-Content-Type-Options":"nosniff"}});
    ctx.waitUntil(cache.put(request,result.clone()));
    return result;
  }
} satisfies ExportedHandler<Env>;
