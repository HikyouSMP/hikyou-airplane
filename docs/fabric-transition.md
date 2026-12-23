# Paper to Fabric: offline staging

The production host remains Paper. This is a rehearsal from a **separate,
offline backup**, not a launcher import. Do not point it at a running server.

1. In Groups, select the stopped server as owner and check Fabric support.
   The check uses that world's exact Minecraft release. A missing release
   differs from an unavailable catalog. No files are installed.
2. Keep the original and a complete, independent backup. For the default
   Airplane 26.x layout, preview using absolute backup and unused output paths:

   ```powershell
   uv run scripts/stage_fabric.py BACKUP_DIR NEW_DIR
   ```

3. Only after reviewing the preview, repeat with `--apply`. This creates a
   separate directory with world, access lists, server.properties and a
   world-only plan. It verifies copied content and checks for changes before
   publishing. It does not copy the session lock, EULA, plugins or binaries.
   It does not convert custom worlds or older split dimensions. See
   [Paper migration](https://docs.papermc.io/paper/migration/).
4. Before switching: resolve server-side dependencies and verify the server,
   loader and Mod artifacts. Replace the Paper-only presence integration.
   Validate the three dimensions, inventories, gamerules, whitelist, bans,
   operators and a complete save/restart cycle on the copy. Test native and
   translated connections separately. Do not upgrade Minecraft during this
   engine change. Never replace a working world with the staging directory.
