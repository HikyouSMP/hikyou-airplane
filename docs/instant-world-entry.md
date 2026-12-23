# Instant world entry

## One product operation

The player chooses the destination, not an installation job. The same place
remains visible from activation through admission and client start. The local
host's click can authorize opening a stopped world; a click to enter an
already-open world does not also authorize reopening it if it stops. On local
entry, Rust owns readiness, permission, and the result `(version, address)`.
Opening, running locally, allowing a given player, and entering from another
PC are different facts. A Java process start is not a successful arrival.

The first implementation uses Paper's startup event rather than IPC polling.
Stable-release metadata is prefetched (short-lived, single flight) while
viewing stopped worlds. This does not start a world or prepare a playable
server generation. The actual start still verifies the published Paper and
managed plugin digests; a failed update does not authorize using a partial
mix. Game-side Java and Mojang logging preparation overlap, without changing
the launch sandbox or dropping verification on either branch.

## Product direction: a place persists, compute is replaceable

This goes beyond the implemented one-click launch. The experience to validate
is: leave a visit, find the same place later, and enter again without caring
whether its client or server still exists. An explicit Quit must still release
the client. Leaving or minimizing is not permission to keep core processes
resident indefinitely. The user's world/save, not a process snapshot, is the
authority for progress. A suspended host PC cannot serve a local world; retain
its identity without advertising it as available.

The two-person replacement screen is prototyped separately in `design-lab`.
The host and guest share a single dev-server model; a guest's first link is
replaced by the saved destination after confirmed simulated entry. The map,
heading, and action position persist across waiting and recovery. The lab can
discard a parked client, fail a resume after the click, or disconnect the host.
These are scenario controls and simulated timings, not runtime measurements.

### Place, access and map

The place remains the everyday entrance. Sending an invitation generates a
copyable link; it does not navigate the sender into the receiver flow. A
separate host-only administration surface owns the four distinct intentions:
allow a player, stop their current visit, deny new visits, and grant operator
permissions. Show the consequences before committing. In the production
adapter these must be typed commands with a freshly authorized owner and a
verified player identity. Use Paper's native commands and confirm persistent
changes against the server's state. Kick only confirms that the current
connection ended; it must not look like a ban. Never grant OP as a side effect
of inviting a player. The lab uses no real account or Paper command.

The lab terrain is synthetic. The application's local terrain is sampled
read-only from the saved overworld around the spawn, not a live rendered game
frame. Do not label a player as present from terrain or a login timestamp.
Coordinates are a separate, short-lived source supplied by the local
HikyouPresence Paper adapter (see group-activity-sharing.md). Existing
local Dynmap snapshots are optional. Show no marker if the data is missing,
stale, protected, or from another dimension. Use the game's X/Z and yaw
conventions; a valid position without a known yaw is a dot, not a guessed
heading. Both clients (lab and app) use the same marker projection. The panel
can skip unchanged snapshots and update marker nodes separately from terrain.

**Client: keep the ability to show and connect, not a stale game session.**
Prototype one opted-in, isolated, compatible client per PC. After disconnect
or confirmed save and exit to the menu, park without a live remote session.
First compare a hidden/cooperatively idle client that controls its render and
audio loops with an OS-frozen client after the same safe-point acknowledgement.
On selection, restore the window and bind the newly authorized destination to
that client. This needs an explicit in-game bridge for a small supported set;
stock Quick Play is a process-start argument, not a retargeting API. Do not
alter or work around Mojang account authentication for the bridge. If account,
runtime identity, resource/Mod revision or sandbox policy no longer matches,
or if wake does not acknowledge within its budget, discard the parked client
and carry the same pending entry into an ordinary Quick Play launch. A park
budget considers memory pressure, battery, user preference and inactivity;
no permission to pre-run unapproved content and no forced paging. Verify
device recovery, audio, mouse focus and the first playable frame, not just
window visibility. Use [cgroup v2 freezer](https://docs.kernel.org/admin-guide/cgroup-v2.html)
only after the application-level safe point; do not ship a Windows design
that relies on undocumented process suspension.

**Server: keep the door reachable, not the game loop running everywhere.**
A future relay can retain the place identity and hold a short, cancellable
entry request. It may wake a private world only after authenticating a currently
authorized guest and checking the host's explicit, expiring permission. A
status ping never wakes it. When the host is unavailable, show that and leave
the user's saved destination intact. Do not pretend that the relay is a game
server or tunnel unrestricted traffic during wakeup.

Use a bounded resident Paper session as a baseline. Compare Paper's documented
[empty-server pause](https://docs.papermc.io/paper/reference/server-properties/#pause-when-empty-seconds),
which is off by default because of plugin compatibility, with a separate
Linux CRaC prototype. Start CRaC on a disposable server template before it
owns a real world or active listener; instrument a checkpoint-safe boundary
after reusable initialization. Attaching a world after restore would require
explicit Paper lifecycle integration, not a JVM flag. A per-world checkpoint
is a separate experiment: quiesce, save, close resources, and bind it to an
exact committed world generation. On restore acquire that world's sole writer
lease before exposing it. Stale snapshots are discarded, not used to roll
back world progress. GPUs, account tokens, live connections and unsaved worlds
are not acceptable production snapshot content.

Keep the desktop default native: first compare a bounded resident server with
empty-server pause and a verified prepared restart. Do not require WSL or
Docker. WSL 2 runs a Linux kernel in a managed VM; it can be an optional CRaC
test host, but kernel compatibility, virtual disk placement, permission
requirements, failed restores and memory overhead must be measured. Put the
first CRaC control on native Linux. A container packages the workload; it does
not by itself enable checkpointing on the host. Some engines need extra
capabilities, so compare engine and OS profiles before deployment.

**Reduce the cold path in parallel with testing retention.** Profile startup
first. When atlas build is significant, try an incremental build keyed by
ordered resource-pack content and render ABI. Reuse unchanged atlas regions;
precompute mipmaps, and measure pixels and time against the ordinary loader.
Use the existing renderer's upload as the control before introducing new I/O.
An [optional DirectStorage path](https://devblogs.microsoft.com/directx/directstorage-1-1-now-available/)
needs a compatible D3D12 resource path, not a flag for an existing OpenGL
renderer. `io_uring` alone is not GPU I/O. A MicroVM snapshot is an experiment
for hosted headless servers; [Firecracker restore](https://github.com/firecracker-microvm/firecracker/blob/main/docs/snapshotting/snapshot-support.md)
does not promise GPU state or uninterrupted networking. Do not put a local
desktop launcher on that dependency path.

## Experiment order for the same two-person visit

1. Observe one disposable Windows client and one Paper world across leave,
   return, then return again after the client has been evicted. Use ordinary
   Quick Play as the control, and compare hidden/cooperatively idle before
   adding suspend. Exercise the same click and in-game confirmation every time.
2. On Linux compare resident, empty-paused, prepared cold, and disposable
   CRaC start. With a relay stub test revoked membership, offline host,
   simultaneous wake requests and stale world generation; all must fail
   without changing the saved world or starting a second writer.
3. Compare JDK 25 class/link/profile AOT against a newer JDK supporting
   [native-code caching](https://github.com/openjdk/jdk/pull/30778) on supported
   Minecraft versions. Split class startup, resource processing, first frame,
   and world entry before deciding whether atlas or GPU I/O work is justified.

Immediate acknowledgement and a sub-300 ms interactive frame in the
already-resident case are hypotheses to measure, not a promise or proof of
remote entry. Include p95 wake time, memory/VRAM, idle CPU and power, first
input in the correct world, denial and fallback behavior. Retain no parked
strategy that merely moves the delay to worse frame time or hides a failure.

## Make the expensive part happen once

| Path | What to do before the click | What must wait for the click |
| --- | --- | --- |
| Minecraft client | Prepare a target keyed by exact Minecraft, loader, Mod revision, runtime, and native artifacts. Fetch and validate reusable content, prepare native outputs, and check the official index for replacements. Publish it only when complete. | Select the prepared target, recheck its identity and scoped authorization, acquire credentials, bind the address, and start the client. Never preload the user's world or authenticate to a destination that has not been selected. |
| Paper server | Fetch and verify Paper plus its generated runtime artifacts and plugins using a disposable directory. Publish an immutable candidate. Prepare the Java runtime and use an independently versioned world copy for a rehearsal. | Claim the sole writer for the world, launch the matching build or reuse the already running process, wait for readiness, and check admission. A world format upgrade needs a recoverable backup and an explicit activation boundary; a partially published update cannot become the warm path. |

Use the last complete compatible revision if preparation fails, unless
blocked by integrity, authorization or an applicable security requirement.
Being offline is not proof that all selected modules are current. Keep the
world state distinct from prepared executable inputs. Avoid preparing every
historical version; prioritize the current destination and a small set of
recent places on a bounded worker pool.

## Shorten unavoidable startup

- **Minecraft:** Compare ordinary cold start, warm prepared files, and an
  opt-in disposable run with OpenJDK AOT caches. Target class loading/linking
  and profiling first. Keep account data, worlds, mods with live services,
  GPU resources and sockets out of cache training. Invalidate by exact
  JDK/runtime/platform and input identity; retry without the AOT cache if
  that cache is the reason startup fails, never without artifact checks.
- **Paper:** Compare a verified prepared cold start with keeping a single
  explicitly opened server resident for a bounded session. The latter is
  the only candidate here that skips world and JVM initialization on return.
  RAM cost, resource pressure, idle policy and whether friends may still be
  connected matter; no background opening from a link or unauthenticated
  status request. Later compare an opt-in checkpoint experiment in isolation.
- **Checkpointing:** [Azul CRaC](https://docs.azul.com/crac/) restores much
  more than linked classes. Do not dump or revive authenticated Minecraft or
  a live Paper world. Open handles, sockets, clocks, mods/plugins and reused
  secrets must be explicitly accounted for before considering it deployable.
  [OpenJDK JEP 514](https://openjdk.org/jeps/514) and
  [JEP 515](https://openjdk.org/jeps/515) are separate AOT candidates, not a
  substitute for Minecraft world, render, or network initialization.

## Acceptance

Record click to UI acknowledgement, to verified artifact readiness, to
Java spawn, to Paper ready, to visible client, and to confirmed world entry
separately. Compare repeated cold and warm runs on Windows, macOS and Linux
with the same JRE, content, hardware, and world fixture on each comparison.
Report medians and tail latency alongside RAM, peak disk and failed joins.
Test a slow/dead metadata endpoint, an interrupted update, a server stopping
during entry, admission failure and client exit. Do not claim an instant game
start from a fast UI response or successful JVM spawn alone.
