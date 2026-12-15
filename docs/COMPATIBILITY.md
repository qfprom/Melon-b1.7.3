# Compatibility

## Status (2026-12-15)
- No protocol/world compatibility implemented or verified.

## Hard constraints
- Offline-first: client singleplayer and dedicated server must work without internet.
- Mojang online authentication is **deferred/unverified** (no credentials/permissions in environment). Do not block development on it.
- Local multiplayer tests must use loopback (`127.0.0.1`).

## Targets (not yet met)
- Original Beta 1.7.3 client -> Rust server
- Rust client -> original Beta 1.7.3 server
- Original Beta 1.7.3 worlds load in Rust
- Rust-generated worlds load in original where format permits
