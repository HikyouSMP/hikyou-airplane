<script lang="ts">
  import { createTranslation } from "../../lib/i18n.svelte";
  import SettingSelect from "../../components/ui/SettingSelect.svelte";
  import { Play } from "../../icons";
  import type { DownloadProgress, GamePhase, Profile } from "../../types";

  let { profilePanel, me, profiles, runStates, releases, onLogin, onCreateProfile, onLaunch, onStop }: {
    profilePanel?:import("svelte").Snippet<[Profile,()=>void]>;
    me: { name: string; uuid: string | null } | null;
    profiles: Profile[];
    runStates: Record<string, { phase: GamePhase; dlProgress: DownloadProgress | null }>;
    releases: string[];
    onLogin: () => void;
    onCreateProfile: (mcVersion: string, loader: "fabric") => Promise<Profile | null>;
    onLaunch: (profile: Profile) => Promise<void>;
    onStop: (profileId: string) => Promise<void>;
  } = $props();
  let selected=$state("");
  const current=$derived(profiles.find(p=>p.id===selected));
  let expanded=$state(false);
  let version = $state("");
  let creatingClient = $state(false);
  const chosenVersion = $derived(version || releases[0] || "");
  $effect(() => { if (!version && releases[0]) version = releases[0]; });
  const phase = (id: string): GamePhase => runStates[id]?.phase ?? "idle";
  async function makeClient() {
    if (!chosenVersion || creatingClient) return;
    creatingClient = true;
    try { await onCreateProfile(chosenVersion, "fabric"); } finally { creatingClient = false; }
  }
  const { t } = createTranslation();
</script>

<section class="me">
    <header class="head">
      <div class="who">
        <h1>{t("groups.single_play")}</h1>
        <p class="meta">{me?.name ?? t("groups.signed_out")}</p>
      </div>
      {#if !me}<button class="primary" onclick={onLogin}>{t("groups.sign_in")}</button>{/if}
    </header>

    <div class={["split", { "editing": !!current }]}>
    <section class="block">
      <form class="make" onsubmit={e=>{e.preventDefault();void makeClient()}}>
        <SettingSelect below label={t("groups.version")} value={chosenVersion} disabled={!releases.length} options={releases.map(id=>({value:id,label:id}))} onChange={v=>version=v}/>
        <button class="secondary" disabled={!chosenVersion || creatingClient}>{creatingClient ? t("groups.creating_client") : t("groups.make_client")}</button>
      </form>
      <ul class="list">
        {#each (expanded ? profiles : profiles.slice(0,5)) as profile (profile.id)}
          {const state = $derived(phase(profile.id))}
          <li class="item">
            <button class="text" aria-pressed={selected===profile.id} title={t("profile.edit_settings")} disabled={state!=="idle"} onclick={()=>selected=profile.id}>
              <span class="name">{profile.name}</span>
              <span class="sub"><span class="ver">{profile.resolved?.mcVersion ?? profile.mcVersion}</span> ・ {profile.resolved?.loader ?? profile.loader}{state !== "idle" ? ` ・ ${t(`groups.phase_${state}`)}` : ""}</span>
            </button>
            {#if state === "running"}
              <button class="secondary" onclick={() => onStop(profile.id)}>{t("groups.stop")}</button>
            {:else}
              <button class="ghost" title={t("groups.play")} aria-label={t("groups.play")+" "+profile.name} disabled={state!=="idle"} onclick={()=>{selected="";void onLaunch(profile)}}><Play size={18}/></button>
            {/if}
          </li>
        {:else}
          <li class="empty">{t("groups.no_clients")}</li>
        {/each}
      </ul>
      {#if profiles.length>5}<button class="text-action" onclick={()=>expanded=!expanded} aria-expanded={expanded}>{t(expanded?"groups.few_profiles":"groups.all_profiles")}</button>{/if}
    </section>
    {#if current && profilePanel}
      {#key current.id}<aside>{@render profilePanel(current,()=>selected="")}</aside>{/key}
    {/if}
    </div>
</section>

<style>
  .me { padding: 36px 48px 56px; display: flex; flex-direction: column; gap: 36px; max-width:1320px;container-type:inline-size; }
  .split{display:grid;gap:24px;align-items:start}
  .split.editing{grid-template-columns:minmax(0,1fr) minmax(320px,42%)}
  aside{position:sticky;top:16px}
  .item:has([aria-pressed=true]){background:var(--accent-soft)}
  @container(max-width:680px){.split.editing{grid-template-columns:100%}aside{position:static;grid-row:1}}
  .head { display: flex; align-items: center; gap: 16px; }
  .who { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 4px; }
  h1 { margin: 0; font-size:var(--size-title); font-weight: 600; letter-spacing: 0; }
  .meta { margin: 0; color: var(--text-2); font-size:var(--size-meta); }
  .block { display: flex; flex-direction: column; gap: 8px; }
  .list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 2px; }
  .item { display: flex; align-items: center; gap: 14px; padding: 10px 12px; border-radius: 12px; transition: background-color .15s ease; }
  .item:has(.text:enabled:hover) { background: var(--ink-3); }
  .text-action{margin-inline-start:12px}
  .text { text-align:left;align-items:flex-start; min-height:48px; justify-content:center;flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .name { font:var(--body);font-weight:550; overflow-wrap: anywhere; }
  .sub { font:var(--meta); color: var(--text-2); }
  .ver { font-variant-numeric: tabular-nums; }
  .empty { padding: 10px 12px; color: var(--text-3); font-size:var(--size-meta); }
  .make { display: flex; gap: 8px; flex-wrap:wrap; align-items: center; padding: 6px 12px 0; }
</style>
