# Game isolation and publisher launch metadata

## Scope

The game must be treated as potentially unsafe even when it is Vanilla: it
parses externally supplied resources. A sandbox limits damage; it cannot fix
an unsafe decoder or protect assets and secrets that are inside its boundary.
This is an experiment plan, not a change to launch permissions.

## Comparison

[Modrinth App 0.24.0](https://github.com/modrinth/code/releases/tag/v0.24.0)
has a separate sandbox library. Its [launch adapter](https://raw.githubusercontent.com/modrinth/code/v0.24.0/packages/app-lib/src/launcher/sandbox.rs)
passes an explicit file/network grant list, chooses an OS backend, and starts
a separate authentication session. Requested isolation does not silently fall
back to the no-op backend. Its [technical notes](https://support.modrinth.com/en/articles/18689719-sandboxing-technical-details)
describe AppContainer, Seatbelt, Bubblewrap and Flatpak, a Java agent for
compatibility and a launcher-side broker. What matters here is the separation
between OS enforcement and convenience features, not copying all of them.

| Probe (no real account or worlds) | Question | Success conditions |
| --- | --- | --- |
| A: OS-only with disposable inputs | Can an isolated child read and write only what we intended, including child processes? | Own test world writes and Java reads work. Unrelated files, credential stand-ins, other worlds, and write access to game binaries are denied. After a crash there are no surviving permission grants or uncontrolled child processes. |
| B: Add a selected-file import | Can a player import a resource pack or schematic without exposing a home directory? | The launcher picker hands over only a selected copy to the instance. Broad Documents/Downloads grants are not needed. Denial has a usable alternative, not a prompt to turn off isolation. |
| C: Add a multiplayer capability | Does QuickPlay work without handing unnecessarily privileged credentials to the isolated process? | Use fake credentials and test endpoints first. An explicit game-session broker can neither forward arbitrary URLs nor operate after the session ends. Compare without and with a compatibility agent before choosing one. |

Start on Windows with a synthetic AppContainer probe, but treat Linux and
macOS results as separate gates. A supported macOS containment mechanism and
GPU/input compatibility are not assumed. Use separate policies for a desktop
client and hosted Paper, where the necessary mounts and network access differ.
Never permit broad folder access to make a failing test pass. The OS sandbox
sees a process, not a Mod; it must not be advertised as per-Mod network control.
For a protected launch, failure stays visible and blocks launch rather than
silently running outside isolation. Do not change the shipped default before
reviewing the measurements and compatibility failures.

### Windows synthetic probe

From the repository root, build with
`cargo build --manifest-path src-tauri/Cargo.toml --locked --example isolation_probe`.
Run `src-tauri/target/debug/examples/isolation_probe.exe` on Windows. It is a
development example, not a distributed launcher component. It creates a
randomly named test AppContainer and grants access only to fixtures in a new
temporary directory. It launches a copy of itself with a bounded environment,
network capabilities, or inherited handles; then checks the actual token,
read-only runtime files, writable current-world data, denial for sibling
files, and isolation of a descendant. The job closes on failure and the test
reports cleanup errors. No production permission, game, or account is used.
A hard kill of the probe parent can bypass scope cleanup of the temporary
profile and files; the OS job still owns termination of the children.

Verified on a Windows desktop: the child and its descendant confirmed
AppContainer tokens, the read-only fixture was readable but not writable, and
the selected world accepted and preserved the expected save bytes. The
credential, other-world and unimported-pack fixtures were all denied. The
probe removed the fixtures and profile before returning success. This checks
the synthetic file boundary, not JVM startup, graphics, QuickPlay, network
behavior, or the parent hard-kill scenario.

The `--java-runtime <absolute runtime root>` variant copies a chosen runtime
into the disposable fixture, without changing ACLs on the source. It rejects
linked entries and bounds the copy. Zulu 25 passed `java -version` spawned by
the isolated child on Windows. There is still no production sandbox toggle;
LWJGL, input, game saves, multiplayer authentication and QuickPlay are not
validated by this JVM bootstrap check.

References: [CreateProcessW](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-createprocessw),
[AppContainer isolation](https://learn.microsoft.com/en-us/windows/win32/secauthz/appcontainer-isolation),
[Windows ACL tooling](https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/icacls).

## Publisher metadata

Mojang's version index can replace the JSON for a stable version ID. Use its
digest for the raw JSON cache, verify before reuse, and keep verified caches
usable offline. An older cache containing only reserialized JSON needs a
one-time network fetch. An offline index does not prove patch freshness. A
declared log configuration is required, verified by digest and length, and
added before the game main class. Files are written atomically and existing
games and worlds are not migrated or removed. Debug reports the logging config
ID and FreeType library coordinates selected for the classpath, not a native
runtime attestation or a guarantee that all resource packs are safe.
