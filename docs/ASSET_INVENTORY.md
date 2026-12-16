# Assets

- Project branding: `assets/branding/melon.webp`.
- Reference jar: textures, font, GUI, language file, splashes (87 non-class resources).
- Instance `minecraft/resources/`: sounds and music.

Policy: load Mojang assets from the user's install at runtime. Do not commit them.
`crates/client/assets/` currently holds committed copies; C3 removes them.
