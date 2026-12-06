import json
import sys
from pathlib import Path

from PIL import Image, ImageFilter

HERE = Path(__file__).resolve().parent
SPRITES = HERE.parent / "assets" / "robot"
PALETTE = json.loads((HERE / "palette.json").read_text())
POSES = {
    "asleep": "muted",
    "thinking": "pending",
    "waving": "accent",
    "working": "accent",
    "shrugging": "warning",
    "alarmed": "error",
    "cheering": "success",
}
THEMES = ("light", "dark")
LARGE = 1.0
ACTUAL = 72
GAP = 16
GLOW_SHARE = 1 / 72
GLOW_ALPHA = 0.55


def colour(hex_colour):
    value = hex_colour.lstrip("#")
    return tuple(int(value[at : at + 2], 16) for at in (0, 2, 4))


def tinted(mask, tone):
    alpha = mask.getchannel("A")
    flat = Image.new("RGBA", mask.size, (*tone, 255))
    flat.putalpha(alpha)
    halo = Image.new("RGBA", mask.size, (*tone, 255))
    halo.putalpha(
        alpha.filter(ImageFilter.GaussianBlur(mask.width * GLOW_SHARE)).point(
            lambda level: int(level * GLOW_ALPHA)
        )
    )
    return Image.alpha_composite(halo, flat)


def figure(name, theme):
    body = Image.open(SPRITES / f"{name}.webp").convert("RGBA")
    mask = Image.open(SPRITES / f"{name}.light.webp").convert("RGBA")
    return Image.alpha_composite(body, tinted(mask, colour(PALETTE["tones"][POSES[name]][theme])))


def main():
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE.parent / "docs" / "robot.png"
    names = [name for name in POSES if (SPRITES / f"{name}.webp").exists()]
    large = int(Image.open(SPRITES / f"{names[0]}.webp").width * LARGE)
    band = GAP + large + GAP + ACTUAL + GAP
    sheet = Image.new("RGB", (GAP + len(names) * (large + GAP), band * len(THEMES)))
    for row, theme in enumerate(THEMES):
        top = row * band
        sheet.paste(colour(PALETTE["backgrounds"][theme]), (0, top, sheet.width, top + band))
        for column, name in enumerate(names):
            drawn = figure(name, theme)
            left = GAP + column * (large + GAP)
            big = drawn.resize((large, large), Image.LANCZOS)
            small = drawn.resize((ACTUAL, ACTUAL), Image.LANCZOS)
            sheet.paste(big, (left, top + GAP), big)
            sheet.paste(small, (left + (large - ACTUAL) // 2, top + GAP + large + GAP), small)
    sheet.save(out)
    print(out)


main()
