#!/usr/bin/env python3
"""gen_pwa_icons.py — generates the PWA icon set (plan §1.1 assets/icons/).

Renders a hand-drawn cross + dove mark on the #4338ca theme color with PIL:
- icon-192.png            192x192   (any + maskable-safe simple bg)
- icon-512.png            512x512
- icon-maskable-512.png   512x512   full-bleed background, art inside the
                                    80% maskable safe zone

Run from the repo root:  python3 scripts/gen_pwa_icons.py
Regenerates crates/stmary-web/assets/icons/*.png deterministically.
"""

from pathlib import Path
from PIL import Image, ImageDraw

THEME = (67, 56, 202)      # #4338ca — manifest theme_color
THEME_LIGHT = (99, 102, 241)  # #6366f1 — gradient top
GOLD = (245, 194, 66)      # #f5c242 — the cross
WHITE = (255, 255, 255)
OUT_DIR = Path(__file__).resolve().parent.parent / "crates/stmary-web/assets/icons"


def gradient_background(size: int) -> Image:
    """Vertical #6366f1 → #4338ca gradient (theme identity)."""
    image = Image.new("RGB", (size, size))
    for y in range(size):
        t = y / max(size - 1, 1)
        color = tuple(round(a + (b - a) * t) for a, b in zip(THEME_LIGHT, THEME))
        for x in range(size):
            image.putpixel((x, y), color)
    return image


def draw_cross(draw: ImageDraw.ImageDraw, s: float, c: float) -> None:
    """A rounded Coptic-style cross centered at (c, c)."""
    bar = 0.11 * s          # bar thickness
    vertical = 0.64 * s     # total vertical extent
    horizontal = 0.5 * s    # total horizontal extent
    # Vertical bar
    draw.rounded_rectangle(
        (c - bar / 2, c - vertical / 2, c + bar / 2, c + vertical / 2),
        radius=bar / 2, fill=GOLD,
    )
    # Horizontal bar (slightly above center — Coptic proportion)
    cy = c - 0.13 * s
    draw.rounded_rectangle(
        (c - horizontal / 2, cy - bar / 2, c + horizontal / 2, cy + bar / 2),
        radius=bar / 2, fill=GOLD,
    )


def draw_dove(draw: ImageDraw.ImageDraw, s: float) -> None:
    """A simple white dove perched over the cross's horizontal bar."""
    # Body (ellipse) — sits above the horizontal bar.
    draw.ellipse((0.36 * s, 0.30 * s, 0.62 * s, 0.44 * s), fill=WHITE)
    # Head + beak (points right = "movement").
    draw.ellipse((0.58 * s, 0.26 * s, 0.70 * s, 0.36 * s), fill=WHITE)
    draw.polygon(
        [(0.70 * s, 0.295 * s), (0.76 * s, 0.315 * s), (0.70 * s, 0.335 * s)],
        fill=GOLD,
    )
    # Raised wing (polygon sweeping up-left).
    draw.polygon(
        [
            (0.60 * s, 0.33 * s),
            (0.44 * s, 0.14 * s),
            (0.38 * s, 0.16 * s),
            (0.50 * s, 0.34 * s),
        ],
        fill=WHITE,
    )
    # Tail (triangle to the left).
    draw.polygon(
        [
            (0.38 * s, 0.32 * s),
            (0.26 * s, 0.28 * s),
            (0.34 * s, 0.42 * s),
        ],
        fill=WHITE,
    )


def render(size: int, maskable: bool) -> Image:
    image = gradient_background(size)
    draw = ImageDraw.Draw(image)
    # Maskable icons keep all art inside the inner 80% safe zone.
    scale = size * (0.8 if maskable else 1.0)
    offset = (size - scale) / 2
    # Local coordinates: build the art on a transparent tile at 'scale',
    # then paste it inside the safe zone.
    art = Image.new("RGBA", (int(scale), int(scale)), (0, 0, 0, 0))
    art_draw = ImageDraw.Draw(art)
    s = scale
    c = s / 2
    draw_cross(art_draw, s, c)
    draw_dove(art_draw, s)
    image.paste(art, (int(offset), int(offset)), art)
    return image


def main() -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    for name, size, maskable in [
        ("icon-192.png", 192, False),
        ("icon-512.png", 512, False),
        ("icon-maskable-512.png", 512, True),
    ]:
        path = OUT_DIR / name
        render(size, maskable).save(path, "PNG", optimize=True)
        print(f"wrote {path} ({size}x{size}, maskable={maskable})")


if __name__ == "__main__":
    main()
