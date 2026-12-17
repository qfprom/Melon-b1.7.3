# Melon b1.7.3: agent entry point

Read in this order, then work: `docs/HARNESS_METHOD.md` (build jar-oracle harnesses first; Block class is `uu`: `m` list, `bn` id, `bo` hardness, `q` opacity, `s` light), `docs/PARITY_LOOP.md` (the main work mode), `docs/AGENT_WORKFLOW.md` (how to work, short), `docs/PROGRESS.md` (where you are),
`docs/ROADMAP.md` (what is next), `docs/TESTING_STRATEGY.md` (when to test). `GOAL.md` is the mission. Open other docs only when a task needs them.

Commit attribution is mandatory:

@ATTRIBUTION.md

## Working rules

1. **Target is 1:1 parity with the real Beta 1.7.3 client**, verified by comparing against the running Java game (`docs/PARITY_LOOP.md`).
2. Missing features: next unchecked chunk in `ROADMAP.md`. Existing features: run the parity loop on them now.
3. Use exact Beta values (from the jar via `javap`, or measured from the running game).
4. Capture screenshots of both games with `tools/grab.ps1`, open them with the Read tool, and judge them yourself. Back it with `tools/parity/compare.py`.
5. Test only at chunk end and phase gates (see `TESTING_STRATEGY.md`).
6. Three failed fix attempts on one mismatch: log it in `docs/KNOWN_DIFFERENCES.md`, move on, and come back later.
7. Never launch a window or server without a time or tick limit. It will hang your session.
8. Commit at the end of each chunk. Never force-push or rewrite history.
9. After each chunk, update `PROGRESS.md` (under 60 lines) and tick the box in `ROADMAP.md`. Update other docs at phase gates only.
10. Decompiled code is a reference for behavior. Do not copy or line-translate it. Do not commit Mojang assets or code.
11. Never stop to ask or wait for the user. Gates are run by you (see `docs/PARITY_LOOP.md`). Never end the turn to report status.
