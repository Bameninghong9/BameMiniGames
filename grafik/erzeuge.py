"""Zeichnet die Menü-Grafiken von BameMiniGames und legt sie im Texturenpack-Format ab.

Aufruf: python3 erzeuge.py <Zielordner>   (z. B. ../texturen/pack)
Alles wird per Code gezeichnet: Formen werden pro Pixel geprüft, damit die Kanten scharf bleiben.
"""
import json, os, shutil, sys
from PIL import Image

NS = "bameminigames"
ZIEL = sys.argv[1] if len(sys.argv) > 1 else "ausgabe"
T = (0, 0, 0, 0)


def c(hexwert, a=255):
    h = hexwert.lstrip("#")
    return (int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16), a)


def misch(f1, f2, t):
    return tuple(round(a + (b - a) * t) for a, b in zip(f1, f2))


def hell(f, t):
    return misch(f, (255, 255, 255, f[3]), t)


def dunkel(f, t):
    return misch(f, (0, 0, 0, f[3]), t)


def schreibe(pfad, inhalt):
    pfad = os.path.join(ZIEL, pfad)
    os.makedirs(os.path.dirname(pfad), exist_ok=True)
    if isinstance(inhalt, Image.Image):
        inhalt.save(pfad)
    else:
        with open(pfad, "w") as f:
            json.dump(inhalt, f, indent=1)


def in_rund(x, y, x0, y0, x1, y1, r):
    """Liegt die Pixelmitte im abgerundeten Rechteck (Grenzen inklusive)?"""
    px, py = x + 0.5, y + 0.5
    if not (x0 <= px <= x1 + 1 and y0 <= py <= y1 + 1):
        return False
    cx = min(max(px, x0 + r), x1 + 1 - r)
    cy = min(max(py, y0 + r), y1 + 1 - r)
    return (px - cx) ** 2 + (py - cy) ** 2 <= r * r + 0.01


def rund(img, x0, y0, x1, y1, r, farbe):
    for y in range(img.height):
        for x in range(img.width):
            if in_rund(x, y, x0, y0, x1, y1, r):
                img.putpixel((x, y), farbe(x, y) if callable(farbe) else farbe)


# ---------------- Farben ----------------
FLAECHE = c("#1c1f26")
KOPF = c("#252933")
KARTE = c("#262a35")
KARTE_RAND = c("#323744")
KONTUR = c("#0c0d11")
AKZENT = c("#f3a04a")
AKZENT_D = c("#b5651f")
VANILLA = c("#c6c6c6")
VANILLA_L = c("#ffffff")
VANILLA_D = c("#555555")
SLOT = c("#8b8b8b")
SLOT_D = c("#373737")


# ---------------- Hintergründe ----------------
def vanilla_slot(img, x, y):
    for i in range(18):
        for j in range(18):
            img.putpixel((x + i, y + j), SLOT)
    for i in range(17):
        img.putpixel((x + i, y), SLOT_D); img.putpixel((x, y + i), SLOT_D)
        img.putpixel((x + 17 - i, y + 17), VANILLA_L); img.putpixel((x + 17, y + 17 - i), VANILLA_L)


def hintergrund(reihen, karten):
    h = {6: 222, 3: 166}[reihen]
    img = Image.new("RGBA", (176, h), T)
    oben = 17 + reihen * 18 - 1          # letzte Zeile der Menüfläche; darunter beginnt „Inventar“
    # Menü oben (dunkel)
    rund(img, 0, 0, 175, oben, 5, KONTUR)
    rund(img, 1, 1, 174, oben - 1, 4, FLAECHE)
    rund(img, 1, 1, 174, 15, 4, KOPF)
    for x in range(2, 174):
        img.putpixel((x, 15), AKZENT); img.putpixel((x, 16), AKZENT_D)
        for y in range(10, 15):
            img.putpixel((x, y), KOPF)
    for c0, r0, c1, r1 in karten:  # Karten in Slot-Koordinaten
        x0, y0, x1, y1 = 6 + 18 * c0, 16 + 18 * r0 + 1, 7 + 18 * c1 + 18, min(17 + 18 * r1 + 18, oben - 2)
        rund(img, x0, y0, x1, y1, 3, KARTE_RAND)
        rund(img, x0 + 1, y0 + 1, x1 - 1, y1 - 1, 2, KARTE)
    # Spielerinventar unten im gewohnten Minecraft-Look, damit „Inventar“ lesbar bleibt
    y_lab = h - 94
    rund(img, 0, oben + 1, 175, h - 1, 4, VANILLA_D)
    rund(img, 1, oben + 2, 174, h - 2, 3, VANILLA)
    for r in range(3):
        for s in range(9):
            vanilla_slot(img, 7 + 18 * s, y_lab + 11 + 18 * r)
    for s in range(9):
        vanilla_slot(img, 7 + 18 * s, y_lab + 69)
    return img


schreibe("assets/%s/textures/font/menue_gross.png" % NS, hintergrund(6, [(3, 1, 5, 1), (0, 2, 7, 5)]))
schreibe("assets/%s/textures/font/menue_klein.png" % NS, hintergrund(3, [(3, 0, 5, 2)]))
schreibe("assets/%s/font/menue.json" % NS, {"providers": [
    {"type": "space", "advances": {"\uf801": -8, "\uf802": -169}},
    {"type": "bitmap", "file": "%s:font/menue_gross.png" % NS, "height": 222, "ascent": 13, "chars": ["\ue000"]},
    {"type": "bitmap", "file": "%s:font/menue_klein.png" % NS, "height": 166, "ascent": 13, "chars": ["\ue001"]},
]})


# ---------------- Eingabefenster (Dialog) ----------------
METALL = c("#6b7280")
METALL_H = c("#9aa1ad")
METALL_D = c("#3d424c")


def schraube(img, mx, my):
    for y in range(my - 2, my + 3):
        for x in range(mx - 2, mx + 3):
            d = (x - mx) ** 2 + (y - my) ** 2
            if d <= 5:
                img.putpixel((x, y), METALL_D if d >= 4 else (METALL_H if x + y < mx + my else METALL))
    for i in (-1, 0, 1):          # Schlitz
        img.putpixel((mx + i, my - i), METALL_D)


def dialog_tafel(b=240, h=56):
    img = Image.new("RGBA", (b, h), T)
    rund(img, 0, 0, b - 1, h - 1, 4, KONTUR)
    # Metallrahmen mit Licht oben links, Schatten unten rechts
    rund(img, 1, 1, b - 2, h - 2, 3, lambda x, y: misch(METALL_H, METALL_D, min(1, (x / b + y / h) / 1.6)))
    rund(img, 4, 4, b - 5, h - 5, 2, KONTUR)
    rund(img, 5, 5, b - 6, h - 6, 1, FLAECHE)
    # Kopfplatte für die Überschrift
    for y in range(5, 21):
        for x in range(5, b - 5):
            img.putpixel((x, y), misch(KOPF, FLAECHE, (y - 5) / 30))
    for x in range(5, b - 5):
        img.putpixel((x, 21), AKZENT); img.putpixel((x, 22), AKZENT_D)
    for mx, my in ((9, 12), (b - 10, 12), (9, h - 10), (b - 10, h - 10)):
        schraube(img, mx, my)
    return img


def dialog_knopf(oben, unten, rand, b=145, h=20):
    img = Image.new("RGBA", (b, h), T)
    rund(img, 0, 0, b - 1, h - 1, 3, rand)
    rund(img, 1, 1, b - 2, h - 2, 2, lambda x, y: misch(oben, unten, (y - 1) / (h - 3)))
    for x in range(3, b - 3):
        img.putpixel((x, 1), hell(oben, 0.35))
    return img


schreibe("assets/%s/textures/font/dialog_tafel.png" % NS, dialog_tafel())
schreibe("assets/%s/textures/font/dialog_ok.png" % NS, dialog_knopf(c("#5fd068"), c("#2c8a36"), c("#123a18")))
schreibe("assets/%s/textures/font/dialog_abbrechen.png" % NS, dialog_knopf(c("#e2615c"), c("#9e2a27"), c("#3d0f0e")))
abstaende = {}
for i in range(8):
    abstaende[chr(0xF101 + i)] = 1 << i
    abstaende[chr(0xF111 + i)] = -(1 << i)
schreibe("assets/%s/font/dialog.json" % NS, {"providers": [
    {"type": "space", "advances": abstaende},
    {"type": "bitmap", "file": "%s:font/dialog_tafel.png" % NS, "height": 56, "ascent": 8, "chars": ["\ue100"]},
    {"type": "bitmap", "file": "%s:font/dialog_ok.png" % NS, "height": 20, "ascent": 13, "chars": ["\ue101"]},
    {"type": "bitmap", "file": "%s:font/dialog_abbrechen.png" % NS, "height": 20, "ascent": 13, "chars": ["\ue102"]},
]})


# ---------------- Icons ----------------
def kachel(grund):
    """Abgerundete Kachel 14x14 mit Verlauf, Lichtkante oben und Schatten unten."""
    img = Image.new("RGBA", (16, 16), T)
    oben, unten = hell(grund, 0.18), dunkel(grund, 0.22)
    rund(img, 1, 1, 14, 14, 3.5, KONTUR)
    rund(img, 2, 2, 13, 13, 2.5, lambda x, y: misch(oben, unten, (y - 2) / 11))
    for x in range(4, 12):
        img.putpixel((x, 2), hell(grund, 0.45))
    for x in range(4, 12):
        img.putpixel((x, 13), dunkel(grund, 0.4))
    return img


def zeichen(img, muster, farbe=(255, 255, 255, 255)):
    """Weißes Symbol mit dunklem Schatten 1 Pixel nach unten."""
    schatten = (0, 0, 0, 90)
    punkte = [(x, y) for y, z in enumerate(muster) for x, ch in enumerate(z) if ch == "#"]
    for x, y in punkte:
        if (x, y + 1) not in punkte:
            unter = img.getpixel((x, y + 1))
            img.putpixel((x, y + 1), misch(unter, (0, 0, 0, unter[3]), 0.35))
    for x, y in punkte:
        img.putpixel((x, y), farbe)
    return img


def m(*zeilen):  # 16 Spalten, Kachel-Innenfläche liegt bei x/y 2..13
    return [("  " + z + "                ")[:16] for z in ("",) * 3 + zeilen]


SYMBOLE = {
    "zurueck": (c("#5d6678"), m("            ", "     #      ", "    ##      ", "   #######  ", "  ########  ",
                                 "   #######  ", "    ##      ", "     #      ")),
    "info": (c("#ef9a3c"), m("     ##     ", "     ##     ", "            ", "    ###     ", "     ##     ",
                             "     ##     ", "     ##     ", "    ####    ")),
    "start": (c("#43c062"), m("    #       ", "    ##      ", "    ###     ", "    ####    ", "    ####    ",
                              "    ###     ", "    ##      ", "    #       ")),
    "stopp": (c("#e5554a"), m("            ", "   ######   ", "   ######   ", "   ######   ", "   ######   ",
                              "   ######   ", "   ######   ")),
    "intervall": (c("#3f8fe0"), m("    ####    ", "   #    #   ", "  #  #   #  ", "  #  #   #  ", "  #  ### #  ",
                                  "  #      #  ", "   #    #   ", "    ####    ")),
    "suchzeit": (c("#9a63e0"), m("   ######   ", "   #    #   ", "    #  #    ", "     ##     ", "     ##     ",
                                 "    #  #    ", "   # ## #   ", "   ######   ")),
}

ALLE = {}
for name, (grund, muster) in SYMBOLE.items():
    ALLE[name] = zeichen(kachel(grund), muster)

# Farbrausch: Kachel mit vier Farbfeldern
fr = Image.new("RGBA", (16, 16), T)
rund(fr, 1, 1, 14, 14, 3.5, KONTUR)
viertel = [c("#7bd23c"), c("#fbd23e"), c("#3fb0e0"), c("#e04a40")]
rund(fr, 2, 2, 13, 13, 2.5, lambda x, y: viertel[(x >= 8) + 2 * (y >= 8)])
for i in range(2, 14):
    fr.putpixel((7, i), KONTUR); fr.putpixel((i, 7), KONTUR)
ALLE["farbrausch"] = fr

# Farbfelder in der Reihenfolge von Farbe::ALLE, Werte wie Farbe::rgb()
FARBEN = ["#F9FFFE", "#F9801D", "#C74EBD", "#3AB3DA", "#FED83D", "#80C71F", "#F38BAA", "#747C80",
          "#9D9D97", "#169C9C", "#8932B8", "#3C44AA", "#835432", "#5E7C16", "#B02E26", "#3A3A40"]
for i, f in enumerate(FARBEN):
    ALLE["farbe_%d" % i] = kachel(c(f))


def schalter(an):
    img = Image.new("RGBA", (16, 16), T)
    spur = c("#3fbf5c") if an else c("#454b58")
    rund(img, 0, 4, 15, 11, 4, KONTUR)
    rund(img, 1, 5, 14, 10, 3, lambda x, y: misch(hell(spur, 0.15), dunkel(spur, 0.25), (y - 5) / 5))
    kx = 8 if an else 2  # Knopf rechts = an
    knopf = c("#ffffff") if an else c("#b7bcc6")
    rund(img, kx, 5, kx + 5, 10, 3, lambda x, y: misch(knopf, dunkel(knopf, 0.25), (y - 5) / 5))
    return img


ALLE["schalter_an"] = schalter(True)
ALLE["schalter_aus"] = schalter(False)

# Alte Dateien entfernen, damit nichts Verwaistes im Pack bleibt
for alt in ("textures/item/gui", "models/item/gui", "items/gui"):
    shutil.rmtree(os.path.join(ZIEL, "assets", NS, alt), ignore_errors=True)
for n, img in ALLE.items():
    schreibe("assets/%s/textures/item/gui/%s.png" % (NS, n), img)
    schreibe("assets/%s/models/item/gui/%s.json" % (NS, n),
             {"parent": "minecraft:item/generated", "textures": {"layer0": "%s:item/gui/%s" % (NS, n)}})
    schreibe("assets/%s/items/gui/%s.json" % (NS, n),
             {"model": {"type": "minecraft:model", "model": "%s:item/gui/%s" % (NS, n)}})
print(len(ALLE), "Icons, 2 Hintergründe")
