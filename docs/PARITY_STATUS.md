# Parity Status

Status legend: `NOT INVESTIGATED`, `INVESTIGATING`, `DOCUMENTED`, `IMPLEMENTING`, `IMPLEMENTED`, `TESTING`, `VERIFIED`, `BLOCKED`, `KNOWN DIFFERENCE`.

## Overall (2026-12-15)
- Reference identified: **YES** (Beta 1.7.3 Prism library jar, SHA-256 recorded)
- Rust workspace compiles: **YES** (`cargo check --workspace` passes)
- Gameplay parity: **NO** (no systems implemented)

## Subsystem ledger

| Subsystem | Status | Evidence | Notes |
|---|---|---|---|
| Reference discovery / inventory | IMPLEMENTED | `docs/REFERENCE_BUILD.md`, `docs/reference/index/class_inventory.json` | Need deeper signature/constant indexing |
| Class mapping ledger | IMPLEMENTING | `docs/reference/CLASS_MAPPING.md` | 0 mapped, 3 indexed named classes |
| Workspace/build foundation | IMPLEMENTED | `Cargo.toml`, `crates/*`, `cargo check` | Minimal skeleton only |
| Rendering | NOT INVESTIGATED | - | - |
| World generation | NOT INVESTIGATED | - | - |
| Chunks/world storage | NOT INVESTIGATED | - | - |
| Lighting | NOT INVESTIGATED | - | - |
| Physics/collision | NOT INVESTIGATED | - | - |
| Blocks/items | NOT INVESTIGATED | - | - |
| Inventory/crafting/furnace | NOT INVESTIGATED | - | - |
| Entities/AI | NOT INVESTIGATED | - | - |
| Redstone/pistons | NOT INVESTIGATED | - | - |
| Fluids | NOT INVESTIGATED | - | - |
| Networking/protocol | NOT INVESTIGATED | - | - |
| Dedicated server | NOT INVESTIGATED | - | - |
| Persistence (Beta format) | NOT INVESTIGATED | - | - |
| GUI | NOT INVESTIGATED | - | - |
| Audio | NOT INVESTIGATED | - | - |

## Class mapping summary
- Total reference classes: 747
- Verified mappings: 0
- Implemented mappings: 0
- Indexed named classes: 3
- Not reviewed: 744

