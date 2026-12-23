<script lang="ts">
  // A full launcher window built from the current choices. Fictional data, real timing.
  import { Compass, Plus, Settings } from "@lucide/svelte";
  import type { Choices } from "./axes";
  import Mark from "./Mark.svelte";
  import People from "./People.svelte";
  import Place from "./Place.svelte";
  import { PEOPLE } from "./samples";
  import type { Sim } from "./sim.svelte";

  let { sim, choices }: { sim: Sim; choices: Choices } = $props();

  const g = $derived(sim.group);
  const others = $derived(g.present.filter((id) => id !== "me"));
  const absent = $derived(choices.presence === "always" ? g.members.filter((id) => !g.present.includes(id)) : []);
  const busy = $derived(sim.phase === "waking" || sim.phase === "syncing" || sim.phase === "launching" || sim.phase === "offline");
  const unit = $derived(choices.space === "extreme" ? 9 : choices.space === "generous" ? 8 : choices.space === "tight" ? 6 : 7);
  const placeGlow = $derived(
    choices.progress === "lights" && busy ? Math.max(0.08, sim.progress) : g.present.length > 0 ? 1 : 0,
  );
  const hot = $derived(others.length > 0 && sim.phase === "idle");
  const personPx = $derived(choices.people === "side" ? 3 : 2.5);

  const STEPS = [
    { phase: "waking", label: "ワールドを開く" },
    { phase: "syncing", label: "Mod をそろえる" },
    { phase: "launching", label: "起動する" },
  ];
  const stepIndex = $derived(sim.phase === "offline" ? 1 : STEPS.findIndex((s) => s.phase === sim.phase));

  const label = $derived.by(() => {
    switch (sim.phase) {
      case "waking": return "ワールドを開いています";
      case "syncing": return `Mod をそろえています ${Math.round(((sim.progress - 0.22) / 0.6) * 100)}%`;
      case "offline": return "つながるのを待っています";
      case "launching": return "Minecraft を起動しています";
      default: return others.length > 0 ? `${names(others)}のところへ入る` : "入る";
    }
  });

  function names(ids: string[]): string {
    const list = ids.map((id) => PEOPLE[id]?.name ?? id);
    return list.length <= 2 ? list.join("と") : `${list.slice(0, 2).join("、")}ほか${list.length - 2}人`;
  }

  // Hold-to-stop when friends are inside (preventing the mistake rather than asking "are you sure?").
  let hold = $state(0);
  let holdTimer = 0;
  function holdStart() {
    if (others.length === 0) { sim.stopWorld(); return; }
    const start = performance.now();
    const tick = () => {
      hold = Math.min(1, (performance.now() - start) / 1200);
      if (hold >= 1) { hold = 0; sim.stopWorld(); return; }
      holdTimer = requestAnimationFrame(tick);
    };
    holdTimer = requestAnimationFrame(tick);
  }
  function holdEnd() { cancelAnimationFrame(holdTimer); hold = 0; }

  const presentLine = $derived(
    g.present.includes("me")
      ? (others.length > 0 ? `${names(others)}と遊んでいます` : "あなたが遊んでいます")
      : g.present.length > 0 ? `${names(g.present)}がいます` : "今は誰もいません",
  );
  const sessionsShown = $derived(choices.space === "extreme" ? 0 : choices.space === "generous" ? 2 : 3);
</script>

<div class="window" class:breath={choices.presence === "breath"}>
  <nav class="rail" aria-label="グループ">
    <button class="item me" aria-label="自分">
      {#if choices.people === "back" || choices.people === "side"}
        <People ids={["me"]} style="back" px={1.6} />
      {:else}
        <span class="self">自分</span>
      {/if}
    </button>
    <span class="sep"></span>
    {#each sim.groups as group (group.id)}
      {@const live = group.present.length > 0}
      <button class="item" class:on={group.id === sim.selected} class:live onclick={() => sim.select(group.id)} aria-label={group.name}>
        <span class="mark"><Mark {group} mark={choices.mark} lit={live} /></span>
        {#if choices.presence !== "cockpit" || live}
          {#if choices.presence === "always" || live}
            <span class="tiny">
              <People
                ids={group.present}
                absent={choices.presence === "always" ? group.members.filter((m) => !group.present.includes(m)) : []}
                style={choices.people === "name" ? "swatch" : choices.people}
                px={choices.people === "back" ? 0.7 : 0.8}
                gap={2}
              />
            </span>
          {/if}
        {/if}
      </button>
    {/each}
    <button class="item quiet" aria-label="グループを作る"><Plus size={18} /></button>
    <button class="item quiet" aria-label="見つける"><Compass size={18} /></button>
    <span class="grow"></span>
    <button class="item quiet" aria-label="設定"><Settings size={18} /></button>
  </nav>

  <main class="main">
    <header class="head">
      <div>
        <h1>{g.name}</h1>
        <p class="meta">{g.version} ・ 自動で最新</p>
      </div>
      {#if choices.presence === "always"}
        <span class="members"><People ids={g.present} absent={g.members.filter((m) => !g.present.includes(m))} style="name" px={2} gap={10} /></span>
      {/if}
    </header>

    <section class="hero">
      <div class="scene" class:alive={g.present.length > 0}>
        <Place place={g.place} {unit} glow={placeGlow} />
        {#if choices.people === "back" || choices.people === "side"}
          <span class="crowd {choices.people}">
            <People ids={g.present} absent={absent} style={choices.people} px={personPx} gap={choices.people === "back" ? 10 : 8} />
          </span>
        {/if}
      </div>

      <div class="under">
        {#if choices.people === "swatch" || choices.people === "name"}
          <span class="here"><People ids={g.present} absent={absent} style={choices.people} px={2.4} gap={10} /></span>
        {/if}
        {#if g.present.length > 0 || choices.presence === "always"}
          <p class="present">{presentLine}</p>
        {/if}

        {#if sim.phase === "ingame"}
          <div class="ingame">
            <span class="status">ゲーム中</span>
            <button
              class="stop"
              style:--hold={hold}
              onpointerdown={holdStart}
              onpointerup={holdEnd}
              onpointerleave={holdEnd}
            >
              <span class="hold-fill" aria-hidden="true"></span>
              <span class="hold-label">{others.length > 0 ? `長押しで止める（${names(others)}が中にいます）` : "止める"}</span>
            </button>
          </div>
        {:else if sim.phase === "error"}
          <div class="problem" role="alert">
            <p class="problem-title">{g.name}を開けませんでした</p>
            <p class="problem-body">ほかのアプリがポート 25565 を使っています。ワールドには何も起きていません。別のポートで開けます。</p>
            <div class="problem-actions">
              <button class="secondary" onclick={() => sim.retryOtherPort()}>別のポートで開く</button>
              <button class="plain" onclick={() => sim.dismissError()}>閉じる</button>
            </div>
          </div>
        {:else}
          <button
            class="join progress-{choices.progress}"
            class:hot
            class:busy
            style:--p={sim.progress}
            disabled={busy}
            onclick={() => sim.startJoin()}
          >
            {#if choices.progress === "fill"}<span class="meter" aria-hidden="true"></span>{/if}
            <span class="join-label">{label}</span>
          </button>
          {#if choices.progress === "steps" && busy}
            <ol class="steps">
              {#each STEPS as step, i (step.phase)}
                <li class:done={i < stepIndex} class:now={i === stepIndex}>{step.label}</li>
              {/each}
            </ol>
          {/if}
          {#if sim.phase === "offline"}
            <p class="calm">インターネットが戻るのを待っています。戻ったら、続きから自動で再開します。</p>
          {/if}
        {/if}
      </div>
    </section>

    {#if sessionsShown > 0}
      <section class="log">
        <h2>遊んだ記録</h2>
        <ul>
          {#each g.sessions.slice(0, sessionsShown) as s (s.when)}
            <li><span class="when">{s.when}</span><span class="who">{names(s.who)}</span><span class="len">{s.length}</span></li>
          {/each}
        </ul>
      </section>
    {/if}
  </main>
</div>

<style>
  .window {
    --s: calc(var(--u) * 8px);
    width: 1100px; height: 720px; display: flex; background: var(--bg); color: var(--text-1);
    font-family: "Google Sans Flex Variable", "Noto Sans JP Variable", system-ui, sans-serif; font-size: 14px;
    overflow: hidden; transition: background var(--dur) var(--ease), color var(--dur) var(--ease);
  }
  button { font: inherit; color: inherit; }
  .rail {
    width: 84px; flex: 0 0 auto; background: var(--rail); display: flex; flex-direction: column; align-items: center;
    padding: 14px 0; gap: 6px; transition: background var(--dur) var(--ease);
  }
  .item {
    position: relative; width: 70px; min-height: 52px; display: flex; flex-direction: column; align-items: center; justify-content: center;
    gap: 4px; padding: 6px 0; border: 0; background: transparent; border-radius: 14px; cursor: pointer; color: var(--text-2);
    transition: background var(--dur) var(--ease), color var(--dur) var(--ease), transform var(--dur) var(--ease);
  }
  .item:hover { background: var(--raised); color: var(--text-1); }
  .item.on { background: var(--raised-2); color: var(--text-1); }
  .item:active { transform: scale(.97); }
  .item.quiet { min-height: 40px; }
  .mark { display: grid; place-items: center; min-height: 40px; }
  .tiny { display: flex; justify-content: center; max-width: 64px; }
  .self { font-size: 12px; font-weight: 600; }
  .sep { width: 28px; height: 1px; background: var(--line); margin: 4px 0; }
  .grow { flex: 1; }
  .breath .item.live .mark { animation: breathe 4.2s ease-in-out infinite; }
  @keyframes breathe { 0%, 100% { transform: scale(1); } 50% { transform: scale(1.06); } }

  .main { flex: 1; min-width: 0; display: flex; flex-direction: column; padding: calc(var(--s) * 4) calc(var(--s) * 6); gap: calc(var(--s) * 3); overflow: auto; }
  .head { display: flex; align-items: flex-start; justify-content: space-between; gap: 24px; }
  h1 { margin: 0; font-size: 26px; font-weight: 600; letter-spacing: -.015em; }
  .meta { margin: 4px 0 0; color: var(--text-3); font-size: 12.5px; }
  .members { padding-top: 6px; }

  .hero { flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: calc(var(--s) * 2.5); min-height: 0; }
  .scene { position: relative; display: flex; align-items: flex-end; justify-content: center; }
  .scene.alive::before {
    content: ""; position: absolute; inset: 10% 15% 0; border-radius: 50%;
    background: radial-gradient(closest-side, var(--glow), transparent); pointer-events: none;
  }
  /* People stand on the street in front of the place (nearer to the viewer), not on top of the building. */
  .crowd { position: absolute; display: flex; width: max-content; }
  .crowd.back { left: 50%; bottom: -14%; transform: translateX(-50%); }
  .crowd.side { left: 2%; bottom: 2%; }
  .scene:has(.crowd.back) { margin-bottom: 7%; }
  .under { display: flex; flex-direction: column; align-items: center; gap: calc(var(--s) * 1.25); }
  .present { margin: 0; color: var(--text-2); font-size: 13.5px; }

  .join {
    position: relative; overflow: hidden; min-width: 240px; height: 46px; padding: 0 26px; border-radius: 12px;
    border: 1px solid var(--line); background: var(--raised-2); color: var(--text-1); font-weight: 600; font-size: 15px; cursor: pointer;
    box-shadow: var(--shadow);
    transition: background var(--dur) var(--ease), color var(--dur) var(--ease), transform var(--dur) var(--ease), border-color var(--dur) var(--ease);
  }
  .join:hover:not(:disabled) { transform: translateY(-1px); }
  .join:active:not(:disabled) { transform: translateY(1px) scale(.99); }
  .join.hot { background: var(--accent); border-color: transparent; color: var(--accent-ink); }
  .join:disabled { cursor: default; }
  .join.busy { color: var(--text-1); }
  .meter { position: absolute; inset: 0; transform-origin: left; transform: scaleX(var(--p)); background: var(--text-1); opacity: .12; }
  .join-label { position: relative; font-variant-numeric: tabular-nums; }
  .steps { list-style: none; margin: 0; padding: 0; display: flex; gap: 18px; font-size: 12.5px; color: var(--text-3); }
  .steps li { transition: color var(--dur) var(--ease); }
  .steps li.done { color: var(--text-2); }
  .steps li.now { color: var(--text-1); }
  .calm { margin: 0; max-width: 46ch; text-align: center; color: var(--text-2); font-size: 13px; line-height: 1.6; }

  .ingame { display: flex; flex-direction: column; align-items: center; gap: 10px; }
  .status { font-size: 13px; color: var(--text-2); }
  .stop {
    position: relative; overflow: hidden; height: 36px; padding: 0 16px; border-radius: 10px; border: 1px solid var(--line);
    background: transparent; color: var(--text-2); cursor: pointer; font-size: 13px; user-select: none; touch-action: none;
  }
  .hold-fill { position: absolute; inset: 0; transform-origin: left; transform: scaleX(var(--hold)); background: var(--danger); opacity: .22; }
  .hold-label { position: relative; }

  .problem { width: min(460px, 100%); padding: 16px 18px; border-radius: 14px; background: var(--raised); border: 1px solid var(--line); animation: rise var(--dur) var(--ease) both; }
  .problem-title { margin: 0 0 6px; font-weight: 600; }
  .problem-body { margin: 0 0 14px; color: var(--text-2); font-size: 13px; line-height: 1.65; }
  .problem-actions { display: flex; gap: 8px; }
  .secondary { height: 34px; padding: 0 14px; border-radius: 9px; border: 1px solid var(--line); background: var(--raised-2); cursor: pointer; font-weight: 600; font-size: 13px; }
  .plain { height: 34px; padding: 0 12px; border: 0; background: none; color: var(--text-2); cursor: pointer; font-size: 13px; }
  @keyframes rise { from { opacity: 0; transform: translateY(6px); } to { opacity: 1; transform: none; } }

  .log h2 { margin: 0 0 8px; font-size: 12px; font-weight: 600; color: var(--text-3); letter-spacing: .04em; }
  .log ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 2px; }
  .log li { display: grid; grid-template-columns: 110px 1fr auto; gap: 16px; padding: 8px 0; font-size: 13px; border-top: 1px solid var(--line); }
  .when { color: var(--text-3); }
  .who { color: var(--text-2); }
  .len { color: var(--text-3); font-variant-numeric: tabular-nums; }
</style>
