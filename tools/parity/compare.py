"""Compare a Melon screenshot with a real Beta 1.7.3 screenshot.

Usage (from Bash, where `python` has PIL):
    python tools/parity/compare.py beta.png ours.png out_prefix

Writes:
    <out_prefix>_side.png   both frames side by side, scaled to the same client size
    <out_prefix>_diff.png   per-pixel absolute difference (brighter = more different)
    <out_prefix>_grid.txt   mean difference per cell of an 8x6 grid, worst cells first
Prints one summary line: overall mean abs diff (0-255) and the worst grid cell.

Both captures include the window title bar; it is cropped with --title (default 38 px at 100% scale; use
the value that matches your capture). Frames are resized to the Beta client size before diffing, so
layout proportions matter, not absolute pixels.
"""
import sys
from PIL import Image, ImageChops

def load(path, title):
    im = Image.open(path).convert("RGB")
    return im.crop((0, title, im.width, im.height))

def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    title = 38
    for a in sys.argv[1:]:
        if a.startswith("--title="):
            title = int(a.split("=", 1)[1])
    beta_p, ours_p, prefix = args
    beta = load(beta_p, title)
    ours = load(ours_p, title).resize(beta.size, Image.NEAREST)
    side = Image.new("RGB", (beta.width * 2 + 8, beta.height), (255, 0, 255))
    side.paste(beta, (0, 0)); side.paste(ours, (beta.width + 8, 0))
    side.save(prefix + "_side.png")
    diff = ImageChops.difference(beta, ours)
    diff.save(prefix + "_diff.png")
    gx, gy = 8, 6
    cw, ch = beta.width // gx, beta.height // gy
    cells = []
    for j in range(gy):
        for i in range(gx):
            box = diff.crop((i * cw, j * ch, (i + 1) * cw, (j + 1) * ch)).convert("L")
            h = box.histogram(); n = sum(h)
            cells.append((sum(k * v for k, v in enumerate(h)) / max(n, 1), i, j))
    cells.sort(reverse=True)
    with open(prefix + "_grid.txt", "w") as f:
        for m, i, j in cells:
            f.write(f"cell x{i} y{j}: mean diff {m:.1f}\n")
    g = diff.convert("L").histogram(); n = sum(g)
    overall = sum(k * v for k, v in enumerate(g)) / max(n, 1)
    m, i, j = cells[0]
    print(f"overall_mean_diff={overall:.1f} worst_cell=x{i},y{j} ({m:.1f})")

if __name__ == "__main__":
    main()
