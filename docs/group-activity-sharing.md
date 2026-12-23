# Group activity sharing

Status: proposal. No remote publication, notifications, or new data retention
is enabled by this proposal.

## Implemented local preview

Only the local owner reads hosted activity. Dynmap's standalone overworld
feed takes precedence if configured, including its visibility policy.
Otherwise managed Paper loads HikyouPresence (source: src-tauri/presence;
rebuild with JDK 21 via `node src-tauri/presence/build.mjs`). The plugin
samples up to 32 overworld players every ten ticks on the server thread.
Version 1.2 sends online names, primary/overworld positions and whitelist
status in one frame. Markers must belong to that frame's roster, not to a
second list inferred from console output. When the frame expires, the owner panel can display a separately
labelled saved setting from a unique canonical white-list property. If
both are unknown, the switch is unavailable. A command does not optimistically
change either reading. Creating a link does not change server admission. Only known SHA-256 hashes of bundled v1.0 and v1.1
are eligible for automatic replacement.
Run `node src-tauri/presence/build.mjs --test` with JDK 21 to test the
packaged adapter against a nameless simulated world and dimension changes.
It writes one frame to the child process pipe, not a network listener or
chat. The host retains only the latest frame for up to three seconds of
display, filters disconnected names, and excludes frames from console events.
When the feed is unavailable, match currently connected names
against the whitelist and read bounded overworld positions from player saves,
using the login location when no save is available. These are last-known
positions, not a live feed. An installed but unavailable provider does not
authorize falling back to player files. No new trail or remote feed is stored.

The map uses the local version's client JAR entry
`assets/minecraft/textures/map/decorations/player.png` when available.
Missing artwork must not suppress the marker. No client assets are bundled.

## Product boundary

The return path is a saved destination, not a conversation inbox. Hover or focus
reveals the fixed map and recent activity beside it; moving into the preview
does not close it. Activating a destination is how a player enters it. Settings,
world administration, and invite acceptance are separate from this interaction.

| Signal | Audience and lifetime | Initial recommendation |
| --- | --- | --- |
| Available to play | Current members; unavailable when the host lease expires | No exact positions or message contents |
| Live map position | Current members; one sample per player, expiring on disconnect or timeout | Per-world opt-in; players can hide themselves. Coarse away from the host, no trail or exact coordinate field |
| Leave a note | Group members in the chosen audience when it was sent; expires or can be deleted | Explicitly post to the group, not automatic Minecraft chat recording |
| Achievements and deaths | Same group boundary, only while the world and player allow activity sharing | Separate from notes; leave disabled initially |
| Ready notification | A member explicitly follows the world on this device | After confirmed join readiness, once per opening; generic lock-screen text |

An invite link grants no preview, and the Minecraft allowlist is not a read
permission for this feed. The host emits structured, allowlisted signals, not
raw logs. The service checks active membership independently for reads, writes,
and subscriptions, and checks that a publisher can report for the world and
current session. Revocation disconnects active subscribers and clears their
in-app snapshot; it cannot recall anything already seen or copied. Newly added
members do not receive earlier notes by default. Private messages, commands,
system diagnostics, and auth data never enter this feed. No caching of private
map tiles or coordinates by a public CDN.

## Proof before enabling

- Compare a never-invited viewer, an invited viewer before acceptance, a member,
  and a revoked member including a previously open connection.
- Close or interrupt a host without a shutdown event. Position disappears on
  expiry, the connection stops looking ready, and reconnect does not replay
  position or duplicate notifications.
- Check world transitions, the sender's decision not to share, note expiration,
  and whether notes remain understandable without sharing the game's chat.
- Evaluate a realistic flow: two friends leave for the day, one arrives the next
  day and finds a note without mistaking it for someone currently online.

## Current implementation

The authenticated local host can preview a bounded tail of the existing Paper
log (public chat and recognized English event formats). No separate archive is
written. Managed server startup installs the bundled presence adapter locally
and verifies its bytes without overwriting a conflicting JAR. Neither feature shares activity
with remote members or triggers notifications. The native shortcut overlay is
separate work; this behavior is currently in the main window's destinations
view.

## Local owner history

The owner-only hosted_history command reads Paper bukkit.lastKnownName and
bukkit.lastPlayed in world/players/data and world/playerdata. The latest
record per UUID wins. Missing records are not inferred from whitelist entries.
Unreadable individual records are counted, and enumeration is bounded.
All time refers to retained player data, not an independent audit log.
The launcher does not persist or transmit an additional play history.
