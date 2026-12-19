"""Generate the LexiCode app icon.

Run with Pillow installed (Python 3.13):

    py -3 assets/make_icon.py

Outputs (relative to the repository root):
    assets/lexicode.ico        multi-size Windows icon (16..256)
    assets/lexicode-256.png    preview used in README / docs
    assets/icon-64.rgba        raw RGBA bytes embedded into the window icon
"""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parent
SIZE = 1024
FONT_A = r"C:\Windows\Fonts\segoeuib.ttf"
FONT_CJK = r"C:\Windows\Fonts\msyhbd.ttc"


def lerp(a, b, t):
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


def rounded_rect_mask(size, inset, radius):
    mask = Image.new("L", (size, size), 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        (inset, inset, size - inset, size - inset), radius=radius, fill=255
    )
    return mask


def gradient(size, top, bottom):
    img = Image.new("RGB", (size, size))
    px = img.load()
    for y in range(size):
        t = y / (size - 1)
        row = lerp(top, bottom, t)
        for x in range(size):
            # subtle horizontal shift for a diagonal feel
            mix = min(1.0, max(0.0, (x / (size - 1) * 0.28 + t * 0.72)))
            px[x, y] = lerp(lerp(top, bottom, mix), row, 0.15)
    return img


def draw_glyph(layer, text, font_path, font_size, center, fill=(255, 255, 255, 255)):
    font = ImageFont.truetype(font_path, font_size)
    draw = ImageDraw.Draw(layer)
    box = draw.textbbox((0, 0), text, font=font)
    w, h = box[2] - box[0], box[3] - box[1]
    x = round(center[0] - w / 2 - box[0])
    y = round(center[1] - h / 2 - box[1])
    draw.text((x, y), text, font=font, fill=fill)


def build(style="a_wen"):
    canvas = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    inset, radius = 70, 230
    mask = rounded_rect_mask(SIZE, inset, radius)

    bg = gradient(SIZE, (99, 102, 241), (14, 165, 233)).convert("RGBA")

    # soft top-left highlight
    hl = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    ImageDraw.Draw(hl).ellipse((-220, -420, 780, 380), fill=(255, 255, 255, 54))
    hl = hl.filter(ImageFilter.GaussianBlur(90))
    bg = Image.alpha_composite(bg, hl)

    # bottom-right deep shade for depth
    sh = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    ImageDraw.Draw(sh).ellipse((480, 620, 1260, 1260), fill=(15, 23, 42, 70))
    sh = sh.filter(ImageFilter.GaussianBlur(110))
    bg = Image.alpha_composite(bg, sh)

    canvas.paste(bg, (0, 0), mask)

    glyph = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    if style == "a_wen":
        draw_glyph(glyph, "A", FONT_A, 430, (340, 500))
        draw_glyph(glyph, "文", FONT_CJK, 370, (710, 540))
    elif style == "wen_a":
        draw_glyph(glyph, "文", FONT_CJK, 380, (330, 520))
        draw_glyph(glyph, "A", FONT_A, 420, (700, 510))
    elif style == "l_spark":
        draw_glyph(glyph, "L", FONT_A, 520, (430, 500))
        draw_glyph(glyph, "文", FONT_CJK, 230, (710, 690))
    elif style == "book":
        draw_glyph(glyph, "A", FONT_A, 380, (330, 470))
        draw_glyph(glyph, "文", FONT_CJK, 320, (690, 520))
        draw_glyph(glyph, "·", FONT_A, 300, (510, 300))

    # soft shadow under glyph
    shadow = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    shadow.paste((15, 23, 42, 130), (0, 18), glyph.split()[3])
    shadow = shadow.filter(ImageFilter.GaussianBlur(22))
    canvas = Image.alpha_composite(canvas, Image.composite(shadow, Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0)), mask))
    canvas = Image.alpha_composite(canvas, glyph)
    return canvas


def main():
    # 白字「A 文」：A 代表编程术语，文代表中文释义，放在靛蓝→天蓝渐变圆角方块上。
    big = build("a_wen")
    sizes = [256, 128, 64, 48, 32, 24, 16]
    frames = [big.resize((s, s), Image.LANCZOS) for s in sizes]
    big.resize((256, 256), Image.LANCZOS).save(ROOT / "lexicode-256.png")
    frames[0].save(
        ROOT / "lexicode.ico",
        format="ICO",
        sizes=[(s, s) for s in sizes],
        append_images=frames[1:],
    )
    icon64 = big.resize((64, 64), Image.LANCZOS).convert("RGBA")
    (ROOT / "icon-64.rgba").write_bytes(icon64.tobytes())
    print("wrote lexicode.ico, lexicode-256.png, icon-64.rgba")


if __name__ == "__main__":
    main()
