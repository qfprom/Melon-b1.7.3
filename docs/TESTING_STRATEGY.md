# Testing strategy

Goal: the fewest test cycles that still catch breakage.

| When | Run |
|---|---|
| While writing a chunk | `cargo check -p <crate>` only |
| End of a chunk | tests for the touched modules, e.g. `cargo test -p melon-core physics`, plus `--smoke` |
| Phase gate | `cargo test --workspace`, then the agent plays both clients with scripted input and compares captures (docs/PARITY_LOOP.md) |
| P4 only | jar comparisons and PIL measurements |

- Write tests for game logic (physics, inventory, recipes, saves). Skip tests for GUI layout and drawing.
- A few focused tests per chunk. No new harnesses before P4.
- Never delete a failing test or loosen it to pass. A known gap is marked `#[ignore]` with a reason and logged.
- Do not rerun an unchanged passing test.
- Every run of a window or server has a time or tick limit.

## User checklist

Visible changes: capture ours and the real game, Read both images, compare (docs/PARITY_LOOP.md). Optionally add up to 5 yes/no items to
"Waiting on user" in `PROGRESS.md`, with the command to run. Keep working while waiting.
A reported problem is fixed before the next phase gate.
