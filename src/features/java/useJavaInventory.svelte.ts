import { untrack } from "svelte";
import { cachedInventory, inventoryFor, rememberInventory } from "./javaInventoryCache";
import type { JavaInventory } from "./javaRuntimes";

// Poll the local inventory, not the upstream update service.
export function useJavaInventory(memory: () => number, paused = () => false) {
  let inventory = $state.raw(untrack(() => cachedInventory(memory())));
  let error = $state("");

  $effect(() => {
    const mb = memory();
    if (paused()) return;
    inventory = cachedInventory(mb);
    error = "";
    let active = true;
    let timer: ReturnType<typeof setTimeout>;
    async function refresh() {
      try {
        const value = await inventoryFor(mb);
        if (!active || paused()) return;
        inventory = value;
        error = "";
      } catch (reason) {
        if (active && !paused()) error = String(reason);
      } finally {
        if (active) timer = setTimeout(refresh, 10_000);
      }
    }
    void refresh();
    return () => {
      active = false;
      clearTimeout(timer);
    };
  });

  return {
    get inventory() { return inventory; },
    get error() { return error; },
    publish(value: JavaInventory) {
      rememberInventory(memory(), value);
      inventory = value;
      error = "";
    },
  };
}
