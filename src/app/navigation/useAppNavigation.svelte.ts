import { untrack } from "svelte";

type Library = { view: "library"; id: string };
type Route =
    | { view: "home" | "settings" | "debug" }
    | Library
    | { view: "mods"; id: string; parent: Library | null };

export function useAppNavigation(hasProfile: (id: string) => boolean) {
    let route = $state.raw<Route>({ view: "home" });
    function home() { route = { view: "home" }; }
    function openLibrary(id: string) {
        if (hasProfile(id)) route = { view: "library", id };
    }
    function openMods(id: string) {
        if (hasProfile(id)) {
            route = { view: "mods", id, parent: route.view === "library" ? route : null };
        }
    }
    function back() {
        if (route.view === "mods" && route.parent && hasProfile(route.parent.id)) {
            route = route.parent;
        } else {
            home();
        }
    }
    // A profile can be retired by another action while its editor is open.
    $effect(() => {
        if ("id" in route && !hasProfile(route.id)) untrack(back);
    });
    return {
        get view() { return route.view; },
        get profileId() { return "id" in route ? route.id : null; },
        get showsHome() { return !("id" in route); },
        openLibrary, openMods, back,
        settings() { route = { view: "settings" }; },
        debug() { route = { view: "debug" }; },
    };
}
