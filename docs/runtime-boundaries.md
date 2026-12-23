# Runtime Boundaries

## Mod Revisions

Creation-only defaults belong to `core/mods/policy/template`; ordinary profile creation
captures them in a recoverable `core/profiles/profile_creation` goal. Launch never reads
that template. Plus Play uses independent saved intents after explicit one-time
review in `mods/runtime/plus_setup`. Snapshot+'s freshness-first omissions use a
separate, revision-bound `snapshot_policy` authorization, not a fabricated user
answer. Saved worlds withhold automatic omission permission; no world backup is
claimed. See [selection boundaries](mod-selection-boundaries.md).

Group entry is a separate orchestration step before an ordinary launch.
The local world binding records the template revision, not the resulting
client version in the server version field. Untracked or changed bindings
require a new profile through the normal template preview and review path.
Creation and rebinding check the revision again; a failed review or stale
selection cannot authorize launch of the old profile. Previous profiles
remain on disk. Remote invitations retain the specified Minecraft version.
Local ViaVersion installations may select a newer release; the presence of
the plugin does not prove support for a particular protocol.

An ordinary profile's initial preparation precedes its editable-folder launch
lease. The exact unspawned, uncancelled `LaunchGuard` is the capability allowing
that preparation despite a launch reservation; background maintenance and another
attempt cannot borrow it. The caller then acquires the edit lease before reading
the completed configuration. Warm Fabric launches continue to reuse immutable
generations without provider resolution.

`src-tauri/crates/mod-policy` is an isolated, side-effect-free Rust contract library
for selection policy and target-scoped answers. The application uses it through
`mods/runtime/selection` and `mods/runtime/decisions`; it does not own files or call
providers. Workspace CI/release checks cover both the contracts and the application.
See the [lifecycle design](mod-lifecycle-design.md) for the integration scope and
remaining planner/retention work.

`mods/runtime/selection` projects one versioned snapshot and accepts identity-based
choice changes. The existing atomic Intent is the single durable choice authority,
including a monotonic action sequence and explicit inclusion/exclusion/inheritance
provenance. Legacy exclusions retain unknown origin and are never auto-cleared.
`mods/runtime/alternatives` bounds feasibility trials after a proven full-graph
conflict. `mods/runtime/decisions` owns durable proposals, answers and per-revision
permission locators. Reduced revisions carry a hashed decision-required marker;
missing, withdrawn or corrupt permission blocks launch and pre-spawn rechecks.
Consent never bypasses graph validation and does not authorize world changes.

`core/mod_intent` owns desired roots, exclusions and resolved-intent records.
`core/mods/repository` owns content-addressed artifacts, immutable revision records,
prepared generations, and atomic published heads. `core/mods/runtime` coordinates
working copies, local validation, background update discovery, edit/use leases,
and recoverable checkout. Provider resolution never runs on the warm Latest+
launch path. See [Mod objects and revisions](mod-objects.md) for the contracts and limits.

`core/mod_solver` plans a whole requested graph without writing partial solutions.
`mods::local_graph` selects compatible nested Fabric candidates for both planning
and final validation; `mod_metadata` owns bounded Fabric JSON compatibility.
`mods::loader_bundle` reads verified loader-owned candidates, not user Mod intent.
`mods/runtime/preparation` owns bounded Minecraft/loader candidate selection;
`mods/runtime/requests` owns durable user changes, and `mods/runtime/record` handles
validated imports. UI snapshots remain derived from these backend records.
`core/execution/native_cache` owns reusable native generations; `core/mods/health` records
observed process outcomes without claiming game compatibility.

## Ownership

- `src/main.ts` loads the Svelte UI for the current window. Auxiliary windows do not load the main application workflow.
- `src-tauri/app_commands.rs` declares command registration and window access in one place. Main-window commands are not automatically available to log or sign-in windows.
- `core/running_processes.rs` owns active launch state and cancellation. `core/game_process.rs` owns the child process, output forwarding, termination, and exit notification.
- `auth/windows_wam.rs` uses Microsoft's Rust bindings to the Windows WAM API. Native requests start on the Rust UI thread with the main HWND; asynchronous completion and Xbox/Minecraft exchange do not block that thread. No .NET, MSAL DLL or authentication helper executable is distributed.
- Interactive sign-in first opens the Windows account picker (`AccountsSettingsPane`), then requests a token from the selected provider without forcing new-account entry. Windows owns the account list; Hikyou does not enumerate or persist it. Picker handlers are removed on completion, cancellation or a dropped future.
- `auth/session.rs` owns the active authentication operation. Cancellation, logout, account switch and credential commits are ordered in the backend. Late or canceled results cannot commit. The frontend receives public account snapshots, never Microsoft/Xbox/Minecraft tokens.
- Account-bound silent acquisition uses an opaque Windows account reference in the existing encrypted credential record. Old hash-only records require one interactive sign-in when refresh is needed. Logout removes Hikyou's credential, not the Windows account. Refresh failures preserve the record so transient network failures do not delete a login.
- An Xbox HTTP 401 rejects the Microsoft token: invalidate that WAM result and retry once for the same account. Other errors do not clear the cache or start an automatic interactive login.

## Credential Persistence

Persistence is opt-in by backend capability, not by platform name. The current
Windows implementation checks hardware backing, current-user scope, disabled
key export and a DPAPI round trip. New writes protect the entire TPM envelope
with user-scoped DPAPI (`HDT3` around `HTPM`), inside the context-bound `HSA2`
record. This adds an independent OS barrier to the RSA-wrapped AES-256-GCM
key. It does not replace TPM RSA with ML-KEM, or protect a compromised live
user session. The new encrypted bytes must decrypt correctly before atomic
replacement. A failed write does not retry using a weaker format.

The authorized Windows reader still accepts legacy TPM envelopes; they do
not acquire the extra layer until a successful rewrite. No bulk re-encryption
or deletion occurs. Keep old formats in mind for rollback and backups.

Without an eligible provider, including current Linux and macOS builds,
account selection, refresh and logout use process-local records only. The app
does not auto-restore, migrate or remove existing disk credentials in this
mode. Settings reads project the session roster; saving unrelated settings
preserves the prior disk roster. Reauthentication is required on restart.
This does not revoke old tokens, disable OS-managed SSO, protect process
memory from same-user malware or guarantee that the OS never pages it out.
Restoring persistence on these platforms requires a reviewed OS-keystore
backend, a versioned reader and migration/recovery tests.

## Application Identity

Airplane uses `io.github.hikyousmp.hikyou-airplane` and a separate WiX family.
The source repository remains `https://github.com/HikyouSMP/hikyou-launcher`.
The OAuth registration is independent. WebView storage and OS credential keys
start fresh. Airplane uses the accounts subdirectory under the OS config root's
`hikyou/hikyou-airplane`; old encrypted records are not imported or deleted.

Only the standalone migration script moves the legacy data directory and its
legacy subdirectories. Run it before first launch. It renames the whole directory, including any dormant
credential files on platforms with shared config and data roots. The app uses
`hikyou/hikyou-airplane` under the OS data root, with no automatic migration.
Existing custom absolute paths outside the managed layout may need adjustment.

Group bindings identify a previously used client, not a required copy source.
Client creation reconciles the managed client directory from the current template
and compatible saved generations. An absent generation allows fresh creation;
unreadable or inconsistent generation metadata blocks it. Never substitute an
ordinary profile or a server directory for missing managed data.

Reference: [Tauri identifier and WiX configuration](https://v2.tauri.app/reference/config/).

## Failure And Recovery

`startup::Gate` publishes one startup result. Application commands are rejected
until required resources are ready. A setup failure produces a privacy-filtered
native dialog and an issue-report destination before exit; framework failures
before a window/event loop exists still return through the process error path.

Mod maintenance distinguishes absent protection state from unreadable, oversized
or malformed state. Unknown state blocks changes without replacing the ready
head. Shared recommendation propagation is retired; legacy records remain
read-only migration input. Independent profile choices cannot be overwritten by
template edits or recommendation replay. Explicit restores remain pinned.

Removing a normal profile retires its complete directory into `retired-profiles`
under the launcher data root; it does not purge worlds, configuration or Mods.
The backend holds both edit and play leases and refuses active games/preparation.
The confirmation offers immediate Undo. Restore validates identity and never
overwrites an existing profile. Retired data survives application restarts, but a
persistent retired-profile browser and verified uninstall/reinstall lifecycle
are not implemented. This is retention, not an independent backup.

The unused existing-profile Modpack-overwrite command is not exposed. New-profile
Modpack import remains supported; its interrupted-import recovery is not yet a
complete transactional lifecycle.

`core/settings_store` bounds reads and atomically replaces complete settings.
Only missing settings start from defaults; damaged/unreadable records block
saves. The frontend serializes settings saves, reports errors and offers retry;
after a failed initial read it does not write fallback settings. Pending debounce
changes are not an acknowledged durable commit and can be lost on early exit.
Profile JSON replacements are atomic, but profile enumeration still has legacy
error-reporting gaps. Java manual checks report maintenance/state-write failure
even if a validated installed runtime remains usable for launching.

CI rejects production `unwrap()`, `expect()` and explicit panic error handling.
Legacy tests still contain prohibited helpers; this debt is not a policy exception.
See [principle audit](principle-audit.md) for the bounded audit and remaining work.

## Game storage

- Ordinary, user-created Single Play profiles keep their v4 identity under
  `profiles/<id>`. Latest+ and Snapshot+ use `profiles/smart-profiles/<key>`.
  A legacy smart directory is renamed as a unit before startup. A conflict
  blocks migration instead of merging saves. Do not run an old build against
  the migrated root.
- Public API observations use `core/api_cache.rs`. The storage layer
  (`core/storage/cache.rs`) owns SQLite, not request scheduling. Use `daily` for
  validated public catalogues, `json` for conditional GETs and `document`
  when an offline reader also needs a JSON file. Use a distinct namespace per
  response schema and key by all response-affecting inputs. Never nest fetches
  inside a cache callback. Catalogue TTL/backoff: 24 h/1 h; search: 5 min/15 s.
  Trust checks, per-user data, login, integrity checks and artifact storage
  stay with their domain owners. A cache hit never authorizes execution.
- Standard multiplayer uses `client/current` and `client/previous`. Publication
  renames through the internal profile ID without merging directories. Rotation runs on
  publication, not just after JVM startup. Unverified surplus copies move to
  state/client-recovery. Legacy slot names are recognized during normalization;
  conflicting role directories block publication.
  Legacy `client/archive` is not a generation and is never purged. The UUIDv8 HK
  namespace selects storage, not authorization. Reuse requires the same
  Minecraft version, Fabric, template revision and a recorded selection digest.
  Check enabled project IDs against the durable intent before binding a world.
  Keep server protocol and client version independent. Inherit from the
  most recently launched managed client, breaking ties by creation time.
  Never infer ownership from a display name or import a single-player profile.
- On successful, non-stopped multiplayer client exit, checkpoint one bounded
  options.txt at state/client-options/options.txt under the client lease.
  Before launch, restore only a missing file. Existing options always win.
  An invalid checkpoint cannot seed a replacement. This is not a backup of
  worlds, mod configs, or settings changed before a crash.
- Copy user data under source edit and play leases before publishing the
  new profile. Local jars go to `imported/<source>/mods`, not a loader scan directory.
  Resolve managed mods for the target version. After process start keep the
  active client and most recently created different version; compare superseded
  generations against the source hash recorded after copy verification.
  Delete only unchanged, idle managed clients with proof of a retained
  successor. Do not compare to subsequent user edits in the successor.
  Missing proof or later source changes block automatic removal.
- The standard hosted client checks the current Minecraft release against
  exact Fabric ViaFabricPlus releases and stable loader availability using
  the public metadata cache. A previous launch is a fallback, not evidence
  of successful protocol negotiation. The hosted bridge must still support
  the selected version. Snapshot+, Latest+ and remote invites do not inherit
  this release policy. Paper upgrades across versions also wait for the client
  release check. Same-version Paper patch builds can proceed independently.
- Paper owns `hosted-servers/<world-id>` independently of profile rotation.
  Every 24 hours, inspect managed plugin jars (including bundled presence).
  Share one persistent 24-hour release catalogue per plugin across versions
  and restarts. Failed requests back off for an hour. Disable legacy managed
  ViaBackwards only after hash verification at stopped-server startup.
  Do not download into
  a live server. At start, refresh plugins even on unchanged Paper builds;
  stage all verified downloads before publishing. Never adopt arbitrary jars.
  Client selection uses the post-start manifest. Missing Via compatibility
  metadata falls back to the server version, not the newest client.
  New Modrinth installs use UUIDv8 MP and `hosted-servers/modpacks/<id>/client`; the sibling
  `server` is reserved, not a server installer. Profile retirement moves only
  the client. Existing v4 packs are not reclassified by guessing.

## Search Suggestions

Version creation candidates use one explicit release or snapshot channel; they
are never mixed. Tab switches the channel on the main command surface. The saved
channel replaces the legacy `showSnapshots` preference; it is not duplicated in
Settings. Existing profiles and Snapshot+ enablement are separate from this filter.

`src/search/suggestions.json` defines canonical keywords, aliases, token or
whole-query matches, shortcut labels, localization keys and command IDs.
Aliases are exact matches, not partial-word guesses. `mp` or `modpack` followed
by Space at the end of the search field enters Modpack search and consumes the
keyword; IME composition and modified Space shortcuts are not intercepted.
Escape and a fresh Backspace press in an empty Modpack search field share one
exit action. Text deletion, held keys and IME composition do not exit the mode.
The default release channel has no badge; only the snapshot exception is shown.
Mode chips use neutral colors. On Snapshot entry the background expands from its
fixed right edge, and the label slides right-to-left inside the clipped frame.
Layout width stays fixed, and reduced-motion preferences disable both animations.
Both layers share a 250 ms critically damped curve without staggering, sampled
once in `utils/chipMotion.ts` for CSS `linear()`; older engines use a non-bouncing
Bezier fallback. No animation library or per-frame JavaScript is required.
The pure resolver selects the first matching definition;
`SearchSuggestion.svelte` renders it in the footer and emits a known action.
`CaretShortcut.svelte` mirrors browser text layout to place the same shortcut
beside the input caret, not at the field's right edge. It hides during composition,
selection, mid-query editing or insufficient space, leaving the footer available.
Definitions cannot evaluate code, supply URLs or invoke backend commands.

The advanced-mode entry counts seven consecutive brand clicks. After the third,
the footer reports the remaining clicks; two seconds without another click resets
the count. Unlocking still opens the explicit confirmation dialog before saving.

## Development Startup

`bun tauri dev` starts an owned Vite server on an OS-assigned loopback port. After Vite listens,
the wrapper passes its actual URL to Tauri and disables the concurrent dev hook.
Normal exit, startup failure and Ctrl+C close the server. Existing servers are
not reused or terminated. `bun run dev` remains a standalone browser server.

`scripts/tauri-session.mjs` holds an exclusive workspace endpoint derived
from the canonical path: a named pipe on Windows, a loopback listener on macOS/Linux.
The Windows endpoint does not compete with dynamic TCP ports used by OS services.
This prevents overlapping wrapped dev/build
commands from competing for the same build and development session. The OS releases it on process exit;
no persistent lockfile needs manual removal. A conflicting local endpoint causes
an explicit startup failure. Direct Cargo commands still use Cargo's
own build-directory lock.

Reference: [Node IPC lifetime and Windows named pipes](https://nodejs.org/api/net.html#ipc-support).

Before Windows bundling, `scripts/check-bundle-inputs.mjs` rejects adjacent DLLs.
The current app distributes none; WiX otherwise picks up stale DLLs from older
builds even with an empty resource list. Introducing a real DLL dependency must
update this packaging policy deliberately rather than bypass the check.

## HTTPS Trust

`src-tauri/src/http.rs` owns Rust HTTPS client initialization. Rustls uses
AWS-LC explicitly; reqwest does not select a second provider. TLS 1.3 offers
hybrid X25519MLKEM768 first. The client rejects a provider configuration that
loses this preference. Peers may still negotiate classical groups or TLS 1.2;
there is no retry with weaker certificate verification. This is a compatibility
policy, not PQ-only mode. Key agreement is distinct from certificate signatures:
an ML-KEM exchange does not establish that a chain uses ML-DSA.

Account skins and pack icons use the same Rust path. The WebView CSP excludes
remote image and API origins; Tauri IPC is local. Windows and macOS
delegate certificate verification to the OS. Linux loads the system CA bundle
and verifies with webpki; CA updates require restarting the app, not rebuilding
it. No bundled-root or plaintext-HTTP fallback is enabled. Linux does not gain
Windows/macOS-style online revocation checking from this configuration.
Linux installations must provide an up-to-date `ca-certificates` package. Standard
`SSL_CERT_FILE` / `SSL_CERT_DIR` overrides also affect which certificates are trusted.

This policy does not replace the independent TLS handling in Windows WAM, the
WebView, or a launched Java runtime; those components also need security updates.

## Managed Java

Automatic Java selection uses Azul Zulu JREs, without JavaFX or CRaC. Java 16
requirements use Java 17; other required major versions are preserved.
Majors are installed on demand, not all at launcher installation. An absent
Java 17 before a game requires it is expected, not a failed installation.

Settings expose per-generation choices for Java 8, 17, 21 and 25. Empty
`game.javaOverrides` entries retain automatic selection; external runtimes are
user-managed and are not auto-updated. Browsing uses the native file picker and
reads bounded release metadata without executing the candidate. Launches repeat
validation and a time/output-limited version probe, including Forge/NeoForge
installers. Managed files cannot be pinned as external overrides because cleanup
and updates own those paths. Legacy all-version overrides remain a fallback until
cleared in Settings; per-generation choices take precedence. In Settings, an empty
field means automatic management, not a saved path to the currently installed
runtime. Explicitly restoring automatic selection for a generation also bypasses
the legacy override for that generation. Only custom paths appear as input values;
the automatic runtime's product and installed version are shown separately.
Manual paths are validated and saved on Enter or blur; clearing the field restores
automatic selection. Browsing validates the chosen runtime before saving it.

`core/java_catalog.rs` queries Azul's public GA/CA/PSU metadata and verifies the
archive SHA-256 over HTTPS with the shared certificate policy. `java_inventory.rs`
reads installed release versions and selection state without executing every
runtime. `java_updates.rs` coordinates per-major updates with OS file locks.
The Metadata API uses `x64` or `aarch64` filters, not the old Discovery API's
`arch=x86&hw_bitness=64` combination. Response architecture, bitness, OS and Linux
glibc are checked before download. Installed release architecture and the JVM's
reported architecture/64-bit data model are checked before reuse. A previously
downloaded wrong-architecture runtime is replaced even when its update interval
has not elapsed; it is never used as a fallback if repair fails.

Maintenance runs on startup and every minute while the app is running, with a
24-hour metadata-check interval and a one-hour retry after failures. Launches
also check when due. Each major uses one fixed directory, such as `zulu-21`.
Settings also offers a manual check for already installed managed runtimes.
It bypasses the metadata-check interval, not process leases or replacement safety.
It checks metadata even while a runtime is busy, defers replacement until idle,
and does not preinstall missing generations or update user-managed external Java.
Downloads are staged and validated before replacement; a single temporary
previous-directory backup supports rollback and recovery after an interrupted swap.
It is removed after a successful update, not retained as version history.

Shared OS file leases protect launch preparation, installers and running games.
Replacement takes an exclusive lease and checks OS processes for games that
outlived their launcher. Busy runtimes defer updates, retrying after one minute.
Old UUID-named Zulu generations are removed only after a validated fixed-directory
installation is selected and the runtime is idle. Failed cleanup is reported in
DEBUG and retried by maintenance. Cleanup stays inside the managed Java root;
Liberica NIK and unrelated directories are not deleted. NIK and Java 16 are not
auto-selected. "Latest" means the latest published build for that major, not a
promise of continued vendor support.

Reference: [Azul Metadata API](https://docs.azul.com/core/install/metadata-api).

## JVM Policy

`core/execution/jvm_policy` selects optional launcher-owned flags from the actual Java major,
physical/available CPU count, configured heap and available system memory.
Automatic mode considers G1, Shenandoah and generational ZGC; Java 25's G1 candidate
also considers compact object headers. Resource thresholds are conservative policy,
not measured Minecraft performance guarantees. Performance Lab remains explicit.

`core/execution/jvm_probe` verifies candidates with bounded `java -version` / effective flag
output before game creation, without accounts, classpaths or Mod code. Rejected
optional flags fall back to conservative G1 and then JVM defaults. I/O, timeout and
runtime-identity changes are errors, not evidence that a collector is unsupported.
Only verified results are cached in memory (32 entries), keyed by executable path,
size/mtime, bounded release-file digest and exact flags. A runtime update invalidates
reuse. This cache is not executable attestation against same-user malware.

Manual flags, manifest collector selection and Java option environment variables
bypass automatic tuning. Arbitrary user agents are not run by the tuning probe.
Automatic initial heap is smaller than the maximum (at most 1 GiB); automatic mode
does not force pretouch, fixed G1 regions or ignore explicit GC. DEBUG shows the
selected collector, policy reason and fallback. GC logs are not enabled by default.

CI executes the owned flag contract on Zulu 8/17/21/25 for each native runner.
It compares the supported Fabric predicate subset against verified official Loader
artifacts; the test-only Java helper is not distributed. Intel macOS is cross-built,
not executed on the ARM runner. These checks do not establish frame-time gains or
successful title-screen arrival.

## Mod Icons

Missing icon URLs are looked up lazily by project identity without rewriting Mod
requests or revisions. The cache bounds Modrinth HTTPS responses, static raster
dimensions and filesystem access. SVG, animation and unsupported images use an
accessible letter fallback. Raw remote images bypass neither validation nor the
shared TLS policy; final decoding remains WebView-owned.

## Archive Dependencies

ZIP support is limited to Stored and Deflate, the standard Minecraft/JAR formats;
password-protected and other compression methods are not supported. `core/archive.rs`
checks all members, supported methods, size limits and payload checksums before
imports write destination files. Unsupported formats report the entry and remedy.

`core/java_archive.rs` owns both ZIP and tar.gz staging, runtime selection and
replacement. It preserves the previous installation until validation succeeds;
internal relative JDK links remain supported, but links that change meaning after
relocation are rejected.

Modpack writes, mod metadata and datapack operations use `core/storage/managed_fs.rs` for
handle-relative I/O. Linked paths and hard-linked read inputs are rejected at
these boundaries; replacement writes do not truncate an outside hardlink peer.
This is scoped filesystem confinement, not an OS sandbox for the entire launcher.

## Native extraction

The v2 receipt binds source identity and content, not incidental timestamp
changes. Never evict v1 slots: an older JVM may still hold them. The three
manifest extraction properties for LWJGL, JNA and Netty use a separate
temporary directory per JVM, preserving any relative suffix. The supervisor
releases it after confirmed exit. Failed observation may leave a directory;
do not reuse it as a verified native generation.

## Privacy

`bun run tauri build` remaps known developer source roots and checks the application
executable for those roots. This is a check for known build paths, not an arbitrary
secret detector. Native C diagnostics also need compiler-specific path trimming;
the artifact check must remain enabled when changing toolchains. Do not distribute
debug symbols or unchecked Cargo output.

Launcher logging redacts the current home and launcher directories. Game logs,
crash reports, and user-supplied messages can still contain identifying data;
review excerpts before sharing them. Fonts are bundled locally rather than
requested from Google at runtime.

## Limits

Window permissions restrict frontend IPC; they do not isolate native code from
same-user malware. WAM and encrypted token storage are not application-identity
or process-injection protection. Package Identity, AppContainer, signing, and
enclave isolation are not implemented by this cleanup.

CI checks Windows, Linux, and both macOS architectures. A successful build or unit
test is not evidence of interactive sign-in or Minecraft launch on another OS.
The check workflow also builds platform packages without publishing them.
`release:prepare` builds local packages before creating the version commit;
other operating systems still require their CI results before publication.

References: [Tauri runtime authority](https://v2.tauri.app/security/runtime-authority/),
[Rust source-path remapping](https://doc.rust-lang.org/rustc/remap-source-paths.html).
