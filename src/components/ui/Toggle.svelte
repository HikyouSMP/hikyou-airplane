<script lang="ts">
  import { getContext } from "svelte";
  import { createTranslation } from "../../lib/i18n.svelte";
  import Switch from "./Switch.svelte";
  let { on, onToggle, "aria-label": ariaLabel }: { on: boolean; onToggle: () => void; "aria-label"?: string } = $props();
  const settingLabel = getContext<(() => string) | undefined>("hikyou-settings-label");
  const { t } = createTranslation();
</script>

<Switch checked={on} label={ariaLabel ?? settingLabel?.() ?? t("common.enable")} onchange={onToggle} />
