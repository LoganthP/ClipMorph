"""Derives the platform icon set and installer artwork from branding/.

The supplied files in branding/ are never modified. Two things are cleaned up on the way:
  * clipmorph-icon.png has no transparency, so the icon gets the rounded corners of the SVG mark;
  * the installer bitmaps were flattened with black icon corners, so the icon is redrawn in place.

Usage: pip install pillow && python scripts/prepare-branding.py && npx tauri icon build/icon-source.png
"""
from pathlib import Path
from PIL import Image, ImageDraw, ImageEnhance

root = Path(__file__).resolve().parent.parent
brand, icons = root / "branding", root / "src-tauri" / "icons"
icons.mkdir(parents=True, exist_ok=True)
(root / "build").mkdir(exist_ok=True)


def rounded(size: int) -> Image.Image:
    src = Image.open(brand / "clipmorph-icon.png").convert("RGBA")
    mask = Image.new("L", (src.width * 2, src.height * 2), 0)
    # 220/1024 is the corner radius of clipmorph-mark.svg.
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, mask.width - 1, mask.height - 1), radius=440, fill=255)
    src.putalpha(mask.resize(src.size, Image.LANCZOS))
    return src.resize((size, size), Image.LANCZOS)


rounded(1024).save(root / "build" / "icon-source.png")

# Tray: full colour while capturing, greyed out with a coral pause mark otherwise.
rounded(64).save(icons / "tray-active.png")
idle = rounded(64)
alpha = idle.getchannel("A")
idle = ImageEnhance.Brightness(ImageEnhance.Color(idle.convert("RGB")).enhance(0.12)).enhance(0.85).convert("RGBA")
idle.putalpha(alpha)
d = ImageDraw.Draw(idle)
d.ellipse((34, 34, 63, 63), fill="#E98F72")
d.rectangle((43, 42, 46, 55), fill="#FFFFFF")
d.rectangle((51, 42, 54, 55), fill="#FFFFFF")
idle.save(icons / "tray-idle.png")


def replace_icon(name: str, x: int, y: int, size: int) -> None:
    """Redraws the icon in place with real transparency, over the bitmap's own background."""
    im = Image.open(brand / name).convert("RGB")
    draw = ImageDraw.Draw(im)
    for row in range(y - 1, y + size + 1):
        draw.line((x - 1, row, x + size, row), fill=im.getpixel((1, row)))
    icon = rounded(size)
    im.paste(icon, (x, y), icon)
    im.save(icons / name)


replace_icon("installer-header.bmp", 5, 7, 42)
replace_icon("installer-sidebar.bmp", 41, 35, 82)
