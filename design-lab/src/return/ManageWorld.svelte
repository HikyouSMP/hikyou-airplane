<script lang="ts">
  import { ArrowLeft, ShieldAlert } from "@lucide/svelte";
  import type { AdminAction, View } from "./model";

  let { access, busy, onAction, onBack }: {
    access: NonNullable<View["access"]>;
    busy: boolean;
    onAction: (action: AdminAction) => Promise<boolean>;
    onBack: () => void;
  } = $props();
  let confirm = $state<{ key: AdminAction; label: string; effect: string } | null>(null);
  let feedback = $state("");

  async function apply() {
    const action = confirm;
    if (!action || busy) return;
    if (await onAction(action.key)) {
      confirm = null;
      feedback = "変更を反映しました。";
    }
  }
</script>

<section aria-labelledby="manage-title">
  <button class="back" onclick={onBack}><ArrowLeft size={17}/> 川沿いの村</button>
  <h1 id="manage-title">プレイヤー管理</h1>
  <div class="person"><strong>そら</strong><span>{access.online ? "プレイ中" : "ワールド外"}</span></div>
  <dl>
    <div><dt>参加許可<span>{access.allowed ? "許可" : "未許可"}</span></dt><dd><button onclick={() => confirm = access.allowed
      ? { key:"unallow", label:"許可を取り消す", effect:"そらは今後入れなくなります。プレイ中なら退出します。" }
      : { key:"allow", label:"参加を許可", effect:"そらを許可リストに追加します。参加禁止は解除しません。" }}>{access.allowed ? "取り消す" : "許可する"}</button></dd></div>
    <div><dt>参加禁止<span>{access.banned ? "禁止中" : "禁止なし"}</span></dt><dd><button onclick={() => confirm = access.banned
      ? { key:"unban", label:"参加禁止を解除", effect:"禁止を解除します。許可リストは変更しません。" }
      : { key:"ban", label:"参加を禁止", effect:"そらは招待リンクを持っていても入れません。プレイ中なら退出します。" }}>{access.banned ? "解除する" : "禁止する"}</button></dd></div>
    <div><dt>管理権限 (OP)<span>{access.operator ? "付与済み" : "なし"}</span></dt><dd><button onclick={() => confirm = access.operator
      ? { key:"deop", label:"OPを解除", effect:"そらはOP専用コマンドを使えなくなります。" }
      : { key:"op", label:"OPを付与", effect:"そらがゲーム内で管理コマンドを使えるようになります。" }}>{access.operator ? "解除する" : "付与する"}</button></dd></div>
    <div><dt>今回の接続<span>参加許可は変更しません</span></dt><dd><button disabled={!access.online} onclick={() => confirm = { key:"kick", label:"今だけ退出させる", effect:"今の接続だけを終了します。参加許可があれば戻れます。" }}>キック</button></dd></div>
  </dl>
  {#if confirm}
    <div class="confirmation" role="group" aria-label="変更内容の確認">
      <p><ShieldAlert size={18}/><strong>{confirm.label}</strong></p>
      <p>{confirm.effect}</p>
      <div class="actions"><button disabled={busy} onclick={() => (confirm = null)}>キャンセル</button><button class="commit" disabled={busy} onclick={apply}>反映する</button></div>
    </div>
  {/if}
  <p role="status">{feedback}</p>
</section>

<style>
  section {max-width:740px;color:#eeefe8}
  h1 {font-size:32px;margin:20px 0 28px}
  .person {display:flex;align-items:center;gap:16px;margin-bottom:12px;font-size:18px}
  .person span, dt span {color:#b3bbb1;font-size:13px}
  dl {margin:0 0 24px}
  dl > div {border-top:1px solid #ffffff22;padding:12px 0;display:flex;justify-content:space-between;align-items:center;gap:8px}
  dt {display:grid;gap:4px}
  dd {margin:0}
  button {font:inherit;font-size:14px;min-height:40px;padding:6px 12px;border:0;border-radius:6px;color:inherit;background:#313831;cursor:pointer;}
  button:disabled {opacity:.55;cursor:default}
  button:focus-visible {outline:2px solid #d6e6bd;outline-offset:3px}
  .back,.confirmation p:first-child,.actions {display:flex;align-items:center;gap:8px}
  .back {padding-left:0;background:none}
  .confirmation {border-inline-start:3px solid #f2a18e;padding:8px 16px;background:#2a2d28}
  .actions {justify-content:flex-end}
  .commit {background:#afcd8f;color:#202321}
</style>
