// Compile against a minimal public Bukkit ABI. No API stubs ship in the plugin.
import {mkdtempSync, writeFileSync, mkdirSync, rmSync} from "node:fs";
import {tmpdir} from "node:os";
import {dirname, join} from "node:path";
import {execFileSync} from "node:child_process";
import {fileURLToPath} from "node:url";
import assert from "node:assert/strict";
import {delimiter} from "node:path";
const root = dirname(fileURLToPath(import.meta.url));
const dir = mkdtempSync(join(tmpdir(), "presence-"));
const abi = {
 "plugin.Plugin":"interface Plugin {}",
 "plugin.java.JavaPlugin":"class JavaPlugin implements org.bukkit.plugin.Plugin {public void onEnable() {}}",
 "scheduler.BukkitTask":"interface BukkitTask {}",
 "scheduler.BukkitScheduler":"interface BukkitScheduler {BukkitTask runTaskTimer(org.bukkit.plugin.Plugin p,Runnable r,long d,long t);}",
 "Bukkit":"class Bukkit {public static boolean hasWhitelist(){return true;} public static java.util.List<World> getWorlds(){return java.util.List.of();} public static native org.bukkit.scheduler.BukkitScheduler getScheduler(); static final java.util.List<org.bukkit.entity.Player> players=new java.util.ArrayList<>(); public static java.util.Collection<org.bukkit.entity.Player> getOnlinePlayers(){return players;}}",
 "inventory.InventoryView":"interface InventoryView {org.bukkit.event.inventory.InventoryType getType();}",
 "event.inventory.InventoryType":"enum InventoryType {WORKBENCH,MERCHANT}",
 "entity.Player":"interface Player {default org.bukkit.inventory.InventoryView getOpenInventory(){return ()->org.bukkit.event.inventory.InventoryType.WORKBENCH;} String getName(); org.bukkit.Location getLocation();}",
 "World":"interface World {NamespacedKey getKey();}",
 "NamespacedKey":"record NamespacedKey(String key) {public String toString(){return key;}}",
 "Location":"abstract class Location {public abstract World getWorld(); public abstract double getX(); public abstract double getZ(); public abstract float getYaw();}"
};
const run = (tool,args)=>execFileSync(process.env.JAVA_HOME?join(process.env.JAVA_HOME,"bin",tool):tool,args,{cwd:root,stdio:"inherit"});
try {
 const files=Object.entries(abi).map(([name,body])=>{
   const parts=["org","bukkit",...name.split(".")];
   const file=join(dir,...parts)+".java";
   mkdirSync(dirname(file),{recursive:true});
   writeFileSync(file,"package "+parts.slice(0,-1).join(".")+"; public "+body);
   return file;
 });
 const compile=["--release","17","-g:none","-proc:none","-d",dir,...files];
 if(process.argv.includes("--test")){
   run("javac",[...compile,"-classpath","presence.jar","Probe.java"]);
   const java=process.env.JAVA_HOME?join(process.env.JAVA_HOME,"bin","java"):"java";
   const output=execFileSync(java,["-cp",dir+delimiter+"presence.jar","org.bukkit.Probe"],{cwd:root,encoding:"utf8"});
   const frames=output.trim().split(/\r?\n/).map(line=>{
     assert.ok(line.startsWith("HIKYOU_MAP_2:"));
     return JSON.parse(line.slice("HIKYOU_MAP_2:".length));
   });
   assert.deepEqual(frames.map(f=>f.online),[[],["Kai","Sam","Ren"],[]]);
   assert.ok(frames.every(f=>f.whitelist));
   assert.deepEqual(frames.map(f=>f.markers),[[],[{name:"Kai",x:-12.5,z:3.5,yaw:90,activity:"crafting"}],[]]);
 }else{
   run("javac",[...compile,"Presence.java"]);
   run("jar",["--create","--file","presence.jar","--no-manifest","--date=2025-01-01T00:00:00Z","plugin.yml","-C",dir,"io/hikyou/Presence.class"]);
 }
} finally {rmSync(dir,{recursive:true,force:true});}
