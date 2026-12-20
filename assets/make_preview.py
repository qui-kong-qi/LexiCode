"""Generate README/social assets for LexiCode.

Outputs:
  docs/images/social-preview.png  (1280x640, GitHub Social Preview / README banner)
  docs/images/demo.gif            (rotating real screenshots)

Usage (needs Pillow):
  python assets/make_preview.py
"""

from __future__ import annotations

import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parent.parent
IMAGES = ROOT / "docs" / "images"
FONTS = Path("C:/Windows/Fonts")


def font(name: str, size: int) -> ImageFont.FreeTypeFont:
    for candidate in (name, "msyh.ttc", "segoeuib.ttf", "arial.ttf"):
        path = FONTS / candidate
        if path.exists():
            try:
                return ImageFont.truetype(str(path), size)
            except OSError:
                continue
    return ImageFont.load_default()


def lerp(a: tuple[int, int, int], b: tuple[int, int, int], t: float) -> tuple[int, int, int]:
    return tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(3))  # type: ignore[return-value]


def make_social_preview() -> None:
    w, h = 1280, 640
    img = Image.new("RGB", (w, h), (11, 16, 32))
    draw = ImageDraw.Draw(img)

    # Vertical gradient background.
    for y in range(h):
        draw.line([(0, y), (w, y)], fill=lerp((11, 16, 32), (22, 30, 52), y / h))

    # Soft colour glows.
    glow = Image.new("RGB", (w, h), (0, 0, 0))
    gd = ImageDraw.Draw(glow)
    gd.ellipse((640, -260, 1280, 380), fill=(36, 52, 120))
    gd.ellipse((-220, 380, 420, 900), fill=(12, 74, 110))
    glow = glow.filter(ImageFilter.GaussianBlur(150))
    img = Image.blend(img, Image.blend(img, glow, 0.55), 0.55)
    draw = ImageDraw.Draw(img)

    # Left block: icon + title + copy.
    icon = Image.open(ASSETS / "lexicode-256.png").convert("RGBA")
    icon = icon.resize((132, 132), Image.LANCZOS)
    img.paste(icon, (72, 84), icon)

    title_font = font("segoeuib.ttf", 86)
    sub_font = font("msyhbd.ttc", 31)
    body_font = font("msyh.ttc", 22)
    chip_font = font("msyh.ttc", 20)
    link_font = font("segoeuib.ttf", 23)
    small_font = font("msyh.ttc", 19)

    draw.text((226, 78), "LexiCode", font=title_font, fill=(245, 248, 255))
    draw.text((230, 184), "AI 编程词典 · Windows 桌面取词翻译", font=sub_font, fill=(125, 211, 252))

    y = 262
    lines = [
        "选中任意应用里的标识符 / 单词 / 整句，按一下全局热键 Ctrl+Alt+D：",
        "拆解 camelCase / snake_case，按「编程语境」解释、翻译、朗读、收藏。",
        "DeepSeek / OpenAI 兼容接口 · 生词本 · CSV / Anki / TXT · TTS · UIA 取词",
    ]
    for line in lines:
        draw.text((74, y), line, font=body_font, fill=(186, 198, 218))
        y += 38

    chips = ["camelCase 拆分", "编程语境解释", "简洁 / 详解档位", "查询缓存", "托盘 · 自启 · 单实例"]
    cx, cy = 74, 404
    for text in chips:
        bbox = draw.textbbox((0, 0), text, font=chip_font)
        cw = bbox[2] - bbox[0] + 30
        draw.rounded_rectangle((cx, cy, cx + cw, cy + 40), radius=20, fill=(30, 41, 71), outline=(58, 78, 130), width=1)
        draw.text((cx + 15, cy + 8), text, font=chip_font, fill=(190, 205, 235))
        cx += cw + 12
        if cx > 640:
            cx, cy = 74, cy + 50

    draw.text((74, 566), "github.com/qui-kong-qi/LexiCode", font=link_font, fill=(125, 211, 252))
    draw.text((488, 570), "MIT · Rust + egui · Windows", font=small_font, fill=(140, 155, 180))

    # Right block: real app screenshot in a rounded card.
    shot = Image.open(IMAGES / "compact.png").convert("RGB")
    sw = 372
    sh = round(shot.height * sw / shot.width)
    shot = shot.resize((sw, sh), Image.LANCZOS)

    card = Image.new("RGBA", (sw + 24, sh + 24), (0, 0, 0, 0))
    cd = ImageDraw.Draw(card)
    cd.rounded_rectangle((0, 0, sw + 23, sh + 23), radius=26, fill=(20, 25, 40, 255), outline=(63, 78, 116, 255), width=2)
    card.paste(shot, (12, 12), Image.new("L", (sw, sh), 255).point(lambda _: 255))

    # Rounded mask for the screenshot corners.
    mask = Image.new("L", (sw, sh), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, sw - 1, sh - 1), radius=18, fill=255)
    rounded_shot = Image.new("RGB", (sw, sh), (20, 25, 40))
    rounded_shot.paste(shot, (0, 0), mask)
    card.paste(rounded_shot, (12, 12))

    shadow = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    ImageDraw.Draw(shadow).rounded_rectangle((864 - 14, 104 - 8, 864 + sw + 38, 104 + sh + 40), radius=30, fill=(0, 0, 0, 190))
    shadow = shadow.filter(ImageFilter.GaussianBlur(26))
    img = Image.alpha_composite(img.convert("RGBA"), shadow).convert("RGB")
    img.paste(card, (864, 104), card)

    out = IMAGES / "social-preview.png"
    img.save(out, optimize=True)
    print(f"wrote {out} ({out.stat().st_size} bytes)")


def make_demo_gif() -> None:
    frames = [
        "main-dark.png",
        "compact.png",
        "detailed.png",
        "cache-hit.png",
        "settings-top.png",
        "settings-mid.png",
        "settings-bottom.png",
        "light-en-result.png",
        "hotkey-conflict.png",
    ]
    width = 640
    images: list[Image.Image] = []
    for name in frames:
        path = IMAGES / name
        if not path.exists():
            print(f"skip missing {path}")
            continue
        im = Image.open(path).convert("RGB")
        height = round(im.height * width / im.width)
        images.append(im.resize((width, height), Image.LANCZOS))

    palette = [im.quantize(colors=128, method=Image.Quantize.MEDIANCUT) for im in images]
    out = IMAGES / "demo.gif"
    palette[0].save(
        out,
        save_all=True,
        append_images=palette[1:],
        duration=1600,
        loop=0,
        optimize=True,
    )
    print(f"wrote {out} ({out.stat().st_size} bytes, {len(palette)} frames)")


if __name__ == "__main__":
    ASSETS = ROOT / "assets"
    try:
        make_social_preview()
        make_demo_gif()
    except Exception as exc:  # noqa: BLE001 - short CLI script
        print(f"error: {exc}", file=sys.stderr)
        raise
