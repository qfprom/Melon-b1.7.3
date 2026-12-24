# Contributing

Melon is an independent Rust version of Minecraft Beta 1.7.3. The target is the real game, its bugs included.

## Build

Stable Rust, on Windows or Linux. Linux also needs `libasound2-dev` and `pkg-config`.

```
cargo build --workspace
cargo test --workspace
cargo run -p melon-client
```

The client reads textures from your own copy of Beta 1.7.3. It looks in Prism Launcher's folders on Windows. Anywhere
else, name them:

| Variable | Points to | Used by |
|---|---|---|
| `MELON_BETA_JAR` | the Beta 1.7.3 client jar | client, harnesses |
| `MELON_BETA_RESOURCES` | the `resources` folder with the sounds | client, sound harness |
| `MELON_BETA_WORLD` | a world folder that Beta saved | one test in `melon-core` |

A test that needs something your PC does not have prints a line that starts with `SKIPPED`.

## Parity harnesses

A harness gives the same inputs to the real game and to Melon, and any difference in the results is a failure. It has
three parts: a small Java program that calls the classes in the jar (`tools/oracle/`), a Rust example that does the
same with our code (`crates/*/examples/*_probe.rs`), and a Python script that makes the cases and compares
(`tools/test_*_parity.py`).

```
python tools/parity.py --list
python tools/parity.py recipes smelting
```

They need Python, a JDK and the jar, so they do not run on GitHub. Run those of the area you changed and put the
results into the pull request. [`docs/HARNESS_METHOD.md`](docs/HARNESS_METHOD.md) explains how to write one.

## Rules

- **No Mojang code or assets.** Decompiled code shows what the game does; do not copy it or translate it line by line.
  Never commit the jar, textures, sounds or language files.
- **Our own additions go behind the `extras` feature** of `melon-client`, which is off by default. Without it the
  client is Beta. See [`docs/EXTRAS.md`](docs/EXTRAS.md).
- Do not run `rustfmt` over existing files. The code is not formatted with it, and the change would hide yours.
