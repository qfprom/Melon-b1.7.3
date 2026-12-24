# Performance

The core has a benchmark without a window:

```powershell
cargo run --release -p melon-core --example perf_bench -- [scenario ...] [--runs N] [--ticks N]
```

Scenarios: `gen`, `fill`, `save`, `idle`, `walk`, `fly`, `nether`, `stream`. All but `stream` do the same work every time and
print `hash=`, a digest of what they produced. A change that is only about speed must not change it. Take the best of several
runs, and run old and new code one after the other on the same PC. The counts (`allocs`, `cells`) do not depend on load.

| Change | Before | After | Commit |
|---|---:|---:|---|
| Writing a chunk for the first time | 1.28 ms | 0.57 ms | `55e379b` |
| Writing it again | 1.21 ms | 0.38 ms | `55e379b` |

Both are the best of five runs on a busy PC. Frame times of the client have not been written down yet.
