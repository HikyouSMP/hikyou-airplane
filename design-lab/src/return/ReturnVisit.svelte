<script lang="ts">
  import { onMount } from "svelte";
  import { ArrowDownLeft, ArrowRight, Copy, Link, Power, RotateCcw, Users, X } from "@lucide/svelte";
  import MapMarkerGlyph from "../../../src/features/multiplayer/map/MapMarkerGlyph.svelte";
  import { project } from "../../../src/features/multiplayer/map/mapMarker";
  import ManageWorld from "./ManageWorld.svelte";
  import WorldMap from "./WorldMap.svelte";
  import type { Action, AdminAction, Move, Seat, View } from "./model";

  const params = new URLSearchParams(location.search);
  const suppliedRoom = params.get("room");
  const room = suppliedRoom && /^[a-zA-Z0-9-]{1,48}$/.test(suppliedRoom) ? suppliedRoom : crypto.randomUUID();
  const seat: Seat = params.get("seat") === "guest" ? "guest" : "host";
  let invitation = $state(params.get("invite"));
  type Snapshot = View & { epoch: string };
  let view = $state.raw<Snapshot | null>(null);
  let sending = $state(false);
  let problem = $state("");
  let share = $state("");
  let copied = $state(false);
  let home = $state<HTMLButtonElement>();
  let managing = $state(false);
  let connectionError = $state("");
  let closed = false;
  let reading = false;
  let requestId = 0;

  function href(target: Seat, token?: string) {
    const url = new URL(location.pathname, location.href);
    url.searchParams.set("room", room);
    if (target === "guest") url.searchParams.set("seat", target);
    if (token) url.searchParams.set("invite", token);
    return url.href;
  }

  async function fetchView(action?: Action | AdminAction | Move | "invite" | "reset") {
    const query = new URLSearchParams({ room, seat });
    if (invitation) query.set("invite", invitation);
    if (action) query.set("action", action);
    const response = await fetch(`/__return?${query}`, { method: action ? "POST" : "GET", cache: "no-store" });
    if (!response.ok) throw new Error("試作との接続を確認できませんでした。");
    return response.json();
  }

  function apply(next: Snapshot) {
    if (view?.epoch === next.epoch && view.revision === next.revision && view.playerReady === next.playerReady) return;
    view = next;
    if (seat === "guest" && next.guestSaved && invitation) {
      invitation = null;
      history.replaceState(null, "", href(seat));
    }
  }

  async function refresh() {
    if (sending || closed || reading) return;
    reading = true;
    const id = ++requestId;
    try {
      const next = await fetchView();
      if (id === requestId && !closed) { apply(next); connectionError = ""; }
    } catch (error) {
      if (id === requestId && !closed) connectionError = String(error);
    } finally {
      reading = false;
    }
  }

  async function act(action: Action | AdminAction | Move | "invite" | "reset") {
    if (sending) return false;
    sending = true; requestId++; problem = "";
    try {
      const result = await fetchView(action);
      if (action === "invite") { share = href("guest", result.invite); copied = false; }
      else if (action === "reset") { share = ""; view = null; }
      else apply(result);
      if (["leave", "cancel", "quit"].some((value) => value === action)) requestAnimationFrame(() => home?.focus());
    } catch (error) { problem = String(error); return false; }
    finally { sending = false; }
    if (action === "reset") void refresh();
    return true;
  }

  async function copy() {
    try { await navigator.clipboard.writeText(share); copied = true; }
    catch { problem = "コピーできませんでした。下のリンクを選択してコピーできます。"; }
  }

  onMount(() => {
    if (!suppliedRoom) history.replaceState(null, "", href(seat, invitation ?? undefined));
    void refresh();
    const timer = setInterval(() => void refresh(), 240);
    return () => { closed = true; clearInterval(timer); };
  });

  const invitedVisit = $derived(seat === "guest" && !!invitation && !view?.guestSaved);
  const entering = $derived(view?.stage === "entering");
  const inside = $derived(view?.stage === "inside");
  const canEnter = $derived(view?.admitted && view.hostDevice && (seat === "host" || view.world !== "closed"));
  const opening = $derived(view?.world === "opening");
  const status = $derived(!view ? "ワールドを確認中" : !view.known ? "招待が見つかりません" : !view.admitted ? "参加は許可されていません" : !view.hostDevice ? "ホストに接続できません" : inside ? "ワールドに入りました" : entering ? (opening ? "ワールドを開いています" : view.playerReady ? "ワールドに接続しています" : "参加の準備をしています") : view.present.length ? `${view.present.map((who) => who === "host" ? "ゆう" : "そら").join("と")}が遊んでいます` : view.world === "open" ? "開いています" : opening ? "ワールドを開いています" : "閉じています");
  const map = { width: 224, height: 144, center_x: 0, center_z: 0, step: 1 };
  const keys: Readonly<Record<string, Move>> = { ArrowUp: "north", ArrowLeft: "west", ArrowDown: "south", ArrowRight: "east" };

  function input(event: KeyboardEvent) {
    if (event.key === "Escape" && entering && !managing) void act("cancel");
    const direction = keys[event.key];
    if (!direction || !inside || managing || event.altKey || event.ctrlKey || event.metaKey ||
      event.target instanceof HTMLElement && event.target.closest("input, select, textarea, [contenteditable], .experiment")) return;
    event.preventDefault();
    void act(direction);
  }

  function primary() {
    if (sending) return;
    if (inside) void act("leave");
    else if (entering) void act("cancel");
    else if (canEnter) void act("enter");
    else void refresh();
  }
</script>

<svelte:window onkeydown={input}/>

<header class="top">
  <button class="wordmark" type="button" onclick={() => { managing = false; requestAnimationFrame(() => home?.focus()); }}>Hikyou<span> / </span><small>ワールド</small></button>
  <span class="account">{seat === "host" ? "ゆう" : "そら"}</span>
  <details class="experiment">
    <summary>試作条件</summary>
    <div class="controls">
      <p>架空のワールド。Minecraftは起動しません。</p>
      <button onclick={() => act("evict")} disabled={view?.client !== "parked" || inside}>待機クライアントを破棄</button>
      <button onclick={() => act("fail-wake")} disabled={view?.client !== "parked" || view?.stage !== "outside"} aria-pressed={view?.failWake ?? false}>{view?.failWake ? "次の復帰失敗を取り消す" : "次の復帰を失敗させる"}</button>
      {#if seat === "host"}
        <button onclick={() => act(view?.hostDevice ? "disconnect" : "reconnect")} aria-disabled={sending}>{view?.hostDevice ? "ホストをオフラインにする" : "ホストをオンラインに戻す"}</button>
        <button onclick={() => act("reset")} aria-disabled={sending}><RotateCcw size={15}/> 試作をリセット</button>
      {/if}
      {#if view}<small>クライアント：{view.client} ／ 参加試行：{view.attempts}回</small>{/if}
      {#if inside}<small>試作のワールド内では矢印キーで位置を動かせます。</small>{/if}
    </div>
  </details>
</header>

<main>
  {#if managing && view?.access}
    <ManageWorld access={view.access} busy={sending} onAction={act} onBack={() => { managing = false; requestAnimationFrame(() => document.getElementById("manage-world")?.focus()); }} />
  {/if}
  <div hidden={managing}>
  {#if !view}
    <p class="status" role="status">ワールドを確認中</p>
  {:else if !view.known}
    <section class="unknown" aria-labelledby="unknown">
      <h1 id="unknown">招待が必要です</h1>
      <p>ゆうから届いた招待リンクを開いてください。</p>
    </section>
  {:else}
    <section class="place" class:inside aria-labelledby="place-name">
      <div class="map">
        {#if view.admitted}
        <WorldMap />
        <div class="map-label"><span>木の橋</span></div>
        {#if inside}<span class="in-world" role="status">ワールド内<span> · </span>試作</span>{/if}
        {#if view.markers.length}
          <svg class="markers" viewBox="0 0 224 144" preserveAspectRatio="xMidYMid slice" role="img" aria-label="地図上のプレイヤー">
            {#each view.markers as marker (marker.name)}
              {@const position = project(map, marker)}
              {#if position}<MapMarkerGlyph name={marker.name} {position}/>{/if}
            {/each}
          </svg>
        {/if}
        {:else}<p class="map-unavailable">地図は共有されていません</p>{/if}
      </div>
      <div class="place-info">
        <p class="context">{invitedVisit ? "ゆうからの招待" : "いつもの仲間"}</p>
        <h1 id="place-name">川沿いの村</h1>
        <div class="status" aria-live="polite"><span class:open={view?.world === "open" && view.hostDevice}>{status}</span></div>
        <div class="primary-slot">
          <button class:main-action={inside || (!entering && canEnter)} class:neutral={entering || (!inside && !canEnter)} bind:this={home} aria-disabled={sending} onclick={primary}>
            {#if inside}<ArrowDownLeft size={18}/> 村から離れる
            {:else if entering}<X size={17}/> キャンセル
            {:else if canEnter}{seat === "host" && view.world === "closed" ? "村を開いて遊ぶ" : invitedVisit ? "招待を受けて入る" : "村へ戻る"}<ArrowRight size={18}/>
            {:else}<RotateCcw size={17}/> 状態を確認{/if}
          </button>
        </div>
        <div class="supporting">
          {#if view.canInvite}<button class="text" aria-disabled={sending} onclick={() => act("invite")}><Link size={17}/> 友達を誘う</button>{/if}
          {#if view.access}<button id="manage-world" class="text" onclick={() => (managing = true)}><Users size={17}/> プレイヤー管理</button>{/if}
          {#if inside || view.client === "parked"}<button class="text" aria-disabled={sending} onclick={() => act("quit")}><Power size={17}/> クライアントを終了</button>{/if}
        </div>
        {#if share}
          <div class="invite" aria-label="招待リンク">
            <input aria-label="招待リンク" value={share} readonly onclick={(event) => event.currentTarget.select()} />
            <button class="text" onclick={copy}><Copy size={16}/> {copied ? "コピーしました" : "コピー"}</button>
          </div>
        {/if}
      </div>
    </section>
  {/if}
  </div>
  {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
  {#if connectionError}<p class="problem" role="alert">{connectionError}</p>{/if}
</main>

<style>
  :global(*) { box-sizing:border-box; }
  :global(body) { margin:0;background:#202321;color:#eeefe8;font-family:"Google Sans Flex Variable","Noto Sans JP Variable",sans-serif; }
  button { font:inherit;-webkit-tap-highlight-color:transparent; }
  button:focus-visible,input:focus-visible,summary:focus-visible { outline:2px solid #d6e6bd;outline-offset:4px; }
  .top { min-height:68px;max-width:1320px;padding:12px 40px;margin:auto;display:flex;align-items:center;gap:24px; }
  .wordmark { color:inherit;text-decoration:none;font-size:20px;font-weight:700;background:none;padding:0; }
  .wordmark span,.wordmark small { color:#b3bbb1;font-size:13px;font-weight:500; }
  .account { margin-left:auto;color:#cbd1c6;font-size:14px; }
  .experiment { position:relative;z-index:2;color:#b3bbb1;font-size:13px; }
  summary { cursor:pointer; }
  .controls { position:absolute;right:0;top:32px;width:min(264px,80vw);display:grid;gap:8px;padding:16px;background:#303630;border-radius:8px;box-shadow:0 8px 20px #0004; }
  .controls p { margin:0 0 8px; }
  .controls button { padding:8px;text-align:left; }
  main { max-width:1160px;margin:0 auto;padding:60px 40px 48px; }
  .place { display:grid;grid-template-columns:minmax(0,1.65fr) minmax(220px,1fr);gap:48px;align-items:start; }
  .map { position:relative;aspect-ratio:1.48;min-width:0;overflow:hidden;border-radius:8px;background:#364a43; }
  .map-label { position:absolute;top:73%;left:51%;transform:translate(-50%,-50%);font-size:12px;color:#f2efe2;background:#202321df;border-radius:4px;padding:4px 8px; }
  .in-world { position:absolute;left:12px;top:12px;background:#202321e8;padding:6px 10px;border-radius:4px;font-size:12px; }
  .in-world span { color:#afcd8f; }
  .markers { position:absolute;inset:0;width:100%;height:100%;fill:#fff5db;stroke:#28392f;stroke-width:.35;pointer-events:none; }
  .map-unavailable { padding:24px;color:#eeefe8; }
  .place-info { min-width:0;padding-top:72px; }
  .context { color:#b3bbb1;font-size:13px;line-height:1.5;margin:0 0 8px; }
  h1 { margin:0;font-size:44px;line-height:1.22;font-weight:650; }
  .status { font-size:15px;color:#c6cec3;margin:16px 0 24px;min-height:24px; }
  .status .open { color:#c3d8a9; }
  .primary-slot { min-height:48px; }
  button { border:0;border-radius:6px;color:inherit;background:#313831;cursor:pointer; }
  button:disabled { cursor:default;opacity:.55; }
  .main-action,.neutral,.text { display:inline-flex;gap:8px;align-items:center;justify-content:center; }
  .main-action,.neutral { min-height:48px;min-width:176px;max-width:100%;padding:8px 16px;font-weight:600;font-size:15px; }
  .main-action { background:#afcd8f;color:#202321;transition:background-color 130ms ease-out,transform 100ms ease-out; }
  .main-action:hover:not(:disabled) { background:#c5dfa8; }
  .main-action:active:not(:disabled) { transform:translateY(2px); }
  .supporting { display:flex;flex-wrap:wrap;gap:8px 20px;min-height:40px;margin-top:12px; }
  .text { color:#cbd1c6;background:none;font-size:13px;text-decoration:none; }
  .text { min-height:36px;padding:0; }
  .text:hover:not(:disabled) { color:#f3f5ed;text-decoration:underline;text-underline-offset:3px; }
  .invite { display:flex;flex-wrap:wrap;gap:8px 16px;border-top:1px solid #ffffff25;margin-top:8px;padding-top:8px; }
  .invite input { min-width:0;flex:1;font:inherit;font-size:12px;color:#d6ddd1;background:#292f2a;border:0;padding:8px;border-radius:4px; }
  .problem { margin:24px 0 0;color:#f2a18e;font-size:14px; }
  .unknown p { color:#cbd1c6; }
  @media(max-width:740px) { .place { grid-template-columns:1fr;gap:28px; } .place-info {padding-top:0} main { padding:24px; } .top { padding-inline:24px;gap:16px; } h1 { font-size:36px; } }
  @media(prefers-reduced-motion:reduce) { .main-action { transition:none; } .main-action:active:not(:disabled){ transform:none; } }
</style>
