"""Escenario: tiles de la fábrica, fondos con parallax, objetos, HUD y tipografía."""

import math
import random

from pixel import Canvas, dither, mix, rgb, sheet

T = 16
CLEAR = (0, 0, 0, 0)
INK = rgb("#07080f")

UP, RIGHT, DOWN, LEFT = 1, 2, 4, 8


# --- Tiles --------------------------------------------------------------------
def solid_tile(mask, variant):
    """Bloque metálico. `mask` indica qué lados dan al aire."""
    c = Canvas(T, T, rgb("#262b3a"))
    rnd = random.Random(variant * 31 + 7)
    dark, light = rgb("#1c202d"), rgb("#31384b")
    c.rect(0, 0, T, 1, light)
    c.rect(0, 0, 1, T, light)
    c.rect(0, T - 1, T, 1, dark)
    c.rect(T - 1, 0, 1, T, dark)
    if variant == 0:
        for x, y in ((3, 3), (12, 3), (3, 12), (12, 12)):
            c.set(x, y, rgb("#4a5470"))
            c.set(x, y + 1, dark)
    elif variant == 1:
        for y in (5, 8, 11):
            c.rect(3, y, 10, 1, dark)
            c.rect(3, y + 1, 10, 1, light)
    elif variant == 2:
        for i in range(T):
            c.set(i, T - 1 - i, dark)
            c.set(i, min(T - 1, T - i), light)
    for _ in range(5):
        c.set(rnd.randrange(1, 15), rnd.randrange(4, 15), rnd.choice([dark, light, rgb("#3a2f33")]))
    edge, shade = rgb("#6a7793"), rgb("#12151f")
    if mask & LEFT:
        c.rect(0, 0, 1, T, INK)
        c.rect(1, 0, 1, T, edge)
        c.rect(2, 0, 1, T, rgb("#3d465d"))
    if mask & RIGHT:
        c.rect(T - 1, 0, 1, T, INK)
        c.rect(T - 2, 0, 1, T, rgb("#3d465d"))
    if mask & DOWN:
        c.rect(0, T - 1, T, 1, INK)
        c.rect(0, T - 3, T, 2, shade)
    if mask & UP:
        c.rect(0, 0, T, 1, rgb("#dbe4f5"))
        c.rect(0, 1, T, 2, rgb("#8d9bb8"))
        c.rect(0, 3, T, 1, rgb("#566078"))
        c.rect(0, 4, T, 1, INK)
        for x in (3, 11):
            c.set(x, 2, rgb("#566078"))
        if mask & LEFT:
            c.set(0, 0, INK)
        if mask & RIGHT:
            c.set(T - 1, 0, INK)
    return c


def catwalk(left, right):
    c = Canvas(T, T)
    c.rect(0, 0, T, 1, rgb("#ffe08a"))
    c.rect(0, 1, T, 2, rgb("#e0a526"))
    c.rect(0, 3, T, 1, rgb("#7d5512"))
    c.rect(0, 4, T, 1, INK)
    for x in range(T):
        if x % 4 in (0, 1):
            c.rect(x, 1, 1, 2, rgb("#1b1a1f"))
    for x in range(0, T, 8):
        c.line(x, 5, x + 3, 8, rgb("#4b556c"))
        c.line(x + 4, 8, x + 7, 5, rgb("#4b556c"))
    c.rect(0, 9, T, 1, rgb("#39425a"))
    c.rect(0, 10, T, 1, INK)
    for on, x in ((left, 0), (right, T - 2)):
        if on:
            c.rect(x, 0, 2, 11, rgb("#566078"))
            c.rect(x, 0, 2, 1, rgb("#dbe4f5"))
    return c


def toxic(frame):
    c = Canvas(T, T, rgb("#1f8a3b"))
    for x in range(T):
        h = 3 + round(1.4 * math.sin(2 * math.pi * (x / T + frame / 4)))
        c.rect(x, 0, 1, h, CLEAR)
        for y in range(h):
            c.px[y * T + x] = CLEAR
        c.set(x, h, rgb("#e9ff9a"))
        c.set(x, h + 1, rgb("#8df04a"))
        c.set(x, h + 2, rgb("#4ccf3f"))
    bx, by = ((3, 9), (4, 7), (11, 11), (12, 8))[frame]
    c.frame(bx, by, 3, 3, rgb("#8df04a"))
    return c


def toxic_body():
    c = Canvas(T, T)
    for y in range(T):
        for x in range(T):
            c.set(x, y, rgb("#12602c") if dither(x, y, y / T) else rgb("#1f8a3b"))
    return c


def crate():
    c = Canvas(32, 32, rgb("#6b4a2b"))
    for y in range(3, 29, 5):
        c.rect(3, y, 26, 1, rgb("#4a311b"))
        c.rect(3, y + 1, 26, 1, rgb("#86603a"))
    for i in range(3, 29):
        for k, col in ((-1, "#4a311b"), (0, "#a3774a"), (1, "#86603a"), (2, "#4a311b")):
            c.set(i, i + k, rgb(col))
    for k, col in ((0, "#07080f"), (1, "#c9995f"), (2, "#8f683e"), (3, "#4a311b")):
        c.frame(k, k, 32 - 2 * k, 32 - 2 * k, rgb(col))
    for x, y in ((2, 2), (27, 2), (2, 27), (27, 27)):
        c.rect(x, y, 3, 3, rgb("#6a7793"))
        c.set(x, y, rgb("#dbe4f5"))
    c.rect(1, 1, 30, 1, rgb("#f0c78a"))
    return c


def tileset():
    """16 columnas. Filas 0 a 3: bloques por variante. Fila 4: tiles especiales."""
    tiles = [solid_tile(m, v) for v in range(4) for m in range(16)]
    tiles += [catwalk(False, False), catwalk(True, False), catwalk(False, True), catwalk(True, True)]
    tiles += [toxic(i) for i in range(4)] + [toxic_body()]
    tiles += [Canvas(T, T)] * (80 - len(tiles))
    return sheet(tiles, 16)


# --- Fondos -------------------------------------------------------------------
def sky():
    """Noche sobre la zona industrial. Se repite horizontalmente cada 512 px."""
    w, h = 512, 320
    c = Canvas(w, h)
    stops = [(0, "#0b0c1e"), (0.35, "#191a3c"), (0.62, "#3a2350"), (0.82, "#73345a"), (1, "#b4524f")]
    cols = [(p, rgb(q)) for p, q in stops]
    for y in range(h):
        v = min(1, y / 235) * 14
        for x in range(w):
            k = (math.floor(v) + (1 if dither(x, y, v % 1) else 0)) / 14
            for (p0, c0), (p1, c1) in zip(cols, cols[1:]):
                if k <= p1:
                    c.px[y * w + x] = mix(c0, c1, (k - p0) / (p1 - p0))
                    break
            else:
                c.px[y * w + x] = cols[-1][1]
    rnd = random.Random(4)
    for _ in range(110):
        c.set(rnd.randrange(w), int(rnd.random() ** 1.6 * 150), rgb(rnd.choice(["#ffffff", "#9fb0e6", "#6b6fa8"])))
    for y in range(-24, 25):  # Luna.
        for x in range(-24, 25):
            d = math.hypot(x, y)
            if d < 21:
                crater = any(math.hypot(x - a, y - b) < r for a, b, r in ((-7, -5, 5), (6, 6, 4), (8, -8, 3), (-4, 9, 3)))
                c.set(370 + x, 74 + y, rgb("#d8d3c4" if crater else "#fbf6e2"))
            elif d < 24 and (x + y) % 2:
                c.set(370 + x, 74 + y, rgb("#5a4a7a"))
    for depth, base, lo, hi, body, lit in ((0, 236, 30, 95, "#231b3f", "#c98a4f"), (1, 258, 25, 80, "#150f29", "#ffc566")):
        x = 0
        while x < w:
            bw = min(rnd.randrange(18, 42), w - x)
            bh = rnd.randrange(lo, hi)
            c.rect(x, base - bh, bw, h, rgb(body))
            if rnd.random() < 0.4:
                c.rect(x + bw // 2, base - bh - 12, 1, 12, rgb(body))
                c.set(x + bw // 2, base - bh - 12, rgb("#ff4d4d"))
            for wy in range(base - bh + 5, h, 7):
                for wx in range(x + 3, x + bw - 3, 5):
                    if rnd.random() < 0.26:
                        c.rect(wx, wy, 2, 3, rgb(lit))
            x += bw
    return c


def skyline():
    """Siluetas de la fábrica: chimeneas, tanques y cañerías. Se repite cada 512 px."""
    w, h = 512, 320
    c = Canvas(w, h)
    body, rim, dark = rgb("#0f1222"), rgb("#2a3152"), rgb("#0a0c18")
    c.rect(0, 262, w, h, body)
    c.rect(0, 262, w, 1, rim)
    for x, cw, ch in ((30, 18, 170), (62, 14, 135), (300, 20, 185), (336, 14, 150)):
        for y in range(262 - ch, 262):
            flare = round(3 * max(0, (y - 200) / 62))
            c.rect(x - flare, y, cw + 2 * flare, 1, body)
            c.set(x - flare, y, rim)
        c.rect(x - 2, 262 - ch, cw + 4, 5, body)
        c.rect(x - 2, 262 - ch, cw + 4, 1, rim)
        for k in (22, 34):
            c.rect(x, 262 - ch + k, cw, 5, rgb("#4a1c2c"))
        c.rect(x + cw // 2 - 1, 262 - ch - 3, 2, 2, rgb("#ff4d4d"))
    for cx, r, ty in ((130, 30, 190), (200, 26, 205), (430, 36, 180)):  # Tanques.
        for y in range(ty - r // 2, 262):
            half = r if y >= ty else round(r * math.sqrt(max(0, 1 - ((ty - y) / (r / 2)) ** 2)))
            c.rect(cx - half, y, half * 2, 1, body)
            c.set(cx - half, y, rim)
        for y in range(ty, 262, 16):
            c.rect(cx - r, y, 2 * r, 1, rgb("#1a1f38"))
    for y0 in (228, 236):
        c.rect(0, y0, w, 4, dark)
        c.rect(0, y0, w, 1, rim)
    for x in range(12, w, 64):
        c.rect(x, 226, 5, 40, dark)
    for x, y in ((155, 215), (236, 246), (395, 210), (470, 248), (92, 247)):
        c.rect(x, y, 3, 3, rgb("#ffc566"))
    return c


def haze(c):
    """Aclara el fondo: el Ninja va de negro y tiene que recortarse contra la pared."""
    c.px = [mix(p, rgb("#7f90bd"), 0.20) if p[3] else p for p in c.px]
    return c


def back_wall(window):
    """Pared interior, oscura y con poco contraste para que se destaquen los personajes. 128x128."""
    s = 128
    c = Canvas(s, s, rgb("#171b2b"))
    lo, hi = rgb("#111422"), rgb("#1f2539")
    for y in range(0, s, 32):
        off = 32 if (y // 32) % 2 else 0
        c.rect(0, y, s, 1, hi)
        c.rect(0, y + 31, s, 1, lo)
        for x in range(off, s, 64):
            c.rect(x, y, 1, 32, lo)
            c.rect((x + 1) % s, y, 1, 32, hi)
            for px, py in ((5, 5), (59, 5), (5, 27), (59, 27)):
                c.set((x + px) % s, y + py, rgb("#2a3150"))
    if window:
        x0, y0, ww, hh = 24, 20, 80, 58
        c.rect(x0 - 4, y0 - 4, ww + 8, hh + 8, lo)
        c.frame(x0 - 3, y0 - 3, ww + 6, hh + 6, rgb("#323b5a"))
        for y in range(y0, y0 + hh):
            for x in range(x0, x0 + ww):
                c.px[y * s + x] = CLEAR
        for x in range(x0 + 19, x0 + ww - 1, 20):
            c.rect(x, y0, 2, hh, rgb("#242b44"))
        for y in (y0 + 18, y0 + 38):
            c.rect(x0, y, ww, 2, rgb("#242b44"))
        c.rect(x0 - 4, y0 + hh + 1, ww + 8, 3, rgb("#3c4669"))
    else:
        for x, col in ((20, "#232a42"), (30, "#1d2338")):  # Cañerías verticales.
            c.rect(x, 0, 7, s, rgb(col))
            c.rect(x + 1, 0, 1, s, rgb("#364063"))
            c.rect(x + 6, 0, 1, s, lo)
            for y in (24, 88):
                c.rect(x - 1, y, 9, 4, rgb("#2d3553"))
        c.rect(72, 40, 34, 44, lo)  # Tablero eléctrico.
        c.rect(73, 41, 32, 42, rgb("#202740"))
        for i, col in enumerate(("#ff4d4d", "#ffc566", "#5ad16a", "#5ad16a")):
            c.rect(77 + i * 7, 46, 3, 3, rgb(col))
        for y in range(56, 78, 4):
            c.rect(77, y, 24, 1, lo)
    return haze(c)


def column():
    """Columna estructural del interior, 24x128."""
    c = Canvas(24, 128)
    c.rect(0, 0, 24, 128, rgb("#10131f"))
    c.rect(1, 0, 4, 128, rgb("#283048"))
    c.rect(19, 0, 4, 128, rgb("#1c2236"))
    c.rect(1, 0, 1, 128, rgb("#3a4564"))
    for y in range(0, 128, 16):
        c.line(5, y, 18, y + 15, rgb("#222940"))
        c.line(18, y, 5, y + 15, rgb("#1a2034"))
    return haze(c)


# --- Objetos ------------------------------------------------------------------
def lamp():
    """Lámpara colgante con cono de luz tramado. 96x112, anclada arriba al centro."""
    c = Canvas(96, 112)
    for y in range(14, 112):
        half = 7 + (y - 14) * 0.40
        for x in range(96):
            d = abs(x - 47.5) / half
            if d < 1:
                t = (1 - (y - 14) / 98) * (1 - d * d)
                if dither(x, y, t * 0.75):
                    c.set(x, y, (255, 226, 150, 46))
                else:
                    c.set(x, y, (255, 226, 150, 14))
    c.rect(47, 0, 2, 6, rgb("#07080f"))
    for i, y in enumerate(range(6, 12)):
        c.rect(44 - i, y, 8 + 2 * i, 1, rgb("#3c4669" if i else "#6a7793"))
    c.rect(39, 12, 18, 2, rgb("#fff6cf"))
    return c


def fan(frame):
    """Extractor de aire de 48x48."""
    c = Canvas(48, 48)
    for y in range(48):
        for x in range(48):
            dx, dy = x - 23.5, y - 23.5
            d = math.hypot(dx, dy)
            if d > 23.5:
                continue
            if d > 20:
                c.set(x, y, rgb("#3c4669") if dx + dy < 0 else rgb("#232a42"))
            else:
                a = (math.degrees(math.atan2(dy, dx)) + frame * 22.5 + d * 2.2) % 90
                c.set(x, y, rgb("#5a6788") if d < 4 else rgb("#343d5c") if a < 38 else rgb("#0b0d17"))
    for x in (12, 23, 35):
        c.rect(x, 3, 1, 42, rgb("#2d3553"))
    return c


def barrel():
    c = Canvas(20, 26)
    c.rect(1, 1, 18, 24, rgb("#d8962a"))
    c.rect(1, 1, 3, 24, rgb("#f6c65a"))
    c.rect(14, 1, 5, 24, rgb("#8f5d18"))
    for y in (1, 8, 17, 24):
        c.rect(0, y, 20, 1, rgb("#5e3b10"))
    c.rect(6, 10, 7, 6, rgb("#17131a"))
    for x, y in ((9, 11), (8, 13), (10, 13), (9, 12)):
        c.set(x, y, rgb("#8df04a"))
    c.outline(INK)
    return c


def goo():
    """Líquido radioactivo: dos gotas, charco y charco que se seca. Cuadros de 16x8."""
    lit, mid, low = rgb("#e9ff9a"), rgb("#8df04a"), rgb("#2f9e3a")
    out = []
    for w, h in ((5, 5), (4, 6)):
        c = Canvas(16, 8)
        x, y = 8 - w // 2, 7 - h
        c.rect(x, y, w, h, mid)
        for i, j in ((x, y), (x + w - 1, y), (x, y + h - 1), (x + w - 1, y + h - 1)):
            c.px[j * 16 + i] = CLEAR
        c.set(x + 1, y + 1, lit)
        c.rect(x + 1, y + h - 1, w - 2, 1, low)
        out.append(c)
    for w in (15, 9):
        c = Canvas(16, 8)
        c.rect(8 - w // 2, 6, w, 2, mid)
        c.rect(8 - w // 2 + 1, 5, w - 2, 1, lit)
        c.rect(8 - w // 2, 7, w, 1, low)
        c.set(6, 3, mid)
        out.append(c)
    return out


def explosion(frame):
    """Explosión verde de 80x80, seis cuadros."""
    c = Canvas(80, 80)
    rnd = random.Random(9)
    blobs = [(rnd.uniform(0, 2 * math.pi), rnd.uniform(0.3, 1), rnd.uniform(0.5, 1)) for _ in range(16)]
    grow = (10, 20, 27, 31, 34, 36)[frame]
    size = (9, 12, 12, 10, 7, 4)[frame]
    for y in range(80):
        for x in range(80):
            k = min(math.hypot(x - 39.5 - math.cos(a) * grow * r, y - 39.5 - math.sin(a) * grow * r) / (size * z) for a, r, z in blobs)
            if k < 1:
                heat = k + frame * 0.16
                c.set(x, y, rgb("#ffffff" if heat < 0.45 else "#e9ff9a" if heat < 0.8 else "#8df04a" if heat < 1.2 else "#2f9e3a"))
    return c


def exit_door():
    c = Canvas(56, 80)
    c.rect(2, 2, 52, 78, rgb("#39425a"))
    c.frame(2, 2, 52, 78, rgb("#8d9bb8"))
    c.rect(8, 18, 40, 62, rgb("#141827"))
    for x in (9, 29):
        c.rect(x, 19, 18, 61, rgb("#4d5872"))
        c.rect(x, 19, 1, 61, rgb("#8d9bb8"))
        c.rect(x + 3, 26, 12, 14, rgb("#1d8f58"))
        c.rect(x + 3, 26, 12, 1, rgb("#8dffc0"))
    for i in range(0, 52, 8):
        for k in range(4):
            c.rect(3 + i + k, 13 - k, min(4, 50 - i - k), 1, rgb("#f2b632"))
    c.rect(18, 4, 20, 5, rgb("#0c3a26"))
    c.rect(20, 5, 16, 3, rgb("#7dffb4"))
    c.outline(INK)
    return c


def shuriken(frame):
    c = Canvas(12, 12)
    a0 = math.radians(frame * 22.5)
    for y in range(12):
        for x in range(12):
            dx, dy = x - 5.5, y - 5.5
            d = math.hypot(dx, dy)
            a = (math.atan2(dy, dx) + a0) % (math.pi / 2)
            if 1.0 < d < 5.05 * (1 - 0.72 * a / (math.pi / 2)) + 0.4:
                c.set(x, y, rgb("#f4f8ff") if a < 0.45 else rgb("#8fa3c4"))
    c.outline(INK)
    return c


# --- HUD ----------------------------------------------------------------------
def hud_frame():
    """Marco de la barra de vida: 124x18, con hueco útil de 100x8 en (20, 5)."""
    c = Canvas(124, 18)
    c.rect(18, 3, 104, 12, rgb("#8d9bb8"))
    c.rect(19, 4, 102, 10, rgb("#12151f"))
    c.rect(1, 1, 16, 16, rgb("#4a5470"))
    c.frame(1, 1, 16, 16, rgb("#8d9bb8"))
    c.rect(4, 3, 11, 12, rgb("#14161c"))  # Cabeza encapuchada.
    c.rect(5, 3, 8, 1, rgb("#454b5a"))
    c.rect(7, 7, 8, 3, rgb("#eab58c"))
    c.rect(7, 7, 8, 1, rgb("#b67a57"))
    c.rect(10, 8, 2, 1, rgb("#ffffff"))
    c.rect(12, 8, 1, 1, rgb("#0a0a0d"))
    c.outline(INK)
    return c


def shuriken_icons():
    full, empty = shuriken(0), Canvas(12, 12)
    for i, p in enumerate(full.px):
        if p[3]:
            empty.px[i] = rgb("#2c3348") if p != INK else INK
    return sheet([full, empty], 2)


FONT = {
    "A": "0E11111F111111", "B": "1E11111E11111E", "C": "0E11101010110E", "D": "1E11111111111E", "E": "1F10101E10101F",
    "F": "1F10101E101010", "G": "0E11101713110F", "H": "1111111F111111", "I": "0E04040404040E", "J": "0702020202120C",
    "K": "11121418141211", "L": "1010101010101F", "M": "111B1515111111", "N": "11191915131311", "O": "0E11111111110E",
    "P": "1E11111E101010", "Q": "0E11111115120D", "R": "1E11111E141211", "S": "0F10100E01011E", "T": "1F040404040404",
    "U": "1111111111110E", "V": "11111111110A04", "W": "11111115151B11", "X": "11110A040A1111", "Y": "11110A04040404",
    "Z": "1F01020408101F", "0": "0E11131519110E", "1": "040C040404040E", "2": "0E11010204081F", "3": "1F02040201110E",
    "4": "02060A121F0202", "5": "1F101E0101110E", "6": "0608101E11110E", "7": "1F010204080808", "8": "0E11110E11110E",
    "9": "0E11110F01020C", "!": "04040404040004", "?": "0E110102040004", ".": "00000000000C0C", ",": "000000000C0408",
    ":": "000C0C000C0C00", "-": "0000001F000000", "+": "0004041F040400", "/": "01010204081010",
}
CHARS = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!?.,:-+/ÁÉÍÓÚÑ¡¿ "


def font():
    """Celdas de 7x12: tilde en las filas 0 a 2, letra de la 3 a la 9, y contorno de 1 px."""
    cells = []
    for ch in CHARS:
        c = Canvas(7, 12)
        base = {"Á": "A", "É": "E", "Í": "I", "Ó": "O", "Ú": "U", "Ñ": "N", "¡": "!", "¿": "?"}.get(ch, ch)
        rows = [int(FONT[base][i : i + 2], 16) for i in range(0, 14, 2)] if base in FONT else [0] * 7
        if ch in "¡¿":
            rows = [int(f"{r:05b}"[::-1], 2) for r in reversed(rows)]
        for y, r in enumerate(rows):
            for x in range(5):
                if r >> (4 - x) & 1:
                    c.set(x + 1, y + 3, rgb("#ffffff"))
        if ch in "ÁÉÍÓÚ":
            c.set(4, 1, rgb("#ffffff"))
            c.set(3, 2, rgb("#ffffff"))
        if ch == "Ñ":
            for x in (2, 3, 5):
                c.set(x, 1, rgb("#ffffff"))
        c.outline(INK)
        cells.append(c)
    return sheet(cells, 16)
