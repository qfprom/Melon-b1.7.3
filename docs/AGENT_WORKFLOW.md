# Agent workflow

How to work in this repo with the least wasted effort. Read this after `CLAUDE.md`, before the first edit.

## Start (once)

1. `git status --short` and `git log --oneline -8`. **Trust git over PROGRESS.md.** Chunks were landing
   without their checkboxes being ticked, so the docs were stale.
2. Read `docs/PROGRESS.md` (state, next chunk, checklist) and the next unchecked item in `docs/ROADMAP.md`.
3. Check the chunk's "Done" criterion against the tests that exist (`grep -rn "fn <name>" crates`).
4. Run `cargo test --workspace` once. Record the baseline. Do not rerun unchanged passing tests.

## Per chunk loop

1. Pick the smallest unchecked chunk or gap with a testable check. Do not start a new chunk while one is half-written.
2. Write the change. Prefer one function or one module per commit.
3. Add 1–3 focused tests. Test game logic (physics, lighting, fluids, crafting, saves, math). Skip GUI layout unless it is pure math.
4. Run the module's tests: `cargo test -p melon-core <module>` or `cargo test -p melon-client`.
5. Run `cargo test --workspace` before committing.
6. Update `docs/PROGRESS.md` (keep it under 60 lines) and tick `docs/ROADMAP.md` only if the Done criterion is met.
7. Commit and push in one step:
   ```
   git add <files>
   git commit -q -F - <<'EOF'
   <Chunk>: <one-line what and why>

   <optional 1-3 lines of detail>

   Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>
   EOF
   git push origin main
   ```
8. Go straight to the next item. Do not send status updates between steps. The final message says what changed, what was verified, and what is still open.

## Editing tips (Windows, Git Bash, no Python on PATH for PowerShell)

- Use the Edit tool for small changes. For replacing a whole function, write the new text to a scratch file
  (`C:/Users/.../scratchpad/x.rs`), then splice with `head -n N file; cat new; tail -n +M file > tmp && cp tmp file`.
- `python` works from **Bash** (PIL 13 installed). `python3` and PowerShell `python` do not.
- Commit trailer is mandatory (see `ATTRIBUTION.md`). Never force-push.
- Changes to `docs/reference/index/signatures/*` are not yours. Do not commit them.

## Verifying rendering and parity

- Our window: `cargo build -p melon-client`, then run `target/debug/melon-client.exe` **with a time limit**
  (`timeout 12 ...` from Bash). Never launch a window without a limit.
- Screenshot a window with `tools/grab.ps1` (PowerShell, DPI-aware PrintWindow). Example:
  ```
  powershell -File tools/grab.ps1 -ProcName melon-client -TitleLike "*Melon*" -Out C:\...\ours.png -DeadlineSec 25 -Start C:\...\target\debug\melon-client.exe
  ```
  Then **open the PNG with the Read tool and look at it**. The user asked for this. Plain `CopyFromScreen`
  captures whatever is on top, so a terminal covered the frame and gave false statistics. Do not use it.
- Real Beta 1.7.3 via Prism: `Start-Process "C:\Users\liqui\AppData\Local\Programs\PrismLauncher\prismlauncher.exe" -ArgumentList "-l","b1.7.3"`,
  then `grab.ps1 -ProcName javaw -TitleLike "*b1.7.3*"`. Stop `javaw` and `prismlauncher` afterwards.
  Prism can get stuck on its own auto-update (it runs an installer). If no window appears in ~45 s, kill it and stop;
  do not wait longer. The fallback is to launch the Java command from the instance folder directly.
- Numbers (PIL) are a supplement, not a substitute for viewing the image.

## Known traps

- DPI: a capture that is not DPI-aware reads a scaled size and crops. `grab.ps1` calls `SetProcessDPIAware` for this reason.
- A build without `--features extras` overwrites the same `melon-client.exe`.
- The client reads and writes `%APPDATA%\.melon`, where the user's worlds are. In scripts always pass `--dir` with a folder
  below `.local/`.
- Parity harnesses share `.local/` of their worktree. Do not run two of the same kind there at once.

## Commit message style

Short subject that names the chunk and what changed (`C9: spread sky light into overhangs`).
Body: why, in 1–3 lines, and what was verified. No lists of files. Always end with the trailer.
