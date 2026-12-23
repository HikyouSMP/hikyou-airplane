import { createSetter } from '../../../lib/state';
import type { DownloadProgress, GamePhase } from "../../../types";
export function useLaunchState() {
    let profileRunStates = $state<Record<string, {
        phase: GamePhase;
        dlProgress: DownloadProgress | null;
    }>>({});
    const setProfileRunStates = createSetter(() => profileRunStates, value => { profileRunStates = value; });
    let gameError = $state<string | undefined>();
    const setGameError = createSetter(() => gameError, value => { gameError = value; });
    return {
        get profileRunStates() {
            return profileRunStates;
        },
        setProfileRunStates,
        get gameError() {
            return gameError;
        },
        setGameError,
    };
}
