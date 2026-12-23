<script lang="ts">
  import { onMount } from "svelte";
  import { eventScope } from "../../lib/eventScope";
  import ErrorBoundary from "../../components/ErrorBoundary.svelte";
  import LogInspectorLoading from "./LogInspectorLoading.svelte";
  import { createTranslation } from "../../lib/i18n.svelte";
  const { i18n } = createTranslation();
  const gameLog = import("./GameLog.svelte");
  onMount(() => {
    const events = eventScope();
    void events.on<string>("log://language-changed", ({ payload }) => {
      if (payload) i18n.changeLanguage(payload).catch(console.error);
    });
    return events.dispose;
  });
</script>

<ErrorBoundary>
  {#await gameLog}
    <LogInspectorLoading />
  {:then module}
    <module.default mode="log" />
  {:catch error}
    <div class="tool-window log-inspector-window p-6 text-danger">{error instanceof Error ? error.message : String(error)}</div>
  {/await}
</ErrorBoundary>
