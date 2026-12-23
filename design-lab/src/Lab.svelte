<script lang="ts">
  // Design Lab shell: pick one option per axis, play scenarios, leave a one-line reason, save.
  import { onMount } from "svelte";
  import { AXES, ROUND, defaultChoices, type Choices } from "./axes";
  import { SCENARIOS, Sim } from "./sim.svelte";
  import Stage from "./Stage.svelte";
  import { themeVars } from "./theme";

  const sim = new Sim();
  let choices = $state<Choices>(defaultChoices());
  let notes = $state<Record<string, string>>({});
  let overall = $state("");
  let hour = $state(new Date().getHours());
  let saveState = $state<"idle" | "saving" | "saved" | "failed">("idle");
  let history = $state<Array<Record<string, unknown>>>([]);
  let historyFailed = $state(false);

  let frame = $state<HTMLDivElement>();
  let scale = $state(1);
  onMount(() => {
    if (!frame) return;
    const ro = new ResizeObserver(([entry]) => {
      const { width, height } = entry.contentRect;
      scale = Math.min(1, width / 1100, height / 720);
    });
    ro.observe(frame);
    void loadHistory();
    return () => ro.disconnect();
  });

  async function loadHistory() {
    try {
      const res = await fetch("/__lab/picks");
      if (!res.ok) throw new Error(String(res.status));
      history = await res.json();
      historyFailed = false;
    } catch {
      historyFailed = true;
    }
  }

  function shuffle() {
    choices = Object.fromEntries(AXES.map((axis) => [axis.id, axis.options[Math.floor(Math.random() * axis.options.length)].id]));
  }

  async function save() {
    saveState = "saving";
    const trimmedNotes = Object.fromEntries(Object.entries(notes).filter(([, v]) => v.trim()).map(([k, v]) => [k, v.trim()]));
    try {
      const res = await fetch("/__lab/picks", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ round: ROUND, choices, notes: trimmedNotes, overall: overall.trim(), scenario: sim.scenario }),
      });
      if (!res.ok) throw new Error(String(res.status));
      saveState = "saved";
      notes = {};
      overall = "";
      await loadHistory();
    } catch {
      saveState = "failed";
    }
  }

  const label = (axisId: string, optionId: unknown) =>
    AXES.find((a) => a.id === axisId)?.options.find((o) => o.id === optionId)?.label ?? String(optionId);
</script>

<div class="lab">
  <aside class="controls">
    <header class="top">
      <p class="eyebrow">Hikyou Design Lab ・ 第{ROUND}回</p>
      <p class="lede">軸ごとに一つ選んで組み合わせ、場面を流して確かめます。✦ は異分野からの突飛な案です。</p>
      <button class="ghost" onclick={shuffle}>でたらめに組み合わせる</button>
    </header>

    {#each AXES as axis (axis.id)}
      {@const current = axis.options.find((o) => o.id === choices[axis.id])}
      <section class="axis">
        <h2>{axis.label}<span>{axis.question}</span></h2>
        <div class="chips" role="radiogroup" aria-label={axis.label}>
          {#each axis.options as option (option.id)}
            <button
              role="radio"
              aria-checked={choices[axis.id] === option.id}
              class="chip"
              class:wild={option.wild}
              onclick={() => (choices = { ...choices, [axis.id]: option.id })}
            >{option.wild ? "✦ " : ""}{option.label}</button>
          {/each}
        </div>
        {#if current}<p class="why"><b>{current.origin}</b> — {current.note}</p>{/if}
        {#if axis.id === "surface" && choices.surface === "daylight"}
          <label class="hour">時刻 <input type="range" min="0" max="23" bind:value={hour} /> {hour}時</label>
        {/if}
        <input class="note" placeholder="感じたこと（一言でいい）" bind:value={notes[axis.id]} maxlength="2000" />
      </section>
    {/each}

    <section class="save">
      <h2>全体<span>この組み合わせについて</span></h2>
      <textarea rows="3" placeholder="例: 場所は正しい。動きはばねだと子どもっぽい。" bind:value={overall} maxlength="4000"></textarea>
      <button class="primary" disabled={saveState === "saving"} onclick={save}>この組み合わせを記録する</button>
      {#if saveState === "saved"}<p class="ok">記録しました（design-lab/rounds/picks.jsonl）。</p>{/if}
      {#if saveState === "failed"}<p class="bad">記録できませんでした。`bun run lab` で開いているか確かめてください。</p>{/if}
    </section>

    <section class="history">
      <h2>これまでの記録</h2>
      {#if historyFailed}<p class="bad">記録を読めませんでした。</p>{/if}
      {#each history.slice(0, 8) as item, i (i)}
        <div class="past">
          <span class="when">第{item.round}回 ・ {String(item.savedAt ?? "").slice(5, 16).replace("T", " ")}</span>
          <span>{Object.entries((item.choices as Record<string, string>) ?? {}).map(([k, v]) => label(k, v)).join(" / ")}</span>
          {#if item.overall}<span class="said">「{item.overall}」</span>{/if}
        </div>
      {:else}
        {#if !historyFailed}<p class="empty">まだありません。</p>{/if}
      {/each}
    </section>
  </aside>

  <section class="viewer">
    <div class="scenarios" role="toolbar" aria-label="場面">
      {#each SCENARIOS as s (s.id)}
        <button class="scene-btn" class:on={sim.scenario === s.id} title={s.detail} onclick={() => sim.play(s.id)}>{s.label}</button>
      {/each}
      <button class="scene-btn reset" onclick={() => { sim.reset(); sim.scenario = null; }}>最初に戻す</button>
    </div>
    <div class="frame" bind:this={frame}>
      <div class="scaled" style="transform: scale({scale}); {themeVars(choices, hour)}">
        <Stage {sim} {choices} />
      </div>
    </div>
    <p class="hint">画面の「入る」「止める」も実際に押せます。仲間がいるときの「止める」は長押しです。</p>
  </section>
</div>

<style>
  :global(html, body) { margin: 0; height: 100%; background: #111213; color: #d8dadc; font-family: "Google Sans Flex Variable", "Noto Sans JP Variable", system-ui, sans-serif; }
  :global(#lab) { height: 100%; }
  button, input, textarea { font: inherit; }
  .lab { display: grid; grid-template-columns: 360px 1fr; height: 100%; }
  .controls { overflow: auto; padding: 20px 20px 40px; border-right: 1px solid #222426; display: flex; flex-direction: column; gap: 22px; }
  .eyebrow { margin: 0; font-size: 12px; color: #8b8f93; letter-spacing: .04em; }
  .lede { margin: 6px 0 10px; font-size: 12.5px; color: #a3a7ab; line-height: 1.6; }
  .axis, .save, .history { display: flex; flex-direction: column; gap: 8px; }
  h2 { margin: 0; font-size: 13px; font-weight: 600; color: #e8eaec; display: flex; flex-direction: column; gap: 2px; }
  h2 span { font-weight: 400; font-size: 11.5px; color: #7d8186; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .chip { padding: 5px 10px; border-radius: 999px; border: 1px solid #2c2f32; background: #17181a; color: #b9bdc1; font-size: 12.5px; cursor: pointer; }
  .chip:hover { border-color: #3a3e42; color: #e8eaec; }
  .chip[aria-checked="true"] { background: #e8eaec; border-color: #e8eaec; color: #111213; }
  .chip.wild { border-style: dashed; }
  .why { margin: 0; font-size: 11.5px; color: #8b8f93; line-height: 1.55; }
  .why b { color: #b9bdc1; font-weight: 500; }
  .note, textarea { width: 100%; box-sizing: border-box; padding: 7px 10px; border-radius: 8px; border: 1px solid #25282b; background: #151618; color: #e8eaec; font-size: 12.5px; resize: vertical; }
  .note:focus, textarea:focus { outline: 1px solid #5a5f64; }
  .hour { font-size: 12px; color: #a3a7ab; display: flex; align-items: center; gap: 8px; }
  .ghost { align-self: flex-start; padding: 6px 10px; border-radius: 8px; border: 1px dashed #3a3e42; background: none; color: #b9bdc1; font-size: 12.5px; cursor: pointer; }
  .primary { height: 36px; border-radius: 9px; border: 0; background: #e8eaec; color: #111213; font-weight: 600; cursor: pointer; }
  .primary:disabled { opacity: .5; }
  .ok { margin: 0; font-size: 12px; color: #8fd0ad; }
  .bad { margin: 0; font-size: 12px; color: #e59a8a; }
  .past { display: flex; flex-direction: column; gap: 2px; padding: 8px 0; border-top: 1px solid #222426; font-size: 12px; color: #b9bdc1; }
  .when { color: #7d8186; font-size: 11px; }
  .said { color: #e8eaec; }
  .empty { margin: 0; font-size: 12px; color: #7d8186; }

  .viewer { display: flex; flex-direction: column; min-width: 0; padding: 16px 20px; gap: 12px; }
  .scenarios { display: flex; flex-wrap: wrap; gap: 6px; }
  .scene-btn { padding: 6px 12px; border-radius: 8px; border: 1px solid #2c2f32; background: #17181a; color: #b9bdc1; font-size: 12.5px; cursor: pointer; }
  .scene-btn.on { background: #26292c; color: #fff; border-color: #44484c; }
  .scene-btn.reset { margin-left: auto; }
  .frame { flex: 1; min-height: 0; position: relative; }
  .scaled { position: absolute; left: 50%; top: 0; transform-origin: top center; translate: -50% 0; border-radius: 10px; overflow: hidden; box-shadow: 0 20px 60px rgba(0,0,0,.45); }
  .hint { margin: 0; font-size: 12px; color: #7d8186; }
</style>
