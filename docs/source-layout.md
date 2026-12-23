# Source ownership

Group code by the behavior it owns, not by the UI generation or file type.
See [runtime boundaries](runtime-boundaries.md) before moving persistence or
changing validation. Source directories are not runtime data directories.

## Rust

Desktop startup, window behavior and the startup gate belong to `desktop`.
`app_commands.rs` is the single command registry and permission source.
Group adapters by game, content and management in `commands`; expose them
through its module boundary. Content owns the pairing of decision and
request invalidation events. Do not restore filename-based Mod mutations:
selection uses a snapshot key and expected revision.

Tauri commands translate requests; implementation belongs in `src-tauri/src/core`.
Keep the public entry point in the feature's `mod.rs` and helpers private unless
another owner actually calls them.

| Owner | Scope |
| --- | --- |
| loaders | Fabric, Quilt, Forge and NeoForge metadata, ordering and installation |
| storage | SQLite, paths, confined filesystem operations, atomic writes and settings |
| minecraft | manifest, artifact download, game content and worlds |
| profiles | profile lifecycle, creation and content |
| execution | JVM policy, native cache, process tracking and launch reports |
| social, media | groups and invitations; icons and player skins |
| mods/resolution | local graph, loader bundle, runtime predicates and requested-set solver; the oracle is test-only |
| mods/runtime | prepare and reserve a revision, retain edit protection for mutable profiles and hand leases to the child |
| mods/repository, mods/intent | immutable objects and revisions versus requested changes |
| mods/providers | catalog, provider validation and source dispatch |
| mods/artifacts | bounded file operations, installation, pack handling and manifest parsing |
| mods/policy | intent, recommendations and creation defaults |
| mods/health | revision outcome records; the coordinator starts one observer and the child takes ownership after spawn |
| java | runtime selection, package catalog, archive extraction, inventory, updates and leases |
| launcher | launch arguments, file preparation and child supervision |
| crash | parsing, diagnosis, matching and messages |

The core and mods entry modules preserve callers' public paths via re-exports.
Look for the implementation in the ownership table above. Keep provider-specific
policy local. Reuse the API cache for public metadata;
installer files and local Java status have different freshness rules.
When moving process tests, update child test names passed to `--exact`.

## Frontend

`src/app/navigation/useAppNavigation.svelte.ts` owns the active route and its
profile identity together. Buttons and Escape use the same back operation.
Do not introduce a second return-view flag or direction ref in a screen.

Place screens, their domain-specific parts and local state together under
`src/features/{account,java,launch,logs,management,mods,multiplayer,profiles}`.
Map projection and drawing belong in `multiplayer/map`. Management composes
feature views; Java inventory polling belongs to Java, not the settings dialog.
Use `components/ui` for reusable controls, not feature workflows. Shared
controls must not import screens. Keep orchestration in `app`, not in generic hook folders.
Use `lib/state.createSetter` for plain controller updates. Keep writes with
side effects explicit. `multiplayer/useServerDirectory` owns the hosted list,
polling and push subscriptions. Compare state and presence revisions per
server, not against a global last event.

Profile creation owns loader selection, preview revision checks, one outstanding
review and its cancellation. Launch requires an explicit profile. Profile content
lives in `profiles/library`, not generic controls. Mod contracts live in
`mods/model` and reactive policies in `mods/state`. Diagnostics should merge
partial results, never reconstruct all fields from a list of known properties.

Before removing a component, check dynamic imports, test fixtures, controller
tests, design-lab and scripts as well as the shipping entry point. Preserve
historical Git paths used by baseline comparisons. Verify the production
build, controller tests and tests for the affected Rust modules.

## Reachability and lifetime

- Run `node --test tests/frontend/sourceGraph.test.mjs` to trace relative
  static and literal dynamic imports from the shipping windows. This is a
  file-level check, not proof that every export or interaction is in use.
- Use `lib/eventScope` for async Tauri subscriptions. The scope disposes
  late listener registrations and guards callbacks. Async handlers must
  still check freshness after awaiting. Mod lifecycle invalidation and
  initial reads belong to `features/mods/state/watchModChanges`.
- Game output in the main window has one consumer. It tracks milestones
  and retains only the last 2,000 lines per live profile. The exit handler
  prefers an existing diagnosis and parses the buffer only as a fallback.
- Provider matching is owned by `mods/resolution/requested_solver/constraints.rs`.
  Missing evidence is not proof of conflict. Learn permanent exclusions
  only from mandatory nodes and known incompatibilities.
- The three Modpack commands have no current home-screen callers. They
  retain the separately tested new-profile-only import boundary; do not
  add direct import into a live profile.

## Ownership audit: console, revisions and windows

| Previous overlap | Owner and invariant | Verification |
|---|---|---|
| Process state and terminal parsing | `hosted_server/console.rs` decodes bounded lines, strips terminal escapes and classifies complete Paper messages before display truncation. Runtime owns process state; activity reuses the INFO parser. | Console tests cover split UTF-8, oversized lines, spoofed chat and readiness. |
| ZIP inspection in revision storage | `mods/repository/fabric.rs` validates the directory and reconstructs only the bounded manifest entry. The repository shares a size-limited JSON read, not a single consistency policy: immutable reads recheck identity, atomic snapshots keep the opened handle. | Repository tests cover malformed archives, publication and links. |
| Launch and periodic Mod work | `mods/runtime/maintenance.rs` owns retry timing and the prepared event payload. Skip notifications for skipped attempts. Missing prior state may initialize; failed adoption must propagate. | Retry test varies time, profile and input. |
| Independent window listener cleanup | `lib/eventScope.ts` owns Tauri registration and teardown. No direct event imports in feature modules. | Source graph and delayed server subscription tests. |
| Retired route and profile UI | The only Mod list entry has one direction. Remove generic transition dispatch, old badge, copy, notification and progress styles, unused DTOs and unused TS call wrappers. | Build and source graph; visual smoke still requires a separate run. |

Do not infer unused native commands from TypeScript references alone.
Group rename and invite preview/accept remain registered native operations;
invite routing is described in `hikyou-groups-mvp.md`. The source graph
does not exercise OS entry points, individual CSS selectors or test-only APIs.

## Resolution and entry ownership

- `mods/providers/catalog.rs` owns the daily Modrinth project observation.
  Validate on both fetch and cache read. Only a 404 is an absent project;
  other failures must not turn into a missing dependency. Legacy slug matching
  may ignore ASCII case; explicit catalogue requests retain exact spelling.
- Under `mods/resolution/requested_solver`, `provider.rs` verifies artifacts,
  normalizes declared dependencies and checks exact version ownership.
  `search.rs` shares bounded candidate windows across branches. Exact pins
  never replace those windows. `constraints.rs` analyzes graph consistency.
  `Snapshot::allows_destination` protects the same roots in search and commit;
  recheck the actual directory before writing even after successful search.
- `features/multiplayer/useWorldEntry.svelte.ts` owns admission, profile
  binding, stop and retry. Stop invalidates pending work; a late completion
  cannot clear a newer attempt. Invalidating a callback does not roll back
  backend operations already issued. The shell owns navigation and selection.
- `app/useVersionManifest.svelte.ts` owns the initial read, background checks
  and manual refresh. Manual clicks share one pending operation. A stale
  result cannot replace a later observation. Backend freshness policy still
  determines whether an automatic check needs an HTTP request.
