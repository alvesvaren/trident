"""Builds the fonts `trd` embeds from the editor's variable font, web/public/FiraCode-VF.woff2.

Static Regular (400) and Bold (700) instances, plus Italic and Bold Italic slanted the way Chrome
synthesizes italic for a font without one, since Fira Code has none.

Run from the repository root: python3 crates/cli/fonts/generate.py (needs fonttools and brotli).
"""

from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

SOURCE = "web/public/FiraCode-VF.woff2"
OUT = "crates/cli/fonts"
# Skia's synthetic oblique: x += 0.25 * y, about 14 degrees.
SKEW = 0.25


def instance(weight):
    font = instancer.instantiateVariableFont(TTFont(SOURCE), {"wght": weight}, updateFontNames=True)
    font.flavor = None
    font["OS/2"].usWeightClass = weight
    return font


def slant(font, style):
    glyphs, glyf = font.getGlyphSet(), font["glyf"]
    slanted = {}
    for name in font.getGlyphOrder():
        pen = TTGlyphPen(glyphs)
        glyphs[name].draw(TransformPen(pen, (1, 0, SKEW, 1, 0, 0)))
        slanted[name] = pen.glyph()
    for name, glyph in slanted.items():
        glyph.recalcBounds(glyf)
        glyf[name] = glyph
    # Hinting was written for the upright outlines.
    for table in ("fpgm", "prep", "cvt ", "hdmx", "LTSH", "VDMX"):
        if table in font:
            del font[table]
    font["OS/2"].fsSelection = (font["OS/2"].fsSelection | 0b1) & ~(1 << 6)
    font["head"].macStyle |= 0b10
    font["post"].italicAngle = -14.0
    names = {2: style, 4: f"Fira Code {style}", 6: f"FiraCode-{style.replace(' ', '')}"}
    for record in font["name"].names:
        if record.nameID in names:
            record.string = names[record.nameID]
    return font


for weight, upright, italic in [(400, "Regular", "Italic"), (700, "Bold", "Bold Italic")]:
    instance(weight).save(f"{OUT}/FiraCode-{upright}.ttf")
    slant(instance(weight), italic).save(f"{OUT}/FiraCode-{italic.replace(' ', '')}.ttf")
