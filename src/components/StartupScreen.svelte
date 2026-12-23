<script lang="ts">
  import { onMount } from "svelte";
  import { createTranslation } from "../lib/i18n.svelte";
  import bootMark from "../../src-tauri/icons/128x128.png";
  import ProgressRing from "./ui/ProgressRing.svelte";

  let { settingsLoaded }: { settingsLoaded: boolean } = $props();
  const { t } = createTranslation();
  let startupSlow = $state(false);
  onMount(() => {
    const timer = setTimeout(() => { startupSlow = true; }, 15_000);
    return () => clearTimeout(timer);
  });
</script>

<div class="app-cold-start-frame">
    <div class="startup-mark" role="status" aria-label={t("common.fetching")}><img width="64" height="64" src={bootMark} alt="Hikyou Airplane"/><ProgressRing size={24}/></div>
    {#if startupSlow}
    <p role="alert">
        {t("common.startup_waiting")}
        <code>({settingsLoaded ? "startup.account" : "startup.settings"})</code>
    </p>
    <button type="button" class="modal-btn" onclick={() => location.reload()}>{t("common.retry")}</button>
    {/if}
</div>
