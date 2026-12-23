<script lang="ts">
  import { FileText, X } from "../../icons";
  import LaunchReportDialog from "./LaunchReportDialog.svelte";
  import { createTranslation } from "../../lib/i18n.svelte";

  let { error, onClose }: { error: string; onClose: () => void } = $props();
  const { t } = createTranslation();
  let review = $state<string | null>(null);
</script>

<div class="session-notice" role="alert">
  <span>{error}</span>
  <button class="text-action" type="button" title={t("launch_report.affordance")}
    aria-label={t("launch_report.affordance")} onclick={() => review = error}>
    <FileText size={18} />
  </button>
  <button class="text-action" type="button" title={t("common.close")}
    aria-label={t("common.close")} onclick={onClose}>
    <X size={18} />
  </button>
</div>

{#if review}
  <LaunchReportDialog error={review} onClose={() => review = null} />
{/if}

<style>
  span { flex: 1; min-width: 0; overflow-wrap: anywhere; max-height: 40vh; overflow: auto; }
  button { flex: 0 0 40px; height: 40px; padding: 0; }
</style>
