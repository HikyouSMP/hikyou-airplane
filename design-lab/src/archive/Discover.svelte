<script lang="ts">
  // Discover: the future place to find public servers and events. This is the frame only;
  // no listings exist yet, and nothing here pretends otherwise.
  import { Compass, Search } from "../../../src/icons";
  import { createTranslation } from "../../../src/lib/i18n.svelte";
  const { t } = createTranslation();
  const categories = ["survival", "minigames", "building", "modded", "events"] as const;
</script>

<section class="page">
  <header class="head">
    <h1>{t("groups.discover")}</h1>
    <p class="lede">{t("groups.discover_lede")}</p>
  </header>

  <div class="search" aria-disabled="true">
    <Search size={16} />
    <input disabled placeholder={t("groups.discover_search")} aria-label={t("groups.discover_search")} />
  </div>

  <div class="chips" role="list">
    {#each categories as key (key)}<span class="chip" role="listitem">{t(`groups.discover_${key}`)}</span>{/each}
  </div>

  <div class="empty">
    <span class="mark" aria-hidden="true"><Compass size={22} /></span>
    <p class="empty-title">{t("groups.discover_empty_title")}</p>
    <p class="empty-body">{t("groups.discover_empty_body")}</p>
  </div>
</section>

<style>
  .page { padding: 40px 48px 56px; display: flex; flex-direction: column; gap: 20px; max-width: 880px; }
  .head { display: flex; flex-direction: column; gap: 6px; }
  h1 { margin: 0; font-size: 24px; font-weight: 600; letter-spacing: -0.01em; color: var(--text-1); }
  .lede { margin: 0; font-size: 14px; color: var(--text-2); max-width: 58ch; line-height: 1.6; }
  .search { display: flex; align-items: center; gap: 10px; height: 44px; padding: 0 14px; border-radius: 10px; background: var(--ink-2); color: var(--text-3); }
  .search input { flex: 1; min-width: 0; background: none; border: 0; color: var(--text-1); font: inherit; font-size: 14px; }
  .search input::placeholder { color: var(--text-3); }
  .chips { display: flex; flex-wrap: wrap; gap: 8px; }
  .chip { height: 30px; padding: 0 12px; display: inline-flex; align-items: center; border-radius: 999px; background: var(--ink-2); color: var(--text-3); font-size: 12.5px; }
  .empty { margin-top: 24px; padding: 48px 24px; display: flex; flex-direction: column; align-items: center; gap: 8px; text-align: center; border-radius: 14px; background: linear-gradient(180deg, var(--ink-2), transparent); }
  .mark { width: 44px; height: 44px; display: grid; place-items: center; border-radius: 12px; background: var(--ink-3); color: var(--text-2); }
  .empty-title { margin: 8px 0 0; font-size: 15px; font-weight: 600; color: var(--text-1); }
  .empty-body { margin: 0; font-size: 13px; color: var(--text-2); max-width: 46ch; line-height: 1.6; }
</style>
