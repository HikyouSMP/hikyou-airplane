<script lang="ts">
  import { createTranslation } from "../../lib/i18n.svelte";
  import type { useModTemplate } from "./state/useModTemplate.svelte";
  import ModTemplatePanel from "./ModTemplatePanel.svelte";
  const { t } = createTranslation();
  let {model}: {model:ReturnType<typeof useModTemplate>}=$props();
</script>

<div class="management-group">
  <p>{t("groups.client_setup_hint")}</p>
  <ModTemplatePanel shared={model}/>
</div>
<style>
  p{font:var(--meta);color:var(--text-2);margin:0 0 16px}
</style>
