import type { Setter } from "../../lib/state";
import type { ActiveView } from "../../types";

type Args = {
    activeView: ActiveView;
    onBack: () => void;
    showAccounts: boolean;
    setShowAccounts: Setter<boolean>;
    logoutConfirm: boolean;
    setLogoutConfirm: Setter<boolean>;
    deleteConfirmId: string | null;
    setDeleteConfirmId: Setter<string | null>;
    loginOpen: boolean;
    closeLogin: () => void;
    onDeleteConfirmEnter: () => Promise<void>;
    isDeleteTargetBusy: boolean;
};

export function useEscapeHandling(params: Args) {
    // Read the live getters on keydown instead of re-registering on every state change.
    function handler(event: KeyboardEvent) {
        if (event.defaultPrevented || event.isComposing) return;
        if (event.key === "Enter" && params.deleteConfirmId) {
            event.preventDefault();
            if (!params.isDeleteTargetBusy && !event.repeat) void params.onDeleteConfirmEnter();
            return;
        }
        if (event.key !== "Escape") return;
        if (params.loginOpen) params.closeLogin();
        else if (params.logoutConfirm) params.setLogoutConfirm(false);
        else if (params.deleteConfirmId) params.setDeleteConfirmId(null);
        else if (params.showAccounts) params.setShowAccounts(false);
        else if (params.activeView !== "home") params.onBack();
        else return;
        event.preventDefault();
    }
    $effect(() => {
        window.addEventListener("keydown", handler);
        return () => window.removeEventListener("keydown", handler);
    });
}
