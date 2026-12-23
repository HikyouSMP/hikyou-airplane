import {test,expect} from "bun:test";
import worker from "./worker.ts";
import { metadata } from "./worker.ts";
import { ticket } from "./ticket.ts";
import { initWasm } from "@resvg/resvg-wasm";
const id="a".repeat(64);
test("private payload does not enter public preview or response",async()=>{
  const url="https://hikyou.net/invite/"+id+"?lang=ja#sensitive_payload";
  const html=await worker.fetch(new Request(url)).text();
  expect(html).not.toContain("sensitive_payload");
  expect(html).toContain('content="https://hikyou.net/invite/'+id+'.png?lang=ja"');
});

test("render localized 1200x630 PNG tickets with the packaged fonts",async()=>{
  const file=path=>Bun.file(import.meta.dir+"/"+path);
  await initWasm(await file("node_modules/@resvg/resvg-wasm/index_bg.wasm").arrayBuffer());
  for(const params of ["lang=en&world=Test","lang=ja&world=空港&skin="+"A".repeat(650)]){
    const info=metadata(new URL("https://hikyou.net/invite/"+id+".png?"+params));
    const bytes=await ticket(info,slug=>file("public/invite/fonts/"+slug+".ttf").bytes());
    const view=new DataView(bytes.buffer,bytes.byteOffset,bytes.byteLength);
    expect(view.getUint32(0)).toBe(0x89504e47);
    expect(view.getUint32(16)).toBe(1200);
    expect(view.getUint32(20)).toBe(630);
  }
});
test("only invite URLs reach the handler",async()=>{
  for(const path of ["invite","i"]){
    const res=worker.fetch(new Request("https://hikyou.net/"+path+"/"+id));
    expect(res.status).toBe(200);
    expect(res.headers.get("referrer-policy")).toBe("no-referrer");
    expect(await res.text()).toContain("hikyou-airplane://invite/");
  }
  for(const path of ["instance/"+id,"invite/../","invite/"+id+"?url=redirect","invite/bad"]){
    expect(worker.fetch(new Request("https://hikyou.net/"+path)).status).toBe(404);
  }
});
test("ticket locale stays stable while browser language follows the visitor",async()=>{
  const url="https://hikyou.net/invite/"+id+"?lang=en&world=A%26B&from=Aki";
  const page=worker.fetch(new Request(url,{headers:{"accept-language":"ja"}}));
  const html=await page.text();
  expect(html).toContain('content="en_US"');
  expect(html).toContain('A&amp;B');
  expect(html).toContain('Airplane で開く');
  expect(html).toContain(id+".png?lang=en&amp;world=A%26B&amp;from=Aki");
  expect(worker.fetch(new Request(url+"&lang=ja")).status).toBe(404);
});
test("only fixed-size ticket portraits are admitted",()=>{
  const url="https://hikyou.net/invite/"+id+"?skin=";
  for(const invalid of ["bad","https://example.org/x","A".repeat(651),"A".repeat(649)+"Z"])
    expect(worker.fetch(new Request(url+invalid)).status).toBe(404);
  expect(worker.fetch(new Request(url+"A".repeat(650))).status).toBe(200);
});
