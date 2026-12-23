<script lang="ts">
  import { fromAction } from "svelte/attachments";
  import { fade } from "svelte/transition";
  import { flushSync } from "svelte";
  import { createTranslation } from "../../lib/i18n.svelte";
  import ModalBackdrop from "../../components/ui/ModalBackdrop.svelte";
  import { focusDialogButton, moveDialogFocus } from "../../components/ui/ConfirmDialogKeyboard";
  let { onCancel, onEnable }: { onCancel: () => void; onEnable: () => void } = $props();
  const { t } = createTranslation();
  let enabling = $state(false);
  function enable() {
    if (enabling) return;
    flushSync(()=>{enabling = true});
    onEnable();
  }
  function depart(node: HTMLElement) {
    const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (!enabling) return fade(node,{duration:reduced?0:150});
    return fade(node,{delay:reduced?850:980,duration:reduced?0:260});
  }
</script>

<div class="adv-overlay absolute inset-0 z-90 flex items-center justify-center" data-released={enabling ? "" : undefined} out:depart>
  <ModalBackdrop />
  <div class="dialog-surface modal-card" role="dialog" aria-modal="true" aria-label={t("advanced_confirm.title")} tabindex="-1">
    <p class="modal-title">{t("advanced_confirm.title")}</p><p class="modal-body">{t("advanced_confirm.body")}</p>
    <div class="dlg-btns modal-actions" onkeydown={moveDialogFocus} role="toolbar" tabindex="-1" aria-label={t("advanced_confirm.title")}>
      <button {@attach fromAction(focusDialogButton)} onclick={onCancel} class="modal-btn">{t("common.cancel")}</button>
      <button onclick={enable} class="modal-btn primary">{t("common.enable")}</button>
    </div>
  </div>
  <div class="release" role="status">{t("advanced_confirm.enabled")}</div>
</div>

<style>
  .release{display:none;position:absolute;max-width:90%;text-align:center;font:var(--title);color:var(--text-1)}
  [data-released] .release{display:block}
  [data-released] .modal-card{opacity:0}
  @media(prefers-reduced-motion:no-preference){
    [data-released] .modal-card{animation:retreat 180ms ease-in both}
    [data-released] :global(.modal-backdrop){animation:clear 1240ms var(--ease-out) both}
    [data-released] .release{animation:reveal 360ms 140ms var(--ease-out) both}
    .release::after{content:"";display:block;margin:16px auto 0;height:2px;border-radius:1px;background:var(--accent);animation:open-line 800ms 150ms var(--ease-out) both}
  }
  @keyframes retreat{from{transform:none;opacity:1}to{transform:scale(.96);opacity:0}}
  @keyframes clear{0%,100%{backdrop-filter:blur(0)}25%,68%{backdrop-filter:blur(8px)}}
  @keyframes reveal{from{opacity:0;transform:translateY(6px)}to{opacity:1;transform:none}}
  @keyframes open-line{from{transform:scaleX(0)}55%{opacity:1}to{transform:scaleX(1);opacity:0}}
</style>
