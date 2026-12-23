# Airplane Relay

## Current Windows pairing

Build an x64 Windows Relay endpoint from the reviewed Relay revision.
Sign it before recording its SHA-256. Supply the approved digest separately:

    bun run build:relay <path-to-hikyou-relay.exe> <approved-sha256> --check

Omit --check to request a Windows release bundle. The ordinary build does
not package Relay. Test installation and upgrades on a clean PC before
distribution. If the packaging pipeline re-signs the sidecar after hashing,
verification will fail. A digest detects mismatches; it does not establish
publisher identity or defend against malware running as the same user.

Enroll via Relay's pair.py on the target PC with the matching helper.
For each role use %LOCALAPPDATA%/Hikyou/Relay/identity/<role> as its
directory. Each needs ca.crt, host.crt, guest.crt and its own <role>.sealed.
Never distribute a trial identity, move a sealed key across users, or import
the pairing CA into the OS. Re-enroll before expiry. The debug-only
relay-dev.ps1 override preserves the old trial without migrating it.

The packaged endpoint uses relay.hikyou.net:18443 with auto transport.
No executable, certificate path or Relay address comes from the link.
QUIC timeouts may fall back to TLS/TCP; authentication failures must not.
Do not publish AAAA until the server supports both families, both ingress
policies are tested, and clients can recover from a broken first address.

## Proposed enrollment protocol (not enabled)

Current HKR3 uses pre-provisioned pins for one pair. A new guest cannot
reach the host approval UI. Do not relax the game listener's authentication.
Use a separate, versioned enrollment service, not the public preview Worker.

1. Host creates an expiring invitation scoped to group ID and world ID.
   Bind host identity and an opaque one-time grant to the invitation.
   Put enrollment material only in the fragment; shared URLs can still
   be forwarded. Never embed a private key. Legacy links cannot enroll.
2. Guest confirms the world and selected Minecraft account once. Create
   a device key locally. Require proof of possession and authenticated
   account binding; do not trust the name, skin or UUID supplied in a URL.
3. Route a bounded pending request to an authenticated host. Show verified
   account and world, and bind approval to the exact request, key, nonce,
   account, world and expiry. Reject stale requests after account switches.
4. Atomically redeem only the approved request. Issue short-lived credentials
   through an audited enrollment system. Preserve endpoint verification
   independently of the forwarding service. Do not let a Relay operator
   replace peer pins. Review the identity authority before implementation.
5. Persist only validated credentials. Recheck membership, bans, whitelist,
   host session and protocol compatibility before launch. One approved
   connection does not grant permanent access to every world in a group.

Acceptance tests: forwarded/replayed links, concurrent redeemers, stale
approvals, host offline, denial, account mismatch, revoked devices,
wrong-world routing, interrupted enrollment, expiry and key rotation.
No automatic downloads of arbitrary executable mods on link click.

Groups own membership, account preference and multiple worlds. Home is
a recent-world projection, not a second membership or identity store.
