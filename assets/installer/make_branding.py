"""Windows branding assets, generated from the one icon the app already ships.

One-shot tool, run by hand; it is not part of `cargo build`:

    comfyui/venv/Scripts/python.exe assets/installer/make_branding.py

Outputs next to this file:
    ../living-voices.ico        multi-size exe/installer icon
    wizard-large.bmp            164x314  Inno WizardImageFile
    wizard-small.bmp            58x58    Inno WizardSmallImageFile
    header.bmp                  150x57   NSIS header image
"""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).parent
ASSETS = HERE.parent
ICON = ASSETS / "living-voices.png"

# src/ui/theme.rs
BG_DEEPEST = (0x12, 0x10, 0x0E)
GOLD = (0xE3, 0xB5, 0x62)
BRONZE = (0xA5, 0x75, 0x4A)
BRONZE_DIM = (0x45, 0x33, 0x26)
TEXT_MUTED = (0x9A, 0x90, 0x82)
TEXT_DIM = (0x6B, 0x63, 0x58)

SERIF = "C:/Windows/Fonts/georgiab.ttf"
SANS = "C:/Windows/Fonts/segoeui.ttf"
SANS_SEMIBOLD = "C:/Windows/Fonts/seguisb.ttf"

SCALE = 4


def font(path: str, size: int) -> ImageFont.FreeTypeFont:
    return ImageFont.truetype(path, size * SCALE)


def centred(draw: ImageDraw.ImageDraw, y: int, text: str, face, fill, width: int) -> int:
    left, top, right, bottom = draw.textbbox((0, 0), text, font=face)
    draw.text(((width - (right - left)) // 2 - left, y - top), text, font=face, fill=fill)
    return y + (bottom - top)


def paste_icon(canvas: Image.Image, box: tuple[int, int, int, int]) -> None:
    icon = Image.open(ICON).convert("RGBA")
    x, y, size, _ = box
    canvas.alpha_composite(icon.resize((size, size), Image.LANCZOS), (x, y))


def panel(width: int, height: int) -> Image.Image:
    return Image.new("RGBA", (width * SCALE, height * SCALE), BG_DEEPEST + (255,))


def save_bmp(image: Image.Image, name: str) -> None:
    flat = Image.new("RGB", image.size, BG_DEEPEST)
    flat.paste(image, mask=image.split()[3])
    flat.save(HERE / name)


def wizard_large() -> None:
    width, height = 164, 314
    canvas = panel(width, height)
    draw = ImageDraw.Draw(canvas)

    paste_icon(canvas, (52 * SCALE, 26 * SCALE, 60 * SCALE, 60 * SCALE))

    rule_y = 104 * SCALE
    draw.line(
        [(34 * SCALE, rule_y), (130 * SCALE, rule_y)], fill=BRONZE_DIM, width=SCALE
    )

    title = font(SERIF, 20)
    tagline = font(SANS, 10)
    footnote = font(SANS, 8)

    y = centred(draw, 120 * SCALE, "Living", title, GOLD, width * SCALE)
    y = centred(draw, y + 2 * SCALE, "Voices", title, GOLD, width * SCALE)
    centred(draw, y + 10 * SCALE, "local-first roleplay", tagline, TEXT_MUTED, width * SCALE)
    centred(draw, 268 * SCALE, "your stories stay on your machine", footnote, TEXT_DIM, width * SCALE)

    save_bmp(canvas.resize((width, height), Image.LANCZOS), "wizard-large.bmp")


def wizard_small() -> None:
    size = 58
    canvas = panel(size, size)
    paste_icon(canvas, (5 * SCALE, 5 * SCALE, 48 * SCALE, 48 * SCALE))
    save_bmp(canvas.resize((size, size), Image.LANCZOS), "wizard-small.bmp")


def header() -> None:
    width, height = 150, 57
    canvas = panel(width, height)
    draw = ImageDraw.Draw(canvas)

    paste_icon(canvas, (6 * SCALE, 9 * SCALE, 38 * SCALE, 38 * SCALE))

    title = font(SERIF, 11)
    tagline = font(SANS, 6)

    draw.text((50 * SCALE, 14 * SCALE), "Living Voices", font=title, fill=GOLD)
    draw.text((50 * SCALE, 32 * SCALE), "local-first roleplay", font=tagline, fill=TEXT_MUTED)

    save_bmp(canvas.resize((width, height), Image.LANCZOS), "header.bmp")


def ico() -> None:
    icon = Image.open(ICON).convert("RGBA")
    icon.save(
        ASSETS / "living-voices.ico",
        sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
    )


if __name__ == "__main__":
    ico()
    wizard_large()
    wizard_small()
    header()
    for name in ("living-voices.ico", "wizard-large.bmp", "wizard-small.bmp", "header.bmp"):
        target = HERE / name if name.endswith(".bmp") else ASSETS / name
        print(f"{target.relative_to(ASSETS.parent)}: {target.stat().st_size} bytes")
