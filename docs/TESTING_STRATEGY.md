# Testing strategy

Goal: the fewest test cycles that still catch breakage.

| When | Run |
|---|---|
| While writing a chunk | `cargo check -p <crate>` only |
| End of a chunk | tests for the touched modules, e.g. `cargo test -p melon-core physics`, plus `--smoke` |
| Phase gate | `cargo test --workspace`, then the agent plays both clients with scripted input and compares captures (docs/PARITY_LOOP.md) |
| Before a merge | the parity harnesses of the area that changed (`HARNESS_METHOD.md`) |

- Write tests for game logic (physics, inventory, recipes, saves). Skip tests for GUI layout and drawing.
- A few focused tests per chunk. Behaviour that the jar can show belongs in a harness.
- Never delete a failing test or loosen it to pass. A known gap is marked `#[ignore]` with a reason and logged.
- Do not rerun an unchanged passing test.
- Every run of a window or server has a time or tick limit.

## On GitHub

`.github/workflows/ci.yml` builds and tests the workspace on Windows and Linux for every push to `main` and every pull
request, and the client with `--features extras` as well. That covers `cargo test`, not parity.

**The parity harnesses run locally only.** `tools/parity.py` and `tools/test_*_parity.py` need the Beta jar, which must
never be downloaded or stored by a workflow. A green CI run therefore says nothing about parity: run the harnesses
before a merge and before a release tag.

A Rust test that needs something a runner lacks skips itself and prints a line that starts with `SKIPPED`. It must
still fail when the thing is there and the result is wrong. At present:

| Test | Needs |
|---|---|
| `load_real_beta_world_save` (core) | `MELON_BETA_WORLD`, a world folder that Beta saved |
| `pack_overrides_jar_and_falls_back` (client), second half | a graphics card; a software one counts |

## User checklist

Visible changes: capture ours and the real game, Read both images, compare (docs/PARITY_LOOP.md). Optionally add up to 5 yes/no items to
"Waiting on user" in `PROGRESS.md`, with the command to run. Keep working while waiting.
A reported problem is fixed before the next phase gate.
