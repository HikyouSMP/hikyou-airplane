# Isolated Fabric server trial

Do not point this workflow at a live server or a Paper backup. The stage must
not exist. From the repository root, using a new absolute path:

1. `cargo run --manifest-path src-tauri/Cargo.toml --example fabric_stage -- 26.3 <stage>`
   resolves the stable loader and seven direct server mods. A missing release
   blocks staging. The launcher verifies Modrinth file sizes and SHA-512.
2. `python scripts/install_fabric_stage.py <stage> <java-executable>`
   verifies Mojang and Fabric downloads and runs the upstream installer.
3. Only after accepting the Minecraft EULA, configure the new server for
   loopback, a free port, online mode and whitelist. Run Java 25 with
   `-jar fabric-server-launch.jar nogui` in the stage. Add the tester via
   `whitelist add <name>`. Stop via `stop` and wait for process exit.
4. Optional after first boot and shutdown:
   `python scripts/build_fabric_presence.py <stage> <jdk25-directory>`.
   For 26.3 only, place the generated hikyou-presence.jar in the stage's
   mods folder and set HIKYOU_LOCAL_MAP=1 for a supervised local process.
   Output includes player locations: do not publish or forward the pipe.

This is not the Paper migration workflow. Do not infer a valid world conversion,
cross-version client support or a successful join from a successful install.

## Airplane copy migration (Windows, 26.3)

Close Airplane and stop all servers. Retain a separate offline backup.
Build the fabric_stage and register_fabric examples using the src-tauri Cargo
manifest. Run scripts/migrate_fabric_copy.py with the stopped Paper directory,
JDK 25 root and directory containing both examples. Pass --accept-eula only
after accepting the Minecraft EULA for the new server. The copy has a fresh ID
and is registered in the original group. If registration fails, keep the
copy and retry register_fabric with the Airplane root and the copy ID.
Paper plugin data is not converted. Managed Fabric servers check stable 26.x releases newest first using a daily
catalog cache. Background checks never publish changes. On start, a newer
release needs a stable loader and compatible releases of all seven managed
mods. Set HIKYOU_FABRIC_PYTHON to an absolute Python 3.11+ executable and
HIKYOU_FABRIC_JDK (or JAVA_HOME) to a JDK 25 directory. Without tools,
Airplane retains the verified installed build and reports a warning.
Fabric --initSettings runs against an isolated copy before copying world
state. The old installation is retained under fabric-backups. A crash during
the two renames can require manual recovery; never blindly downgrade a save.

For an offline Fabric upgrade, use migrate_fabric_copy.prepare with the new
release, a fresh runtime path, an empty install subdirectory, tools and JDK.
Save the returned JSON as installation.json next to runtime/ and install/.
With Airplane and Java stopped, pass the source, prepared directory and
register_fabric executable to scripts/upgrade_fabric.py. The previous tree
remains in fabric-backups. Do not reopen an upgraded save in older Minecraft.

## Managed multiplayer protocol

The server release is not the client channel. The channel requires Fabric
and ViaFabricPlus. Managed quick-play writes the Auto Detect internal key
before Java starts, including after a localized settings save. Recheck both
first and subsequent connections; do not infer active translation from the
file alone. Other profiles do not use this override.
ViaFabricPlus 5.2.1's auto protocol overrides getName() with a translated
component. Its settings snapshot stores that result, while getClosest expects
an exact name for this non-range protocol. A translated title is not a stable
identifier. The launch policy only normalizes selected_protocol_version;
an explicit per-server forced version can still take precedence. Verify this
provider-specific contract again when updating ViaFabricPlus.

## Relay beta

The host menu is opt-in. Set HIKYOU_RELAY_BIN to an absolute trusted Relay
executable and HIKYOU_RELAY_HOST_CERTS to its host certificate directory.
Start the local relay separately. The host action listens for one guest,
requires explicit native approval and ends with the associated server session.
No link-based discovery or remote certificate provisioning is implied.
In the Relay repository, smoke.py --airplane-port PORT compares the local
Minecraft status with the same request through a temporary mTLS pair.
Run this test instead of, not alongside, the normal local relay.
Use smoke.py --game-ui --notify for actual local gameplay on Windows.
Point Airplane's host certificate variable at the host subfolder of GAME_CERTS
for that process only. Approve once in Airplane, then use Direct Connection
to the displayed guest address, not the server port. Status requests use one
live status snapshot. A login consumes the approval. Check the client endpoint,
server join event and game world separately; a forwarded login is not proof
of admission. The test relay terminates TLS locally and is not a public service.

### Paired guest via Airplane

For a controlled two-machine test, use the same HKG2 Relay builds. See
hikyou-relay/README.md for the role-specific credentials and endpoint
settings. Only the host needs HIKYOU_RELAY_HOST_CERTS; the other PC needs
HIKYOU_RELAY_GUEST_CERTS. Both need HIKYOU_RELAY_BIN. The guest must use
a separate Minecraft account. Pre-add it to the server whitelist.

1. Start the approved Fabric test world. Send its invite privately. Do not
   send keys, share a signing CA or publish the Minecraft port.
2. Paste the complete HTTPS invite including the fragment into Home search.
   This is an in-app preview, not a registered browser handler. Do not
   rely on a display name in the preview as proof of identity.
3. Host starts listening, guest selects Join. Allow time for client setup;
   if the 120-second host window expires, listen and join again. Host
   approves the native prompt. Quick Play receives only the temporary
   guest loopback port. The game must log in within five minutes.
4. Verify guest world rendering and the server join/leave pair. Repeat
   with a different world selected: no login should reach that world.

### Polymer 0.19.1 and Minecraft 26.4

The dedicated server has ArgumentNodeStubWithSuggestion and
ArgumentNodeStubWithoutSuggestion, not ArgumentNodeStub. Both advertised
Polymer releases reproduced the old command mixin target warning under
--initSettings. Removing Polymer in the isolated control removed the warning.
The affected hook rewrites summonable_entities to ask_server. Before
shipping custom entities, test command completion with a vanilla-compatible
client and compare against server-side suggestions. Check the upstream
fix against the actual server, not just the Modrinth compatibility flag.
Do not silence Mixin warnings or remove Polymer from an existing world.
