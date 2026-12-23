import {test,expect} from "bun:test";
import {serverClient} from "../src/features/multiplayer/serverClient.ts";

const world={hostedHere:true,mcVersion:"26.3",clientProfileId:"a",clientTemplateRevision:"one"};
const profile={id:"a",mcVersion:"26.3",loader:"fabric",mainRevision:"one:selection"};
test("a changed or untracked template cannot reuse the previous group client",()=>{
  expect(serverClient(world,[profile],"one","26.3").reusable).toBe(profile);
  expect(serverClient(world,[profile],"two","26.3").reusable).toBeUndefined();
  expect(serverClient({...world,clientProfileId:null},[profile],"one","26.3").reusable).toBe(profile);
  for (const mainRevision of [undefined,"one"]) {
    expect(serverClient(world,[{...profile,mainRevision}],"one","26.3").reusable).toBeUndefined();
  }
});
test("ViaFabricPlus does not require a server-side ViaVersion installation",()=>{
  for(const version of ["26.4","26.4.1","26.5"]) {
    expect(serverClient(world,[profile],"one",version)).toEqual({version,reusable:undefined});
  }
  for(const version of ["26.2","26.4-rc1",undefined]) {
    expect(serverClient(world,[profile],"one",version).version).toBe("26.3");
  }
  expect(serverClient({...world,hostedHere:false},[profile],"one","26.4").version).toBe("26.3");
});
test("paired invites can select the ViaFabricPlus release without changing direct invites",()=>{
  const remote={...world,hostedHere:false,address:null};
  expect(serverClient(remote,[profile],"one","26.4",true).version).toBe("26.4");
  expect(serverClient(remote,[profile],"one","26.4",false).version).toBe("26.3");
});
