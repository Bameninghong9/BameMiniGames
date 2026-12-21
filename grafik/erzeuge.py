"""Zeichnet die Menü-Grafiken von BameMiniGames und legt sie im Texturenpack-Format ab.

Aufruf: python3 erzeuge.py <Zielordner>   (z. B. ../texturen/pack)
Alles wird per Code gezeichnet, damit Änderungen leicht nachvollziehbar sind.
"""
import json, os, sys
from PIL import Image, ImageDraw

NS = "bameminigames"
ZIEL = sys.argv[1] if len(sys.argv) > 1 else "ausgabe"

# Farben
DUNKEL = (24, 26, 32, 255)      # Menü-Fläche
DUNKEL2 = (34, 37, 45, 255)     # Karten
RAND = (12, 13, 17, 255)        # Konturen
LICHT = (56, 60, 72, 255)       # Kanten oben/links
ORANGE = (240, 150, 60, 255)
ORANGE_D = (176, 92, 30, 255)
SLOT = (14, 15, 19, 255)
SLOT_L = (62, 66, 80, 255)
GRAU = (110, 115, 128, 255)
WEISS = (236, 238, 242, 255)
GRUEN = (92, 214, 108, 255)
GRUEN_D = (42, 140, 62, 255)
ROT = (232, 76, 70, 255)
ROT_D = (150, 36, 34, 255)
INV = (150, 154, 166, 255)  # Spielerinventar heller, damit „Inventar“ lesbar bleibt
INV_L = (206, 209, 218, 255)


def schreibe(pfad, inhalt):
    pfad = os.path.join(ZIEL, pfad)
    os.makedirs(os.path.dirname(pfad), exist_ok=True)
    if isinstance(inhalt, Image.Image):
        inhalt.save(pfad)
    else:
        with open(pfad, "w") as f:
            json.dump(inhalt, f, indent=1)


# ---------------- Hintergründe ----------------
def kasten(d, x0, y0, x1, y1, fuellung, oben=LICHT, unten=RAND):
    d.rectangle([x0, y0, x1, y1], fill=fuellung)
    d.line([x0, y0, x1, y0], fill=oben); d.line([x0, y0, x0, y1], fill=oben)
    d.line([x0, y1, x1, y1], fill=unten); d.line([x1, y0, x1, y1], fill=unten)


def slot(d, x, y):
    """Slot-Rahmen 18x18, Item liegt bei x+1, y+1."""
    d.rectangle([x, y, x + 17, y + 17], fill=SLOT)
    d.line([x + 17, y + 1, x + 17, y + 17], fill=SLOT_L)
    d.line([x + 1, y + 17, x + 17, y + 17], fill=SLOT_L)


def inv_slot(d, x, y):
    d.rectangle([x, y, x + 17, y + 17], fill=(84, 88, 100, 255))
    d.line([x, y, x + 16, y], fill=RAND); d.line([x, y, x, y + 16], fill=RAND)
    d.line([x + 17, y + 1, x + 17, y + 17], fill=INV_L); d.line([x + 1, y + 17, x + 17, y + 17], fill=INV_L)


def hintergrund(reihen, slots, karten):
    h = 114 + reihen * 18 - 2 + 1  # 222 für 6 Reihen, 166 für 3
    h = {6: 222, 3: 166}[reihen]
    img = Image.new("RGBA", (176, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    # Außenrahmen mit runden Ecken
    d.rounded_rectangle([0, 0, 175, h - 1], radius=4, fill=RAND)
    d.rounded_rectangle([1, 1, 174, h - 2], radius=3, fill=DUNKEL)
    # Kopfzeile mit oranger Linie
    d.rectangle([3, 3, 172, 14], fill=DUNKEL2)
    d.line([3, 15, 172, 15], fill=ORANGE)
    d.line([3, 16, 172, 16], fill=ORANGE_D)
    # Karten hinter Gruppen von Buttons (in Slot-Koordinaten: spalte0, reihe0, spalte1, reihe1)
    for c0, r0, c1, r1 in karten:
        kasten(d, 5 + 18 * c0, 15 + 18 * r0 + 1, 7 + 18 * c1 + 18 + 1, 17 + 18 * r1 + 18 + 1, DUNKEL2)
    for s in slots:
        slot(d, 7 + 18 * (s % 9), 17 + 18 * (s // 9))
    # Spielerinventar
    y_lab = h - 94  # Höhe der Beschriftung „Inventar“
    d.rounded_rectangle([3, y_lab - 3, 172, h - 4], radius=3, fill=INV)
    for r in range(3):
        for c in range(9):
            inv_slot(d, 7 + 18 * c, y_lab + 11 + 18 * r)
    for c in range(9):
        inv_slot(d, 7 + 18 * c, y_lab + 69)
    return img


FARBRAUSCH_SLOTS = [0, 4, 8, 10, 12, 14, 15, 16] + [r * 9 + c for r in (2, 3, 4, 5) for c in range(8)]
schreibe("assets/%s/textures/font/menue_gross.png" % NS,
         hintergrund(6, FARBRAUSCH_SLOTS, [(1, 1, 7, 1), (0, 2, 7, 5)]))
schreibe("assets/%s/textures/font/menue_klein.png" % NS,
         hintergrund(3, [13], [(3, 0, 5, 2)]))

# Schrift: Hintergrund-Zeichen plus Abstände. Titel = \uF801 + Bild + \uF802 + Text.
schreibe("assets/%s/font/menue.json" % NS, {"providers": [
    {"type": "space", "advances": {"\uf801": -8, "\uf802": -169}},
    {"type": "bitmap", "file": "%s:font/menue_gross.png" % NS, "height": 222, "ascent": 13, "chars": ["\ue000"]},
    {"type": "bitmap", "file": "%s:font/menue_klein.png" % NS, "height": 166, "ascent": 13, "chars": ["\ue001"]},
]})


# ---------------- Icons 16x16 ----------------
def leer():
    return Image.new("RGBA", (16, 16), (0, 0, 0, 0))


def pixel(muster, farben):
    img = leer()
    for y, zeile in enumerate(muster):
        for x, z in enumerate(zeile):
            if z != ".":
                img.putpixel((x, y), farben[z])
    return img


K = {"k": RAND, "o": ORANGE, "d": ORANGE_D, "w": WEISS, "g": GRAU, "G": GRUEN, "D": GRUEN_D, "r": ROT,
     "R": ROT_D, "s": (70, 74, 88, 255), "b": (120, 190, 255, 255), "B": (50, 110, 190, 255), "y": (250, 214, 90, 255),
     "n": (126, 84, 50, 255), "l": (100, 200, 90, 255), "L": (60, 140, 60, 255)}

ICONS = {
 "zurueck": ["................", "................", "......kk........", ".....kok........", "....kook........",
             "...kooookkkkkk..", "..koooooooooook.", ".kooooooooooooo.", ".kddddddddddddd.", "..kdddddddddddk.",
             "...kddddkkkkkk..", "....kddk........", ".....kdk........", "......kk........", "................", "................"],
 "info": ["................", ".....kkkkkk.....", "...kkoooooookk..", "..koooowwooook..", ".koooowwwwoooook", ".koooooowwooooo.",
          "kooooooooooooook", "koooowwwwoooooo.", "koooooowwoooook.", "kooooo.wwoooook.", ".koooowwwwwooo..", ".kddooooooooddk.",
          "..kdddddddddddk.", "...kkddddddkk...", ".....kkkkkk.....", "................"],
 "start": ["................", "..kk............", "..kGkk..........", "..kGGGkk........", "..kGGGGGkk......", "..kGGGGGGGkk....",
           "..kGGGGGGGGGkk..", "..kGGGGGGGGGGGk.", "..kDDDDDDDDDDDk.", "..kDDDDDDDDDkk..", "..kDDDDDDDkk....", "..kDDDDDkk......",
           "..kDDDkk........", "..kDkk..........", "..kk............", "................"],
 "stopp": ["................", "................", "..kkkkkkkkkkkk..", "..krrrrrrrrrrk..", "..krwwrrrrrrrk..", "..krwrrrrrrrrk..",
           "..krrrrrrrrrrk..", "..krrrrrrrrrrk..", "..kRRRRRRRRRRk..", "..kRRRRRRRRRRk..", "..kRRRRRRRRRRk..", "..kRRRRRRRRRRk..",
           "..kRRRRRRRRRRk..", "..kkkkkkkkkkkk..", "................", "................"],
 "intervall": ["................", "...kkkkkkkkkk...", "...kddddddddk...", "....kwwwwwwk....", "....kwooooowk...", ".....kwoooowk...",
               "......kwook.....", ".......koo......", ".......kwk......", "......kwwwk.....", ".....kwwowwk....", "....kwwooowwk...",
               "....kwoooooowk..", "...kddddddddk...", "...kkkkkkkkkk...", "................"],
 "suchzeit": ["......kkkk......", ".......kk.......", ".....kkkkkk.....", "...kkwwwwwwkk...", "..kwwwwowwwwwk..", "..kwwwwowwwwwk..",
              ".kwwwwwowwwwwwk.", ".kwwwwwokkwwwwk.", ".kwwwwwwwokwwwk.", ".kwwwwwwwwwwwwk.", "..kwwwwwwwwwwk..", "..kgwwwwwwwwgk..",
              "...kkgggggggk...", ".....kkkkkk.....", "................", "................"],
 "spielfeld": ["................", ".kkkkkkkkkkkkkk.", ".kllllllkyyyyyk.", ".kllllllkyyyyyk.", ".kllllllkyyyyyk.", ".kllllllkyyyyyk.",
               ".kLLLLLLkyyyyyk.", ".kkkkkkkkkkkkkk.", ".kbbbbbbkrrrrrk.", ".kbbbbbbkrrrrrk.", ".kbbbbbbkrrrrrk.", ".kbbbbbbkrrrrrk.",
               ".kBBBBBBkRRRRRk.", ".kkkkkkkkkkkkkk.", "................", "................"],
 "spawn": ["................", "...kk...........", "...kokkkkk......", "...koooooookk...", "...kooowooooook.", "...koowwwooook..",
           "...kooowooooook.", "...koooooooookk.", "...kokkkkkkk....", "...kok..........", "...kok..........", "...kok..........",
           ".kkkdkkk........", ".kgggggk........", ".kkkkkkk........", "................"],
 "hoehe": ["......kk........", ".....kook.......", "....kooook......", "...kkkookkk.....", ".....kok.........", ".kkkkkkkkkkkkkk.",
           ".kssssssssssssk.", ".kkkkkkkkkkkkkk.", ".kssssssssssssk.", ".kkkkkkkkkkkkkk.", ".....kok........", "...kkkookkk.....",
           "....kooook......", ".....kook.......", "......kk........", "................"],
 "schalter_an": ["................", "................", "................", "................", "..kkkkkkkkkkkk..", ".kGGGGGGGkwwwwk.",
                 "kGGGGGGGkwwwwwwk", "kGGGGGGGkwwwwwwk", "kDDDDDDDkwwwwwwk", "kDDDDDDDkgggggk.", ".kDDDDDDkkkkkkk.", "..kkkkkkkk......",
                 "................", "................", "................", "................"],
 "schalter_aus": ["................", "................", "................", "................", "..kkkkkkkkkkkk..", ".kwwwwkssssssss k".replace(" ", "")[:16],
                  "kwwwwwwksssssssk", "kwwwwwwksssssssk", "kwwwwwwksssssssk", ".kgggggkgggggggk", ".kkkkkkkggggggk.", "......kkkkkkkk..",
                  "................", "................", "................", "................"],
 "farbrausch": ["................", ".kkkkkkk.kkkkkk.", ".kllllllkkyyyyyk", ".klllllllkyyyyyk", ".klllllllkyyyyyk", ".kLLLLLLLkyyyyyk",
                ".kkkkkkkkkkkkkkk", "................", ".kkkkkkk.kkkkkk.", ".kbbbbbbkkrrrrrk", ".kbbbbbbbkrrrrrk", ".kbbbbbbbkrrrrrk",
                ".kBBBBBBBkRRRRRk", ".kkkkkkkkkkkkkkk", "................", "................"],
}
# Sicherstellen, dass jedes Muster genau 16x16 ist
for n, m in ICONS.items():
    m = [(z + "................")[:16] for z in m][:16]
    assert len(m) == 16, n
    ICONS[n] = m

# Reihenfolge wie Farbe::ALLE im Plugin, Werte wie Farbe::rgb(); Datei heißt farbe_<index>
FARBEN = [(0xF9, 0xFF, 0xFE), (0xF9, 0x80, 0x1D), (0xC7, 0x4E, 0xBD), (0x3A, 0xB3, 0xDA), (0xFE, 0xD8, 0x3D),
          (0x80, 0xC7, 0x1F), (0xF3, 0x8B, 0xAA), (0x74, 0x7C, 0x80), (0x9D, 0x9D, 0x97), (0x16, 0x9C, 0x9C),
          (0x89, 0x32, 0xB8), (0x3C, 0x44, 0xAA), (0x83, 0x54, 0x32), (0x5E, 0x7C, 0x16), (0xB0, 0x2E, 0x26),
          (0x3A, 0x3A, 0x40)]


def mische(f, a):
    return tuple(max(0, min(255, int(c * a))) for c in f) + (255,)


def farb_icon(rgb):
    img = leer(); d = ImageDraw.Draw(img)
    d.rounded_rectangle([1, 1, 14, 14], radius=3, fill=RAND)
    d.rounded_rectangle([2, 2, 13, 13], radius=2, fill=mische(rgb, 0.72))
    d.rounded_rectangle([2, 2, 13, 10], radius=2, fill=mische(rgb, 1.0))
    d.line([4, 3, 9, 3], fill=mische(rgb, 1.45)); d.point((3, 4), fill=mische(rgb, 1.45))
    return img


ALLE = {n: pixel(m, K) for n, m in ICONS.items()}
for i, rgb in enumerate(FARBEN):
    ALLE["farbe_%d" % i] = farb_icon(rgb)
for n, img in ALLE.items():
    schreibe("assets/%s/textures/item/gui/%s.png" % (NS, n), img)
    schreibe("assets/%s/models/item/gui/%s.json" % (NS, n),
             {"parent": "minecraft:item/generated", "textures": {"layer0": "%s:item/gui/%s" % (NS, n)}})
    schreibe("assets/%s/items/gui/%s.json" % (NS, n),
             {"model": {"type": "minecraft:model", "model": "%s:item/gui/%s" % (NS, n)}})
print(len(ALLE), "Icons, 2 Hintergründe")
