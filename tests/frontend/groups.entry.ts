import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { mount, unmount } from "svelte";
import { fromStore, writable } from "svelte/store";
import type { GamePhase } from "../../src/types";
import "../../src/index.css";
import i18n from "../../src/i18n";
import GroupsShell from "../../src/features/multiplayer/GroupsShell.svelte";
import SettingsView from "../../src/features/management/SettingsView.svelte";
import AdvancedModeDialog from "../../src/features/management/AdvancedModeDialog.svelte";
import defaults from "../../src-tauri/src/core/client_defaults.json";
let templateEntries = defaults.filter(m=>["Sodium","Lithium","Zoomify"].includes(m.name));
import AccountPanel from "../../src/features/account/AccountPanel.svelte";
import DebugView from "../../src/features/management/DebugView.svelte";
import {DEFAULT_SETTINGS} from "../../src/features/management/state/useSettings.svelte";
import type { World } from "../../src/features/multiplayer/api";

const worlds: World[] = [
  { id: "village", name: "湖畔の村", mcVersion: "26.3", hostedHere: true, address: null, clientProfileId: null },
  { id: "city", name: "地下都市", mcVersion: "26.3", hostedHere: true, address: null, clientProfileId: "client", clientTemplateRevision: "fixture" },
  { id: "camp", name: "雪原のキャンプ", mcVersion: "26.3", hostedHere: false, address: null, clientProfileId: null },
];
const me = { name: "Minato", uuid: "00000000-0000-4000-8000-000000000001" };
const group = { id: "friends", name: "いつもの仲間", members: [{ ...me, role: "owner" }, { name: "Yuki", uuid: "00000000-0000-4000-8000-000000000002", role: "member" }], worlds };
const otherGroup = { id: "builders", name: "建築部", members: [{ ...me, role: "owner" }], worlds: [] };
const groups = [group, otherGroup];
const emptyHome = new URLSearchParams(location.search).has("empty");
if (emptyHome) groups.length = 0;
const launched: Array<string | undefined> = [];
const client = fromStore(writable<GamePhase>("idle"));
let allowOwner = true;
let resumeEntry: (() => void) | undefined;
let delayNextEntry = false;
let cityRunning=true;
let cityPlayers = ["Ren"];
let renX = 2;
let failCreation = true;
const commands:string[]=[];
mockIPC((command, args) => {
  const data = args as { entries?:typeof templateEntries; serverId?: string; playerName?: string; name?: string; groupId?: string; eulaAccepted?: boolean; allowStart?: boolean };
  if (command === "list_groups") return groups;
  if (command === "list_profiles") return [{id:"client",mainRevision:"fixture:selection",mcVersion:"26.3",loader:"fabric"}];
  if (command === "set_group_world_profile") return groups.find(g=>g.id===data.groupId);
  if(command==="stop_hosted_server" && data.serverId==="city"){cityRunning=false;cityPlayers=[];return;}
  if (command === "hosted_history") return {visits:[
    {uuid:"recent",name:"YesterdayOne",last_played:Date.now()-86400000},
    {uuid:"past",name:"OlderPlayer",last_played:Date.now()-864000000}
  ],skipped:0};
  if (command === "hosted_roster") return {whitelist:true,players:[{name:"Yuki",uuid:group.members[1].uuid,op:true,allowed:true,banned:false}]};
  if (command === "list_hosted_servers") return groups.flatMap(({ worlds }) => worlds).filter(({ hostedHere }) => hostedHere).map(({ id, mcVersion }) => ({
    status: "ok", manifest: { id, mcVersion }, address: "127.0.0.1:25565", state: id === "city" && cityRunning ? "running" : "stopped", players: id === "city" ? cityPlayers : [],
  }));
  if (command === "get_hosted_server_map") {
    if (data.serverId === "village") throw new Error("map_nbt_invalid");
    if (data.serverId !== "city") return null;
    const colors = Array.from({ length: 3072 }, (_, i) => {
      const x = i % 64, z = Math.floor(i / 64);
      if (Math.abs(x - (23 + Math.round(Math.sin(z / 8) * 9))) < 6) return 0x527c98;
      if (x > 34 && x < 56 && z > 18 && z < 40 && x % 8 < 3 && z % 8 < 4) return 0xaf7863;
      return [0x86a866, 0x577c4d, 0x8ba36c][(x * x + z * 7) % 3];
    });
    const player_texture=new URLSearchParams(location.search).has("texture") ? document.documentElement.dataset.testHead : null;
    return { width: 64, height: 48, center_x:0, center_z:0, step:2, colors, player_texture,off_map_texture:player_texture };
  }
  if (command === "get_hosted_activity" && data.serverId === "city") return {markers:[{name:"Ren",x:renX,z:4,...(location.search.includes("texture")?{yaw:Number(new URLSearchParams(location.search).get("yaw"))}:{})},{name:"Yuki",x:200,z:-100}],marker_error:false,events:[{time:"18:35:40",kind:"chat",player:"Yuki",text:"橋の材料は倉庫にあるよ"}]};
  if (command === "get_hosted_activity") return {markers:[],marker_error:false,events:[]};
  if (command === "create_group") {
    const created = { ...otherGroup, id: "new-group", name: String(data.name), worlds: [] };
    groups.push(created);
    return created;
  }
  if (command === "create_hosted_world") {
    if (!data.eulaAccepted || data.groupId !== "new-group") throw new Error("invalid_creation_request");
    if (failCreation) { failCreation = false; throw new Error("fixture_download_failed"); }
    const target = groups.find(({ id }) => id === data.groupId);
    if (!target) throw new Error("missing_group");
    target.worlds.push({ id: "new-world", name: String(data.name), mcVersion: "26.3", hostedHere: true, address: null, clientProfileId: null });
    return target;
  }
  if (command === "get_hosted_server_log") return [...Array.from({length:80},(_,i)=>String(i)),"[Server thread/INFO]: Fixture server ready"];
  if (command === "send_hosted_command" && data.serverId==="city"){
    commands.push(String((args as {line:string}).line));
    return;
  }
  if (command === "open_hosted_entry" && data.serverId === "city" && data.allowStart === false) {
    if (!allowOwner) throw new Error("server_admission_unconfirmed");
    const prepared = { mcVersion: "26.3", address: "127.0.0.1:25565", updateWarning: null };
    if (!delayNextEntry) return prepared;
    delayNextEntry = false;
    return new Promise((resolve) => { resumeEntry = () => resolve(prepared); });
  }
  if (command === "create_invite" && data.playerName === undefined) return { url: "https://example.test/i/fixture" };
  if (command === "client_categories") return {};
  if (command === "save_mod_template") {
    if(!data.entries) throw new Error("Expected template entries");
    templateEntries = data.entries;
    document.body.dataset.mods = String(templateEntries.length);
  }
  if (command === "get_mod_template" || command==="save_mod_template")
    return { revision: "fixture", entries: templateEntries, folders: [], migrationRequired: false, legacyEntries: [] };
  if (command === "fetch_cached_icon") return { data_url: null, warning: null };
  if (command === "get_player_skin") return document.documentElement.dataset.testHead ?? null;
  if (command === "get_java_debug_info") return {
    installations:[25,21,17,8].map(major=>({major,javaVersion:major+".0.1",directory:"zulu-"+major,vendor:"Azul",selected:true})),
    checks:[25,21,17,8].map(major=>({major,lastCheckedAt:1700000000,nextCheckAt:1700100000}))
  };
  if (command === "open_folder") throw new Error("Synthetic access failure");
  throw new Error(`Unexpected fixture command: ${command}`);
}, { shouldMockEvents: true });
await i18n.changeLanguage("ja");
const target = document.getElementById("root");
document.getElementById("boot")?.remove();
if (!target) throw new Error("Missing fixture root");
target.style.height = "100vh";
const noop = () => {};
function openSettings(){
  const config=fromStore(writable({...DEFAULT_SETTINGS,advanced:{...DEFAULT_SETTINGS.advanced,enabled:true}}));
  const view = mount(SettingsView,{target:document.body,props:{get settings(){return config.current},updateSettings:patch=>config.current=patch(config.current),manifestLoading:false,onBack:()=>void unmount(view),onRefreshManifest:noop}});
}
function openDebug(){
  const debugInfo:import("../../src/types").DebugInfo={
    javaPath:"/fixture/bin/java", javaVersion:"25.0.1",
    launcherPaths:{logs:"/fixture/logs",profiles:"/fixture/profiles"},
    launchMetricHistory:[120,130,140,150].map(totalPreSpawnMs=>({profileId:"Test Group · test",createdAt:1797000000-totalPreSpawnMs,versionId:"26.3",javaSpawnMs:10,stages:[],totalPreSpawnMs}))
  };
  const view = mount(DebugView,{target:document.body,props:{debugInfo,settings:DEFAULT_SETTINGS,savedAuth:null,profiles:[],profileRunStates:{},onBack:()=>void unmount(view)}});
}
function openAccounts(){
  const account={username:me.name,uuid:me.uuid,expires_at:0};
  const close=()=>{void unmount(view)};
  const view=mount(AccountPanel,{target:document.body,props:{
    accounts:[{username:"Ren",expires_at:0},account],savedAuth:account,activeAccountUuid:me.uuid,
    onAddAccount:noop,onLogoutRequest:noop,onClose:close,
    onSwitchAccount:next=>{document.body.dataset.choice=next.username;close()}
  }});
}
mount(GroupsShell, { target, props: {
  onAccount:openAccounts,
  advancedEnabled:false,
  onRequestAdvanced:()=>{
    document.body.dataset.advanced="requested";
    const close=()=>void unmount(view,{outro:true});
    const view=mount(AdvancedModeDialog,{target:document.body,props:{onCancel:close,onEnable:()=>{
      document.body.dataset.advanced="enabled";
      close();
    }}});
  },
  me, profiles: [{ id: "client", name: "City client", mcVersion: "26.3", loader: "fabric", createdAt: "2026-11-30", lastLaunchedAt: "2026-12-01T20:00:00Z" }], get runStates() { return {client:{phase:client.current,dlProgress:null}}; }, releases: ["26.3"], gameError: undefined, debugVisible: true,
  onClearGameError: noop, onLogin: noop, onCreateProfile: async () => null,
  onLaunch: async (_profile, address) => { launched.push(address); }, onStop: async () => {}, onOpenSettings: openSettings, onOpenDebug: openDebug,
} });
Object.assign(window, {
  fixturePhase: (phase: GamePhase) => { client.current = phase; },
  fixtureOwnerAllowed: (allowed: boolean) => { allowOwner = allowed; },
  fixtureDelayEntry: () => { delayNextEntry = true; },
  fixtureResumeEntry: () => { const resume = resumeEntry; resumeEntry = undefined; resume?.(); },
  fixtureMoveMarker: () => { renX = 8; },
  fixtureCommands:()=>commands.slice(),
  fixtureLog:(line:string)=>emit("hosted-server://log",{id:"city",line}),
  fixturePlayerJoins: (names = ["Yuki"]) => {
    cityPlayers = names;
    return emit("hosted-server://presence", { id: "city", players: cityPlayers });
  },
  fixtureLaunches: () => launched.slice(),
  fixtureGroupCount: () => groups.length,
});
