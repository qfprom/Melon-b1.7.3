# Compatibility

Only Beta 1.7.3, only offline.

| Pair | State | Checked by |
|---|---|---|
| Our game opens Beta worlds | works | `test_nbt_save_parity.py`, `test_worldgen_saves_parity.py`, `real_worlds_parity.py` |
| Beta opens our worlds | works | `test_nbt_save_parity.py`, and `test_session_parity.py`, which compares whole save folders |
| Worlds older than Beta 1.3 | converted on opening | `test_nbt_save_parity.py` |
| Our client on our server | works on the same computer | `crates/server/tests/client_session.rs` |
| Beta's client on our server | its network code joins and plays scripted sessions | `test_server_session_parity.py` |
| Our client on an original server | untested, there is none here | - |

The scripts are in `tools/`. Accounts are not checked. A server in online mode is refused with a message, and our server only
accepts connections from the same computer. There is no original server here, so our server's own rules are checked only through what
Beta's client sees of them.

Always play a copy of a world, not the only one.
