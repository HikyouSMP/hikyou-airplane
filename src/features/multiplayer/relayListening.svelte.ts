import { invoke } from "@tauri-apps/api/core";

// Listening outlives the view that started it, so its state does too.
const state = $state({ world: "", stopping: false, failedWorld: "", error: "" });
const quiet = ["relay_session_ended", "relay_declined"];

export const relayListening = {
  get world() { return state.world; },
  get stopping() { return state.stopping; },
  failure(id: string) { return state.failedWorld === id ? state.error : ""; },

  async listen(id: string) {
    if (state.world) return;
    Object.assign(state, { world: id, stopping: false, failedWorld: "", error: "" });
    try {
      await invoke("listen_for_relay_guest", { serverId: id });
    } catch (error) {
      if (!quiet.includes(String(error))) Object.assign(state, { failedWorld: id, error: String(error) });
    } finally {
      Object.assign(state, { world: "", stopping: false });
    }
  },

  async stop() {
    if (!state.world || state.stopping) return;
    const id = state.world;
    state.stopping = true;
    try {
      await invoke("stop_relay_listening", { serverId: id });
    } catch (error) {
      Object.assign(state, { stopping: false, failedWorld: id, error: String(error) });
    }
  },
};
