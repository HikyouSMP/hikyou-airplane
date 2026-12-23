import { mount, type Component } from "svelte";
import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import i18n from "./i18n";
import "./index.css";
import WindowRoot from "./WindowRoot.svelte";
import DesktopRequired from "./components/DesktopRequired.svelte";

const applications: Record<string, () => Promise<{ default: Component }>> = {
  main: () => import("./App.svelte"),
  "game-log": () => import("./features/logs/GameLogWindowApp.svelte"),
};
const target = document.getElementById("root");
async function showWindow(target: HTMLElement) {
  if (!isTauri()) {
    mount(DesktopRequired, { target });
  } else {
    const load = applications[getCurrentWindow().label];
    if (!load) throw new Error("unknown_window");
    const { default: component } = await load();
    mount(WindowRoot, { target, props: { component } });
  }
  document.getElementById("boot")?.remove();
}

if (target) {
  void showWindow(target).catch((error: unknown) => {
    console.error("Failed to load the application window", error);
    document.getElementById("boot-status")?.setAttribute("hidden", "");
    const detail = document.getElementById("boot-detail");
    if (detail) {
      detail.setAttribute("role", "alert");
      detail.textContent = `${i18n.t("common.load_failed")} (startup.interface)`;
    }
    const retry = document.getElementById("boot-retry");
    if (retry) retry.textContent = i18n.t("common.retry");
    document.getElementById("boot")?.setAttribute("data-failed", "");
  });
}
