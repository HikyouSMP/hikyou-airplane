import { eventScope } from "../../../lib/eventScope";
import { modLifecycleEvents } from "../model/modLifecycle";
import { modLifecycleFailure, type ModLifecycleFailure } from "../model/modLifecycleFailure";

export function watchModChanges(
    profileId: string | null,
    refresh: () => void,
    failed: (error: ModLifecycleFailure) => void,
) {
    const events = eventScope();
    // Subscribe before the first read so a change during setup cannot be lost.
    const subscriptions = modLifecycleEvents.map(name =>
        events.on<{ profileId?: string }>(name, ({ payload }) => {
            if (!profileId || !payload?.profileId || payload.profileId === profileId) refresh();
        }, error => failed(modLifecycleFailure(error, name)))
    );
    void Promise.all(subscriptions).then(() => { if (events.active) refresh(); });
    return events.dispose;
}
