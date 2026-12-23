<script lang="ts">
  import { createTranslation } from "../../lib/i18n.svelte";
  import { useModDecisions } from "./state/useModDecisions.svelte";
  import { decisionActions, visibleDecisions } from "./model/modLifecycle";
  import ModFailureDetails from "./ModFailureDetails.svelte";

  let { profileId = null, panel = false, profileNames = {}, launchReview=false, onAccepted }: {
    onAccepted?:()=>Promise<void>;
    launchReview?:boolean;
    profileId?: string | null;
    panel?: boolean;
    profileNames?: Record<string, string>;
  } = $props();
  const { t } = createTranslation();
  const model = useModDecisions(() => profileId);
  const visible = $derived(visibleDecisions(model.decisions, panel)
    .filter(decision => !launchReview || decision.phase !== "accepted"));
</script>

{#if launchReview && !visible.length && !model.loadFailed}
  <p role="status">{t(model.loading?"common.fetching":"mod_decisions.no_proposal")}</p>
{/if}
{#if model.loadFailed || model.answerFailed || model.eventsFailed || visible.length}
  <section data-mod-decisions  class={["shrink-0 text-ui-compact text-t2 overflow-y-auto sb", { "review": launchReview }]}>
    {#if model.loadFailed || model.answerFailed || model.eventsFailed}
      <div role="alert" class="px-3 py-2 flex items-start gap-2">
        <span class="min-w-0 flex-1 break-words">{t(model.loadFailed ? "mod_decisions.load_failed" : model.eventsFailed ? "mod_lifecycle.events_failed" : "mod_decisions.answer_failed")}</span>
        <button class="modal-btn shrink-0" disabled={model.busy} onclick={() => model.retry()}>{t("common.retry")}</button>
      </div>
    {/if}
    <ModFailureDetails failures={model.failures} />
    {#each visible as decision (`${decision.profileId}:${decision.id}`)}
      {const mods = $derived(t('mod_decisions.omission_count',{count:decision.omitted.length}))}
      <div data-mod-decision={decision.id} data-phase={decision.phase} class="decision">
        <div class="text-ui-compact text-t3 break-words">{#if !panel}{profileNames[decision.profileId] ?? t("mod_decisions.profile")} · {/if}{decision.target}</div>
        <p class="summary">{t(`mod_decisions.${decision.phase}`, { mods })}</p>
        <details class="mt-1" open={launchReview}><summary class="cursor-pointer">{t('mod_decisions.affected')}</summary><ul class="pl-4 my-1">{#each decision.omitted as mod(mod.key)}<li>{mod.name}</li>{/each}</ul></details>
        {#if decision.phase!=="accepted"}
          <p class="m-0 mt-2 break-words text-t2">{t("mod_decisions.composition_warning")}</p>
        {/if}
        <div class="actions">
          {#each decisionActions(decision.phase) as action (action)}
            <button  class={["modal-btn decision-action max-w-full text-left", { "primary": action==="accept" }]} disabled={model.busy || model.loadFailed} onclick={async () => {
              const applied=await model.answer(decision,action);
              if(applied && action==="accept")await onAccepted?.();
            }}>{t(`mod_decisions.${action}`, { mods })}</button>
          {/each}
        </div>
      </div>
    {/each}
  </section>
{/if}

<style>
  section:not(.review){max-height:192px}
  .decision{padding:12px}
  .review .decision{padding:0;display:grid;gap:12px;font:var(--body)}
  .summary{margin:0;color:var(--text-1);font:var(--label);overflow-wrap:anywhere}
  .review details{background:var(--ink-3);border-radius:12px;padding:12px 16px;margin:0}
  .review summary{font:var(--label);color:var(--text-1)}
  .review ul{list-style:none;margin:8px 0 0;padding:0;max-height:24vh;overflow:auto;line-height:1.65;overflow-wrap:anywhere}
  .review p:not(.summary){margin:0;font:var(--meta);color:var(--text-2)}
  .actions{display:flex;justify-content:flex-end;gap:8px;flex-wrap:wrap;padding-top:8px}
  .review .decision-action{min-height:44px;padding-inline:20px}
  .review .decision-action:not(.primary){background:transparent}
  .review .decision-action:not(.primary):hover{background:var(--hover-layer)}
  .decision-action { height: auto; min-height: 32px; padding-top: 6px; padding-bottom: 6px; white-space: normal; overflow-wrap: anywhere; }
</style>
