<script lang="ts">
  import { onMount } from "svelte";
  import { X } from "../../icons";
  import { createTranslation } from "../../lib/i18n.svelte";
  import type { Profile } from "../../types";
  import ModDecisions from "./ModDecisions.svelte";
  const {t}=createTranslation();
  let {profile,close,resume}:{profile:Profile;close:()=>void;resume:()=>Promise<void>}=$props();
  let dialog:HTMLDialogElement;
  onMount(()=>dialog.showModal());
</script>

<dialog bind:this={dialog} onclose={close} aria-label={t("mod_decisions.review")}>
  <header><h2>{t("mod_decisions.review")}</h2>
    <button class="tool" aria-label={t("common.close")} onclick={()=>dialog.close()}><X size={20}/></button>
  </header>
  <p>{profile.name}</p>
  <ModDecisions panel profileId={profile.id} launchReview onAccepted={resume}/>
</dialog>

<style>
  dialog{margin:auto;background:var(--ink-2);color:var(--text-1);border:0;border-radius:20px;width:min(520px,94vw);max-height:90vh;padding:24px;box-shadow:var(--elevation-8)}
  dialog::backdrop{background:rgb(0 0 0 / .48)}
  header{display:flex;align-items:center;justify-content:space-between}
  h2{font:var(--title)}
  p{font:var(--meta);color:var(--text-2);margin:12px 0;overflow-wrap:anywhere}
  .tool{display:grid;place-items:center;cursor:pointer;width:40px;height:40px;border-radius:50%}
  .tool:hover{background:var(--hover-layer)}
  dialog :global([data-mod-decisions]){max-height:calc(90vh - 152px);font:var(--body)}
  @media(prefers-reduced-motion:no-preference){dialog[open]{animation:hk-arrive var(--enter) var(--ease-out)}}
</style>
