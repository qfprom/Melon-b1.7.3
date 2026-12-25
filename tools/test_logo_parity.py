"""The logo at the start of the game, the real client's (hidden, see visual_parity.py) against ours, pixel by pixel.

    python tools/test_logo_parity.py

With and without a texture pack, in several sizes and scales. The pictures stay below .local/logo/. Exits with 1 on a
difference."""
import io, os, subprocess, sys, zipfile
import numpy as np
from PIL import Image
from oracle_lib import ROOT
import visual_parity as visual

WORK = os.path.join(ROOT, ".local", "logo")
PROBE = os.path.join(ROOT, "target", "release", "examples", "logo_probe.exe" if os.name == "nt" else "logo_probe")


def drawing(side, alpha):
    """A picture of our own whose corners, edges and rows can be told apart, on a red ground."""
    y, x = np.mgrid[0:side, 0:side]
    rgba = np.stack([x * 255 // (side - 1), y * 255 // (side - 1), (x ^ y) % 256, np.full_like(x, 255)], axis=-1).astype(np.uint8)
    rgba[0, 0] = (200, 40, 30, 255)
    if alpha:
        rgba[side // 4:side // 2, :, 3] = 0
        rgba[side // 2:side * 3 // 4, :, 3] = 128
    out = io.BytesIO()
    Image.fromarray(rgba, "RGBA").save(out, "PNG")
    return out.getvalue()


PACKS = {
    "Fine.zip": {"title/mojang.png": drawing(512, False)},
    "Small.zip": {"title/mojang.png": drawing(64, False)},
    "Clear.zip": {"title/mojang.png": drawing(256, True)},
    "Other.zip": {"pack.txt": b"no logo in here"},
    "Broken.zip": None,
}
CASES = [
    ("plain", (854, 480), {}),
    ("plain_small", (320, 240), {}),
    ("plain_tiny", (200, 150), {}),
    ("plain_odd", (1001, 703), {}),
    ("plain_scale1", (854, 480), {"guiScale": 1}),
    ("plain_scale3", (1280, 800), {"guiScale": 3}),
    ("glasses", (854, 480), {"anaglyph3d": "true"}),
    ("pack_fine", (854, 480), {"skin": "Fine.zip"}),
    ("pack_fine_scale1", (854, 480), {"skin": "Fine.zip", "guiScale": 1}),
    ("pack_small", (854, 480), {"skin": "Small.zip"}),
    ("pack_clear", (854, 480), {"skin": "Clear.zip"}),
    ("pack_glasses", (854, 480), {"skin": "Fine.zip", "anaglyph3d": "true"}),
    ("pack_without_logo", (854, 480), {"skin": "Other.zip"}),
    ("pack_broken", (854, 480), {"skin": "Broken.zip"}),
    ("pack_gone", (854, 480), {"skin": "Gone.zip"}),
]


def home(name, side, options):
    folder = os.path.join(WORK, name, side)
    visual.fresh_home(folder, options)
    packs = os.path.join(folder, "texturepacks")
    os.makedirs(packs)
    for pack, files in PACKS.items():
        with zipfile.ZipFile(os.path.join(packs, pack), "w") if files else open(os.path.join(packs, pack), "wb") as z:
            if files:
                for path, content in files.items():
                    z.writestr(path, content)
            else:
                z.write(b"not a zip")
    return folder


def main():
    visual.build()
    subprocess.run(["cargo", "build", "--release", "-q", "-p", "melon-client", "--example", "logo_probe"], cwd=ROOT, check=True, timeout=3600)
    failed = 0
    for name, size, options in CASES:
        jar, ours = (os.path.join(WORK, name, f"{side}.png") for side in ("jar", "ours"))
        for old in (jar, ours):
            if os.path.exists(old):
                os.remove(old)
        game = visual.RealGame(home(name, "jar_home", options), size, 120, [f"-Dcapture.logo={jar}"])
        game.quit()
        subprocess.run([PROBE, home(name, "our_home", options), str(size[0]), str(size[1]), ours], cwd=ROOT, check=True, timeout=120)
        a, b = (np.asarray(Image.open(p).convert("RGB")).astype(int) for p in (jar, ours))
        apart = np.abs(a - b).max(axis=2)
        colors = len(np.unique(a.reshape(-1, 3), axis=0))
        good = not apart.any()
        failed += not good
        print(f"{'ok  ' if good else 'FAIL'} {name}: {int((apart > 0).sum())} pixels differ, by up to {apart.max()}; {colors} colors", flush=True)
    print(f"{len(CASES)} pictures, {failed} failed")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
