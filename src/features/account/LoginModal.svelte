<script lang="ts">
  import { CheckCircle2, XCircle } from "../../icons";
  import { fade } from "svelte/transition";
  import { createTranslation } from "../../lib/i18n.svelte";
  import type { LoginState } from "../../types";
  import ModalBackdrop from "../../components/ui/ModalBackdrop.svelte";

  let { isOpen, state, errorMessage, onRetry, onClose }: {
    isOpen: boolean;
    state: LoginState;
    errorMessage?: string;
    onRetry?: () => void;
    onClose?: () => void;
  } = $props();
  const { t } = createTranslation();
  // Storage failures arrive as internal codes; keep the code for support.
  const message = $derived(errorMessage && /^accounts?_[a-z_]+$/.test(errorMessage)
    ? `${t("common.account_read_failed")} (${errorMessage})` : errorMessage);
</script>

{#if isOpen}
  <div class="login-layer" transition:fade={{duration:matchMedia("(prefers-reduced-motion: reduce)").matches?0:150}}>
    <div class="backdrop" onclick={onClose} role="presentation"><ModalBackdrop fixed /></div>
    <div class="dialog-surface modal-card" role="dialog" aria-modal="true" aria-labelledby="login-result">
      {#if state === "success"}
        <div class="mark"><CheckCircle2 size={32}/></div>
        <h2 id="login-result" class="modal-title">{t("login_modal.success_title")}</h2>
        <p class="modal-body" role="status">{t("login_modal.success_body")}</p>
      {:else}
        <div class="mark error"><XCircle size={32}/></div>
        <h2 id="login-result" class="modal-title">{t("login_modal.error_title")}</h2>
        <p class="modal-body" role="alert">{message || t("login_modal.error_unknown")}</p>
        <div class="modal-actions">
          <button class="modal-btn" onclick={onClose}>{t("common.close")}</button>
          <button class="modal-btn primary" onclick={onRetry}>{t("login_modal.try_again")}</button>
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .login-layer{position:fixed;inset:0;z-index:90;display:grid;place-items:center}
  .backdrop{position:absolute;inset:0}
  .modal-card{position:relative;text-align:center;overflow-wrap:anywhere}
  .mark{display:grid;place-items:center;color:var(--accent);margin-bottom:16px}
  .mark.error{color:var(--danger)}
  .modal-body:last-child{margin-bottom:0}
</style>
