<script lang="ts">
  import { LogOut, UserPlus } from "../../icons";
  import { createTranslation } from "../../lib/i18n.svelte";
  import { onMount } from "svelte";
  import type { StoredAuth } from "../../types";
  import Face from "../multiplayer/Face.svelte";

  let { accounts, savedAuth, activeAccountUuid, onClose, onSwitchAccount, onAddAccount, onLogoutRequest, authPending = false }: {
    accounts: StoredAuth[];
    savedAuth: StoredAuth | null;
    activeAccountUuid: string | null;
    onClose: () => void;
    onSwitchAccount: (account: StoredAuth) => void;
    onAddAccount: () => void;
    onLogoutRequest: (account: StoredAuth) => void;
    authPending?: boolean;
  } = $props();
  const { t } = createTranslation();
  const active = $derived(activeAccountUuid ?? savedAuth?.uuid);
  const current = (a:StoredAuth) => active ? a.uuid===active : !!savedAuth && a.username===savedAuth.username;
  const entries = $derived.by(()=>{
    const list = [...accounts];
    if(savedAuth && !list.some(current)) list.push(savedAuth);
    return list.sort((a,b)=>(a.username??"").localeCompare(b.username??"","en",{sensitivity:"base"}) || (a.uuid??"").localeCompare(b.uuid??""));
  });
  let panel: HTMLDialogElement;
  onMount(()=>{
    const dialog=panel;
    dialog.showModal();
    return ()=>dialog.close();
  });
</script>

<dialog bind:this={panel} aria-label={t("account_dropdown.active_account")}
  oncancel={event=>{event.preventDefault();onClose()}}
  onkeydown={event=>{if(event.key==="Escape")event.stopPropagation()}}
  onclick={event=>{if(event.target===panel)onClose()}}>
  <div class="accounts">
    {#each entries as account (account.uuid ?? account.username)}
      {const name=$derived(account.username ?? t("account_dropdown.unknown_user"))}
      <div class={["entry", { "current": current(account) }]}>
        <button class="choose" disabled={authPending || current(account)} onclick={()=>onSwitchAccount(account)}>
          <Face name={name} uuid={account.uuid} size={40}/>
          <span>{name}{#if current(account)}<small>{t("account_dropdown.active_account")}</small>{/if}</span>
        </button>
        <button class="logout" title={t("auth.logout")} aria-label={t("auth.logout")+": "+name}
          disabled={authPending} onclick={()=>{onClose();onLogoutRequest(account)}}><LogOut size={18}/></button>
      </div>
    {/each}
    <button class="add" disabled={authPending} aria-busy={authPending} onclick={onAddAccount}>
      <UserPlus size={20}/>{t(authPending?"auth.logging_in":entries.length?"auth.add_account":"auth.login_microsoft")}
    </button>
  </div>
</dialog>
<style>
  dialog{position:fixed;inset:var(--bar) 16px auto auto;margin:0;width:min(352px,calc(100vw - 32px));max-height:calc(100dvh - var(--bar) - 16px);background:var(--ink-2);color:var(--text-1);border:0;border-radius:var(--pane-radius);padding:0;box-shadow:var(--elevation-8);transform-origin:top right}
  dialog[open]{animation:hk-reveal var(--enter) var(--ease-out)}
  dialog::backdrop{background:transparent}
  .accounts{padding:8px}
  .entry,button{display:flex;align-items:center;gap:12px;border-radius:16px}
  .entry{padding-right:8px;gap:4px}
  .current{background:var(--ink-3)}
  button{font:var(--body);text-align:left;cursor:pointer;min-height:var(--control-height)}
  button:disabled{cursor:default}
  .entry:has(.choose:enabled:hover),.add:enabled:hover{background:var(--hover-layer)}
  .choose{flex:1;min-width:0;padding:12px}
  span{flex:1;overflow-wrap:anywhere}
  small{display:block;font:var(--meta);color:var(--text-2)}
  .logout{width:44px;justify-content:center;color:var(--text-2)}
  .logout:enabled:hover{background:var(--hover-layer);color:var(--text-1)}
  .add{width:100%;margin-top:4px;padding:12px 20px;font:var(--label)}
</style>
