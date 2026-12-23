import {invoke} from "@tauri-apps/api/core";
import type {JavaInventory} from "./javaRuntimes";

let last:{memory:number;value:JavaInventory;time:number}|undefined;
let pending:{memory:number;request:Promise<JavaInventory>}|undefined;
export function rememberInventory(memory:number,value:JavaInventory){
  last={memory,value,time:Date.now()};
}
export function cachedInventory(memory:number){
  return last?.memory===memory?last.value:null;
}
export function inventoryFor(memory:number):Promise<JavaInventory>{
  if(last?.memory===memory && Date.now()-last.time<5000)return Promise.resolve(last.value);
  if(pending?.memory===memory)return pending.request;
  const previous=last;
  const request=invoke<JavaInventory>("get_java_debug_info",{memoryMb:memory}).then(value=>{
    if(last===previous)rememberInventory(memory,value);
    return cachedInventory(memory)??value;
  }).finally(()=>{if(pending?.request===request)pending=undefined});
  pending={memory,request};
  return request;
}
