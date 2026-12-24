# Parity loop (the main work mode)

The target is 1:1 parity with the real Beta 1.7.3 Java client. The agent verifies everything itself.
**Never stop to wait for the user.** The user does not run checklists. You do, against the real game.

## You are allowed and expected to

- Launch the real game: `Start-Process "C:\Users\liqui\AppData\Local\Programs\PrismLauncher\prismlauncher.exe" -ArgumentList "-l","b1.7.3"`.
  The game window is the `javaw` process titled `*b1.7.3*`. If Prism hangs on an auto-update, kill `prismlauncher` and retry once.
- Launch our client: `target/debug/melon-client.exe` (build first). Always with a deadline, and kill it afterwards.
- Capture either window: `powershell -File tools/grab.ps1 -ProcName <javaw|melon-client> -TitleLike <*b1.7.3*|*Melon*> -Out <png> -DeadlineSec 45 [-Start <exe>]`.
- **Look at the PNGs with the Read tool and judge them yourself.** That is the job. Also run the numbers:
  `python tools/parity/compare.py beta.png ours.png <prefix>`, then Read `<prefix>_side.png`.
- Drive both games with input automation (PowerShell `SendKeys`, `user32 SetCursorPos` + `mouse_event`):
  click menu buttons, press Esc/E/T/F3, walk, mine. Do the same inputs in both, then capture both.
- Inspect the jar for exact values: `javap -c -p -classpath <jar> <class>` (jar path in `docs/REFERENCE_BUILD.md`).
  Use behaviour and constants. Do not copy code.
- Read Beta's own save files with our NBT/region code to compare worlds byte for byte.

## Same-scene comparisons (in-world)

1. Create a world in real Beta (seed fixed, e.g. 404), walk to a spot, save and quit.
   Saves are in `...\instances\b1.7.3\minecraft\saves\<name>`.
2. Copy that save to `<dir>/saves/<name>` and start our client with `--dir <dir> --world <name>`, with `<dir>` below `.local/`.
   It loads at the same player position, yaw and pitch.
3. Capture both at the same moment of the day (or freeze the time). Compare terrain, lighting, fog, sky, HUD, hand.
4. For worldgen: generate the same seed in both and diff the region files chunk by chunk (block IDs, metadata, light).

## The loop (repeat until nothing differs)

1. Pick ONE screen or system: title menu, then options, singleplayer world select, create world, loading screen,
   in-game HUD (hotbar, hearts, crosshair), inventory (E), crafting table, furnace, chest, pause (Esc), chat (T),
   death screen, then the world view (terrain, textures, lighting, fog, sky, clouds, sun/moon, water, held item),
   mobs, particles, audio events, then gameplay (movement speed, jump, mining times, drops, recipes, fluids,
   redstone, pistons, weather, Nether), then multiplayer protocol against the real server jar.
2. Capture Beta and ours in the same state. Read both images. List each visible difference concretely
   (position in px, size, colour, text, missing element).
3. Fix the biggest difference. Rebuild. Recapture. Read again. Repeat until that screen matches
   (the side-by-side looks the same and compare.py's worst cell is mostly from dynamic content like the splash or the panorama).
4. Add a focused test for any logic (layout maths, values from the jar). Run `cargo test --workspace`.
5. Commit and push (`git push origin main`). Record what still differs in `docs/KNOWN_DIFFERENCES.md`.
6. Next screen or system. Never end the turn between iterations.

## Gates are agent-run

- P1/P2/P3 "user plays" gates: run them yourself with scripted input on both clients and compare captures.
  Two-client gate: start `melon-server` with a tick limit and connect two `melon-client` instances (or the real
  Beta client) to it, capture both windows, and check that each sees the other's block changes.
- A gate passes when the comparison shows no difference you can still fix. Write the evidence (image paths,
  compare.py numbers, test names) into `docs/P4_PARITY_REPORT.md`.

## Do not

- Stop and report "blocked on user". Nothing here needs the user.
- Pad the work with tiny unrelated commits (more /give names, chat commands) instead of visible parity.
- Judge parity from tests alone when there is a screen to look at.
