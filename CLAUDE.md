# Melon b1.7.3: agent entry point

Read in this order, then work: `docs/AGENT_WORKFLOW.md` (how to work, short), `docs/PROGRESS.md` (where you are),
`docs/ROADMAP.md` (what is next), `docs/TESTING_STRATEGY.md` (when to test). `GOAL.md` is the mission. Open other docs only when a task needs them.

Commit attribution is mandatory:

@ATTRIBUTION.md

## Working rules

1. **Playable first, then accuracy, then parity.** Mostly parity is the target. 1:1 is not required.
2. Do the next unchecked chunk in `ROADMAP.md`. Do not jump ahead or start parity work early.
3. Use real Beta values (IDs, constants, recipes) when you first write a feature. Do not chase byte-identical output.
4. You cannot see images reliably. Never judge a screenshot yourself. Put visual and feel checks in the chunk's user checklist.
5. Test only at chunk end and phase gates (see `TESTING_STRATEGY.md`).
6. Two failed fix attempts on a non-blocking mismatch: log it in `docs/KNOWN_DIFFERENCES.md` and move on.
7. Never launch a window or server without a time or tick limit. It will hang your session.
8. Commit at the end of each chunk. Never force-push or rewrite history.
9. After each chunk, update `PROGRESS.md` (under 60 lines) and tick the box in `ROADMAP.md`. Update other docs at phase gates only.
10. Decompiled code is a reference for behavior. Do not copy or line-translate it. Do not commit Mojang assets or code.
11. Do not stop to ask about ordinary engineering choices. Do not wait for the user's checklist reply to continue.
