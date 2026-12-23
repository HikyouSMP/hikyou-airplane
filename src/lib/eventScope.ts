import { listen, type EventCallback, type UnlistenFn } from "@tauri-apps/api/event";

// Tauri can finish registering after the owning screen has already unmounted.
export function eventScope() {
    const stops = new Set<UnlistenFn>();
    let active = true;
    async function on<T>(name: string, handler: EventCallback<T>, failed: (error: unknown) => void = console.error) {
        try {
            const stop = await listen<T>(name, event => {
                if (active) return handler(event);
            });
            if (active) stops.add(stop);
            else stop();
        } catch (error) {
            if (active) failed(error);
        }
    }
    function dispose() {
        active = false;
        for (const stop of stops) stop();
        stops.clear();
    }
    return { on, dispose, get active() { return active; } };
}
