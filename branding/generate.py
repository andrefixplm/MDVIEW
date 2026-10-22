"""Gera os ícones e imagens da identidade MDVIEW usando somente Pillow."""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parents[1]
BRANDING = ROOT / "branding"
ASSETS = ROOT / "assets" / "icon"
INSTALLER = ROOT / "installer"
BLUE = (0x44, 0x93, 0xF8)
VIOLET = (0x82, 0x50, 0xDF)
WHITE = (255, 255, 255)
DARK = (0x0D, 0x11, 0x17)
SIZES = (16, 24, 32, 48, 64, 128, 256)
SUPERSAMPLE = 4


def gradient(size, vertical=False):
    """Gradiente azul-violeta; a interpolação usa a diagonal ou o eixo Y."""
    width, height = size
    image = Image.new("RGB", size)
    pixels = image.load()
    denominator = max(1, height - 1 if vertical else width + height - 2)
    for y in range(height):
        for x in range(width):
            amount = y / denominator if vertical else (x + y) / denominator
            pixels[x, y] = tuple(round(a + (b - a) * amount) for a, b in zip(BLUE, VIOLET))
    return image


def draw_glyph(draw, color, scale, offset=(0, 0)):
    """Desenha o M e a seta com os mesmos pontos usados nos SVGs."""
    ox, oy = offset

    def point(x, y):
        return (round((x + ox) * scale), round((y + oy) * scale))

    stroke = max(1, round(48 * scale))
    draw.line([point(82, 350), point(82, 162), point(142, 162),
               point(216, 260), point(292, 162), point(352, 162),
               point(352, 350)], fill=color, width=stroke, joint="curve")
    arrow_width = max(1, round(30 * scale))
    draw.line([point(425, 186), point(425, 316)], fill=color, width=arrow_width)
    draw.polygon([point(382, 279), point(425, 330), point(468, 279)], fill=color)


def render_mark(size, simple=False):
    """Renderiza marca quadrada em 4x antes de reduzir para o tamanho final."""
    high = size * SUPERSAMPLE
    factor = high / 512
    base = gradient((high, high))
    mask = Image.new("L", (high, high), 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        (0, 0, high - 1, high - 1), radius=round(112 * factor), fill=255
    )
    base.putalpha(mask)
    draw_glyph(ImageDraw.Draw(base), WHITE, factor)
    if simple and size <= 16:
        # Traços reforçados para sobreviver à grade de 16 px.
        d = ImageDraw.Draw(base)
        x = lambda value: round(value * factor)
        d.line([(x(82), x(350)), (x(82), x(162)), (x(142), x(162)),
                (x(216), x(260)), (x(292), x(162)), (x(352), x(162)),
                (x(352), x(350))], fill=WHITE, width=round(58 * factor), joint="curve")
        d.line([(x(425), x(190)), (x(425), x(308))], fill=WHITE, width=round(38 * factor))
        d.polygon([(x(376), x(270)), (x(425), x(330)), (x(474), x(270))], fill=WHITE)
    return base.resize((size, size), Image.Resampling.LANCZOS)


def render_document(size):
    high = size * SUPERSAMPLE
    scale = high / 512
    image = Image.new("RGBA", (high, high), (0, 0, 0, 0))
    draw = ImageDraw.Draw(image)
    xy = lambda x, y: (round(x * scale), round(y * scale))
    draw.polygon([xy(104, 48), xy(334, 48), xy(410, 124), xy(410, 464), xy(104, 464)], fill=WHITE)
    draw.line([xy(104, 48), xy(334, 48), xy(410, 124), xy(410, 464), xy(104, 464), xy(104, 48)],
              fill=BLUE, width=max(1, round(18 * scale)), joint="curve")
    draw.polygon([xy(334, 48), xy(334, 124), xy(410, 124)], fill=(0xD7, 0xE8, 0xFF))
    draw.line([xy(334, 48), xy(334, 124), xy(410, 124)], fill=BLUE,
              width=max(1, round(13 * scale)), joint="curve")
    draw_glyph(draw, BLUE, scale * 0.62, offset=(38, 95))
    return image.resize((size, size), Image.Resampling.LANCZOS)


def save_ico(path, renderer):
    images = [renderer(size).convert("RGBA") for size in SIZES]
    images[-1].save(path, format="ICO", sizes=[(size, size) for size in SIZES],
                    append_images=images[:-1])


def draw_centered_text(draw, text, center_x, y, font, fill):
    bounds = draw.textbbox((0, 0), text, font=font)
    width = bounds[2] - bounds[0]
    draw.text((round(center_x - width / 2), y), text, font=font, fill=fill)


def render_wizard_large(size):
    width, height = size
    factor = SUPERSAMPLE
    high = (width * factor, height * factor)
    image = gradient(high, vertical=True).convert("RGBA")
    mark_size = round(width * 0.70)
    mark = render_mark(mark_size).resize((mark_size * factor, mark_size * factor), Image.Resampling.LANCZOS)
    x = (high[0] - mark.width) // 2
    y = round(height * 0.12) * factor
    image.alpha_composite(mark, (x, y))
    draw = ImageDraw.Draw(image)
    try:
        font = ImageFont.truetype(r"C:\Windows\Fonts\segoeuib.ttf", round(width * 0.105) * factor)
    except OSError:
        font = ImageFont.load_default(size=round(width * 0.105) * factor)
    draw_centered_text(draw, "MDVIEW", high[0] / 2, round(height * 0.78) * factor, font, WHITE)
    return image.convert("RGB").resize(size, Image.Resampling.LANCZOS)


def render_wizard_small(size):
    width, height = size
    factor = SUPERSAMPLE
    high = (width * factor, height * factor)
    image = Image.new("RGBA", high, WHITE + (255,))
    mark_size = min(round(width * 0.78), round(height * 0.80))
    mark = render_mark(mark_size).resize((mark_size * factor, mark_size * factor), Image.Resampling.LANCZOS)
    image.alpha_composite(mark, ((high[0] - mark.width) // 2, (high[1] - mark.height) // 2))
    return image.convert("RGB").resize(size, Image.Resampling.LANCZOS)


def render_social_preview():
    size = (1280, 640)
    factor = SUPERSAMPLE
    high = (size[0] * factor, size[1] * factor)
    image = Image.new("RGB", high, DARK)
    mark = render_mark(420).resize((420 * factor, 420 * factor), Image.Resampling.LANCZOS)
    image.paste(mark, (round(78 * factor), round(110 * factor)), mark)
    draw = ImageDraw.Draw(image)
    title_path = Path(r"C:\Windows\Fonts\segoeuib.ttf")
    regular_path = Path(r"C:\Windows\Fonts\segoeui.ttf")
    try:
        title_font = ImageFont.truetype(str(title_path), 82 * factor)
        subtitle_font = ImageFont.truetype(str(regular_path), 31 * factor)
    except OSError:
        title_font = ImageFont.load_default(size=82 * factor)
        subtitle_font = ImageFont.load_default(size=31 * factor)
    draw.text((575 * factor, 226 * factor), "MDVIEW", font=title_font, fill=WHITE)
    draw.text((580 * factor, 342 * factor), "Visualizador Markdown rápido para Windows",
              font=subtitle_font, fill=(0xC9, 0xD1, 0xD9))
    return image.resize(size, Image.Resampling.LANCZOS)


def main():
    ASSETS.mkdir(parents=True, exist_ok=True)
    INSTALLER.mkdir(parents=True, exist_ok=True)

    render_mark(256).save(ASSETS / "mdview-256.png")
    render_mark(512).save(ASSETS / "mdview-512.png")
    save_ico(ASSETS / "mdview.ico", lambda size: render_mark(size, simple=True))
    save_ico(ASSETS / "mdview-doc.ico", render_document)
    (ASSETS / "window-64.rgba").write_bytes(render_mark(64).tobytes())

    render_wizard_large((164, 314)).save(INSTALLER / "wizard-large.bmp", format="BMP")
    render_wizard_large((328, 628)).save(INSTALLER / "wizard-large-2x.bmp", format="BMP")
    render_wizard_small((55, 58)).save(INSTALLER / "wizard-small.bmp", format="BMP")
    render_wizard_small((110, 116)).save(INSTALLER / "wizard-small-2x.bmp", format="BMP")
    render_social_preview().save(BRANDING / "social-preview.png")


if __name__ == "__main__":
    main()
