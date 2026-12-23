<script lang="ts">
  import SettingSelect from "../../components/ui/SettingSelect.svelte";
  import MaterialSlider from "../../components/ui/MaterialSlider.svelte";
  import { createTranslation } from "../../lib/i18n.svelte";
  import type { Group } from "./api";

  let { groups, signedIn, onLogin, onCancel, onCreate }: {
    groups: Group[];
    signedIn: boolean;
    onLogin: () => void;
    onCancel: () => void;
    onCreate: (name: string, groupId: string, memoryMb: number) => Promise<void>;
  } = $props();
  const { t } = createTranslation();
  let name = $state("");
  let groupId = $state("");
  let memory = $state(4);
  let eula = $state(false);
  let creating = $state(false);
  let error = $state("");

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (!signedIn || !name.trim() || !eula || creating) return;
    creating = true; error = "";
    try { await onCreate(name.trim(), groupId, memory * 1024); }
    catch (reason) { error = String(reason); }
    finally { creating = false; }
  }
</script>

<section>
  <h1>{t("groups.create_server")}</h1>
  {#if !signedIn}
    <p>{t("groups.err_sign_in")}</p>
    <button class="primary" onclick={onLogin}>{t("groups.sign_in")}</button>
  {:else}
    <form onsubmit={submit}>
      <label for="server-name">{t("groups.server_name")}</label>
      <input class="field" id="server-name" bind:value={name} maxlength="40" required disabled={creating} />
      <details>
        <summary>{t("groups.advanced_world")}</summary>
        {#if groups.length}
          <SettingSelect label={t("groups.server_group")} value={groupId} disabled={creating}
            options={[{value:"",label:t("groups.separate_server")},...groups.map(g=>({value:g.id,label:g.name}))]} onChange={v=>groupId=v}/>
        {/if}
        <span>{t("groups.memory", { gb: memory })}</span>
        <MaterialSlider label={t("groups.memory",{gb:memory})} min={2} max={16} step={1} value={memory} onChange={value=>memory=value} disabled={creating}/>
      </details>
      <label class="eula"><input type="checkbox" bind:checked={eula} disabled={creating} />{t("groups.eula")} (aka.ms/MinecraftEULA)</label>
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <div class="actions">
        <button class="secondary" type="button" onclick={onCancel} disabled={creating}>{t("common.cancel")}</button>
        <button class="primary" disabled={!name.trim() || !eula || creating}>{creating ? t("groups.creating") : t("groups.create_server")}</button>
      </div>
    </form>
  {/if}
</section>

<style>
  section { width: min(100%, 460px); display: grid; gap: 16px; }
  h1, p { margin: 0; }
  form, details { display: grid; gap: 8px; }
  details { margin: 4px 0 12px; }
  summary { cursor: pointer; }
  input:not([type=checkbox]){width:100%;min-height:var(--control-height)}
  .eula, .actions { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; }
  .eula{display:grid;grid-template-columns:20px minmax(0,1fr);gap:12px;min-height:44px;font:var(--meta);cursor:pointer}
  .actions { margin-top: 12px; padding-top:16px;border-top:1px solid var(--line-2);justify-content:flex-end }
  .error { color: var(--danger); overflow-wrap: anywhere; }
  button{justify-self:start}
  button:disabled { opacity: .55; cursor: default; }
</style>
