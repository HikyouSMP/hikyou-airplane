<script lang="ts">
import { useAppNavigation } from "./app/navigation/useAppNavigation.svelte";
import { createSetter, type Ref } from './lib/state';
import { css } from './lib/dom';
import { useVersionManifest } from "./app/useVersionManifest.svelte";
import LoginModal from "./features/account/LoginModal.svelte";
import ErrorBoundary from "./components/ErrorBoundary.svelte";
import ProfileLibraryView from "./features/profiles/library/ProfileLibraryView.svelte";
import DebugView from "./features/management/DebugView.svelte";
import SettingsView from "./features/management/SettingsView.svelte";
import AccountPanel from "./features/account/AccountPanel.svelte";
import StartupScreen from "./components/StartupScreen.svelte";
import ProfileConfigHost from "./features/profiles/ProfileConfigHost.svelte";
import AdvancedModeDialog from "./features/management/AdvancedModeDialog.svelte";
import DeleteProfileDialog from "./features/profiles/DeleteProfileDialog.svelte";
import LogoutConfirmDialog from "./features/account/LogoutConfirmDialog.svelte";
import GroupsShell from "./features/multiplayer/GroupsShell.svelte";
import LaunchReview from "./features/mods/LaunchReview.svelte";
import TemplateCreationDialog from './features/mods/TemplateCreationDialog.svelte';
import type { LoginState, DebugInfo, StoredAuth, Profile } from "./types";
import { createTranslation } from "./lib/i18n.svelte";
import { LATEST_RELEASE_PLUS_ID, SNAPSHOT_PLUS_ID, withSmartProfileDisplay, } from "./features/profiles/latestReleasePlus";
import { useAuth } from "./features/account/state/useAuth.svelte";
import { useLaunchState } from "./features/launch/state/useLaunchState.svelte";
import { useProfiles } from "./features/profiles/state/useProfiles.svelte";
import { useSettings as useLauncherSettings } from "./features/management/state/useSettings.svelte";
import { useGameEvents } from "./features/launch/state/useGameEvents.svelte";
import { useDiagnostics } from "./features/management/state/useDiagnostics.svelte";
import { useAppBootstrap } from "./app/useAppBootstrap.svelte";
import { useAccountActions } from "./features/account/state/useAccountActions.svelte";
import { useProfileActions } from "./features/profiles/state/useProfileActions.svelte";
import { useSettingsInputBlur } from "./features/management/state/useSettingsInputBlur.svelte";
import { useProfileDeletion } from "./features/profiles/state/useProfileDeletion.svelte";
import { useEscapeHandling } from "./app/navigation/useEscapeHandling.svelte";
const { t } = createTranslation();
const navigation = useAppNavigation(id => profileStore.profiles.some(profile => profile.id === id));
const activeView = $derived(navigation.view);
useSettingsInputBlur(() => activeView === "settings");
let showAccounts = $state(false);
const setShowAccounts = createSetter(() => showAccounts, value => { showAccounts = value; });
// 上級者モード（バージョンを7回連打で解除）
let showAdvConfirm = $state(false);
const setShowAdvConfirm = createSetter(() => showAdvConfirm, value => { showAdvConfirm = value; });
let loginModalOpen = $state(false);
const setLoginModalOpen = createSetter(() => loginModalOpen, value => { loginModalOpen = value; });
let loginState = $state<LoginState>("idle");
const setLoginState = createSetter(() => loginState, value => { loginState = value; });
let errorMessage = $state<string | undefined>();
const setErrorMessage = createSetter(() => errorMessage, value => { errorMessage = value; });
function closeLogin() {
    void accountActions.cancelLogin().catch(console.error);
    setLoginModalOpen(false);
    setLoginState("idle");
    setErrorMessage(undefined);
}
const launcherSettings = useLauncherSettings();
const auth = useAuth(launcherSettings.updateSettings);
const versions = useVersionManifest();
const manifest = $derived(versions.manifest);
const profileStore = useProfiles();
let activeProfileId = $state<string | null>(null);
const setActiveProfileId = createSetter(() => activeProfileId, value => { activeProfileId = value; });
const launchingProfileIdRef = { current: null } as Ref<string | null>;
const launchStartedAtRef = { current: new Map() } as Ref<Map<string, number>>;
let logoutConfirm = $state(false);
const setLogoutConfirm = createSetter(() => logoutConfirm, value => { logoutConfirm = value; });
let logoutTarget = $state<StoredAuth | null>(null);
const setLogoutTarget = createSetter(() => logoutTarget, value => { logoutTarget = value; });
let debugInfo = $state<DebugInfo | null>(null);
const setDebugInfo = createSetter(() => debugInfo, value => { debugInfo = value; });
const launchState = useLaunchState();
useGameEvents({
    get activeProfileId() {
        return activeProfileId;
    },
    get launchingProfileIdRef() {
        return launchingProfileIdRef;
    },
    get launchStartedAtRef() {
        return launchStartedAtRef;
    },
    get setProfileRunStates() {
        return launchState.setProfileRunStates;
    },
    setDebugInfo,
    setGameError: launchState.setGameError,
});
useDiagnostics(() => activeView === "debug", () => launcherSettings.settings, setDebugInfo);
useAppBootstrap({
    applyLoadedSettings: launcherSettings.applyLoadedSettings,
    markSettingsLoaded: launcherSettings.markSettingsLoaded,
    loadSavedAuth: auth.loadSavedAuth,
    refreshProfiles: profileStore.refreshProfiles,
});
const accountActions = useAccountActions({
    get savedAuth() {
        return auth.savedAuth;
    },
    get setSavedAuth() {
        return auth.setSavedAuth;
    },
    get settingsRef() {
        return launcherSettings.settingsRef;
    },
    get updateSettings() {
        return launcherSettings.updateSettings;
    },
    setLoginModalOpen,
    setLoginState,
    setErrorMessage,
    get loginWindowTitle() {
        return t("auth.login_window_title");
    }
});
const profileActions = useProfileActions({
    onSetupRequired: navigation.openMods,
    get savedAuth() {
        return auth.savedAuth;
    },
    get handleWebviewLogin() {
        return accountActions.handleWebviewLogin;
    },
    get setProfiles() {
        return profileStore.setProfiles;
    },
    setActiveProfileId,
    get settings() {
        return launcherSettings.settings;
    },
    get profileRunStates() {
        return launchState.profileRunStates;
    },
    get setProfileRunStates() {
        return launchState.setProfileRunStates;
    },
    get setGameError() {
        return launchState.setGameError;
    },
    get launchingProfileIdRef() {
        return launchingProfileIdRef;
    },
    get launchStartedAtRef() {
        return launchStartedAtRef;
    },
});
const visibleProfiles = $derived.by(() => {
    return profileStore.profiles.filter((profile) => {
        if (profile.id === LATEST_RELEASE_PLUS_ID) {
            return launcherSettings.settings.game.latestReleasePlus !== false;
        }
        if (profile.id === SNAPSHOT_PLUS_ID) {
            return launcherSettings.settings.game.snapshotPlus === true;
        }
        return true;
    })
        .map((profile) => withSmartProfileDisplay(profile, manifest));
});
const getProfilePhase = (pid: string) => launchState.profileRunStates[pid]?.phase ?? "idle";
const isProfileBusy = (pid: string) => {
    const ph = getProfilePhase(pid);
    return ph === "downloading" || ph === "launching" || ph === "running";
};
const isDebugView: boolean = $derived(activeView === "debug");
const isSettingsView: boolean = $derived(activeView === "settings");
const profileDeletion = useProfileDeletion({
    get profiles() {
        return profileStore.profiles;
    },
    get setProfiles() {
        return profileStore.setProfiles;
    },
    get activeProfileId() {
        return activeProfileId;
    },
    setActiveProfileId,
    get isProfileBusy() {
        return isProfileBusy;
    },
    get profileRunStates() {
        return launchState.profileRunStates;
    }
});
useEscapeHandling({
    onBack: navigation.back,
    get activeView() {
        return activeView;
    },
    get showAccounts() {
        return showAccounts;
    },
    setShowAccounts,
    get logoutConfirm() {
        return logoutConfirm;
    },
    setLogoutConfirm,
    get deleteConfirmId() {
        return profileDeletion.deleteConfirmId;
    },
    get setDeleteConfirmId() {
        return profileDeletion.setDeleteConfirmId;
    },
    get loginOpen() { return loginModalOpen; },
    closeLogin,
    get onDeleteConfirmEnter() {
        return profileDeletion.handleDeleteProfileConfirm;
    },
    get isDeleteTargetBusy() {
        return profileDeletion.deleteConfirmId ? isProfileBusy(profileDeletion.deleteConfirmId) : false;
    }
});
const appContentReady = $derived(launcherSettings.settingsLoaded && auth.authLoaded);
</script>

<ErrorBoundary
>
{#if profileActions.reviewProfile}
<LaunchReview profile={profileActions.reviewProfile} close={profileActions.closeReview} resume={profileActions.resumeReview}/>
{/if}
{#if profileActions.creationReview}
<TemplateCreationDialog review={profileActions.creationReview} answer={profileActions.answerCreation}/>
{/if}


<div
role="presentation"
oncontextmenu={(e) => e.preventDefault()}
class="app-main-shell overflow-hidden relative flex flex-col select-text text-t1 text-sm leading-normal font-normal"
style={css({
    // v2: an ordinary, opaque window (no overlay effects).
    background: "#0f1211",
    fontFamily: "'Google Sans Flex Variable','Noto Sans JP Variable','Hiragino Sans','Yu Gothic UI',system-ui,sans-serif",
})}>


<div
data-tauri-drag-region
role="presentation"
oncontextmenu={(e) => e.preventDefault()}
class="absolute top-0 left-0 right-0 h-1.5 z-9998"></div>
{#if !appContentReady}
  <StartupScreen settingsLoaded={launcherSettings.settingsLoaded} />
{/if}
{#if appContentReady && auth.savedAuth && debugInfo?.storageDiagnostics?.sessionOnly}
<div role="status" class="px-4 py-2 text-sm text-t2">{t("common.session_only")}</div>
{/if}
{#if auth.loadFailed}
<div role="alert" class="p-3 text-danger text-sm" data-selectable>
    {t("common.account_read_failed")}
    <button class="modal-btn" onclick={() => auth.loadSavedAuth()}>{t("common.retry")}</button>
</div>
{/if}
{#if launcherSettings.error}
<div role="alert" class="p-3 text-danger text-sm" data-selectable>
    <strong>{t("common.settings_persistence_failed")}</strong>
    <p>{launcherSettings.error}</p>
    {#if launcherSettings.settingsLoadedRef.current}
    <button class="modal-btn" onclick={() => launcherSettings.retrySave()}>{t("common.retry")}</button>
    {:else}
    <button class="modal-btn" onclick={() => location.reload()}>{t("common.retry")}</button>
    {/if}
</div>
{/if}
{#if appContentReady && showAdvConfirm}
<AdvancedModeDialog
onCancel={() => setShowAdvConfirm(false)}
onEnable={() => {
    setShowAdvConfirm(false);
    launcherSettings.updateSettings((prev) => {
        const next = {
            ...prev,
            advanced: { ...prev.advanced, enabled: true },
        };
        return next;
    });
}} />
{/if}
{#if appContentReady && profileDeletion.deleteConfirmId}
<DeleteProfileDialog
profileName={profileDeletion.deleteProfileName ?? t("profile.delete_fallback_name")}
busy={profileDeletion.pending || isProfileBusy(profileDeletion.deleteConfirmId)}
retired={profileDeletion.retired}
error={profileDeletion.error}
onRestore={profileDeletion.handleRestore}
onCancel={() => profileDeletion.setDeleteConfirmId(null)}
onConfirm={profileDeletion.handleDeleteProfileConfirm} />
{/if}
{#if appContentReady && showAccounts}
<AccountPanel
authPending={loginState === "waiting"}
accounts={launcherSettings.settings.accounts}
savedAuth={auth.savedAuth}
activeAccountUuid={launcherSettings.settings.activeAccountUuid}
onClose={() => {
    setShowAccounts(false);
    setLogoutConfirm(false);
    setLogoutTarget(null);
}}
onSwitchAccount={accountActions.handleSwitchAccount}
onAddAccount={accountActions.handleWebviewLogin}
onLogoutRequest={(account) => {
    setLogoutTarget(account);
    setLogoutConfirm(true);
}} />
{/if}
{#if appContentReady && isDebugView}
<DebugView
debugInfo={debugInfo}
settings={launcherSettings.settings}
savedAuth={auth.savedAuth}
profiles={profileStore.profiles}
profileRunStates={launchState.profileRunStates}
onBack={navigation.back} />
{/if}
{#if appContentReady && isSettingsView}
<SettingsView
settings={launcherSettings.settings}
updateSettings={launcherSettings.updateSettings}
manifestLoading={versions.loading}
onBack={navigation.back}
onRefreshManifest={versions.refresh}
/>
{/if}
{#if appContentReady && navigation.profileId}
{const profile = $derived(profileStore.profiles.find(item => item.id === navigation.profileId))}
{#if profile}
{#key profile.id}
{#if activeView === "mods"}
<div class="flex flex-col flex-1 min-h-0 overflow-hidden" data-view-route="mod-list">
    <ProfileLibraryView {profile} initialSurface="mods" onBack={navigation.back} />
</div>
{:else}
<ProfileLibraryView {profile} onBack={navigation.back} />
{/if}
{/key}
{/if}
{/if}
{#if appContentReady}
<div class="groups-host" style="flex:1;min-height:0;flex-direction:column" style:display={navigation.showsHome ? "flex" : "none"}>
{#snippet profilePanel(item:Profile,close:()=>void)}
  <ProfileConfigHost inline profile={item} onManage={() => navigation.openLibrary(item.id)} globalDefaults={{memoryMb:launcherSettings.settings.game.memoryMb,
    windowW:launcherSettings.settings.game.windowW??854,windowH:launcherSettings.settings.game.windowH??480}}
    onClose={close} onSave={profileActions.handleUpdateProfileFull} onDelete={profileDeletion.handleDeleteProfile}
    onPlay={async()=>{close();await profileActions.handleLaunchGame(item)}}/>
{/snippet}
<GroupsShell
advancedEnabled={Boolean(launcherSettings.settings.advanced?.enabled)}
onRequestAdvanced={() => {
    if (!launcherSettings.settings.advanced?.enabled) setShowAdvConfirm(true);
}}
profilePanel={profilePanel}
accountOpen={showAccounts}
onAccount={() => setShowAccounts(true)}
me={auth.savedAuth?.username ? { name: auth.savedAuth.username, uuid: auth.savedAuth.uuid ?? null } : null}
profiles={visibleProfiles}
runStates={launchState.profileRunStates}
releases={(manifest?.versions ?? []).filter((v) => v.type === "release").slice(0, 40).map((v) => v.id)}
gameError={launchState.gameError}
onClearGameError={() => launchState.setGameError(undefined)}
debugVisible={Boolean(launcherSettings.settings.advanced?.enabled && launcherSettings.settings.advanced?.debugVisible)}
onLogin={() => accountActions.handleWebviewLogin()}
onCreateProfile={profileActions.handleCreateProfile}
onLaunch={(profile, quickPlay,retryJoin,hostedId) => profileActions.handleLaunchGame(profile, quickPlay ? { quickPlay,retryJoin,hostedId } : undefined)}
onStop={(profileId) => profileActions.handleStopGame(profileId)}
onOpenSettings={navigation.settings}
onOpenDebug={navigation.debug} />
</div>
{/if}



</div>
<LoginModal
isOpen={loginModalOpen}
state={loginState}
errorMessage={errorMessage}
onRetry={accountActions.handleWebviewLogin}
onClose={closeLogin} />

{#if logoutConfirm}
<LogoutConfirmDialog
username={logoutTarget?.username ?? auth.savedAuth?.username}
onCancel={() => {
    setLogoutConfirm(false);
    setLogoutTarget(null);
}}
onConfirm={() => {
    if (logoutTarget)
        accountActions.handleLogoutAccount(logoutTarget);
    else
        accountActions.handleLogout();
    setLogoutConfirm(false);
    setLogoutTarget(null);
}} />
{/if}
</ErrorBoundary>
