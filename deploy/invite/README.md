# Invitation Worker

Build fonts with uv run deploy/invite/fonts.py after installing root Bun dependencies.
Inside deploy/invite run bun install --frozen-lockfile and bun run check.
Module entry: cloudflare.ts. Bundle as an ES module Worker with
@resvg/resvg-wasm/index_bg.wasm as a compiled WebAssembly module and
public/ as static assets, binding ASSETS. Serve assets before Worker code.
Keep both font licenses. Use a staging route first; verify Worker CPU,
font subrequests, PNG headers, real Discord unfurl and QR-free ticket layout.
Do not expose staging identity files or upload private invites.

Use only proxied HTTPS routes hikyou.net/invite/* and legacy hikyou.net/i/*.
Do not replace the main site or relay DNS record. No user data store.
The query is public and untrusted. Only lang, world, from and skin are allowed.
Never log the fragment. Public preview images are not proof of ownership:
Airplane validates the content ID and declared metadata before preview.
Browser language affects only the local call to action. The ticket language
is part of the shared URL and the image cache key. Change languages.ts
to adjust copy, font names or defaults. Rate-limit uncached PNG creation
before public release. Rotate the image path for design changes if needed.
