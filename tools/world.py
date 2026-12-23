"""Escenario: fábrica decadente, de noche y con lluvia. Tiles, fondos, objetos, HUD y tipografía.

Todo parte de ruido llevado a rampas cortas con tramado, para que tenga textura de 16 bits.
"""

import math
import random

from pixel import BAYER, Canvas, dither, mix, rgb, sheet

T = 16
CLEAR = (0, 0, 0, 0)
INK = rgb("#040506")

UP, RIGHT, DOWN, LEFT = 1, 2, 4, 8


def ramp(*colors):
    return [rgb(c) for c in colors]


SOLID = ramp("#07090a", "#0c0f11", "#111517", "#171c1f", "#1e2427", "#272e31", "#333b3e")
WALL = ramp("#171c1e", "#1d2426", "#242c2e", "#2b3537", "#334042", "#3d4a4b", "#4a5857")
STEEL = ramp("#0a0c0e", "#14181b", "#20262a", "#313a3f", "#48545a", "#667479", "#8e9c9f", "#bcc8c6")
RUST = ramp("#0e0806", "#1c0f0a", "#2e180f", "#452415", "#5e331c", "#7a4626", "#965d35")
WOOD = ramp("#0b0806", "#15100b", "#211911", "#2f2418", "#3f3121", "#53422d", "#6c583e", "#8b7455")
DRUM = ramp("#0d0b06", "#1c170b", "#302712", "#4a3c1a", "#665224", "#836b30", "#a18742")


# --- Ruido --------------------------------------------------------------------
class Noise:
    """Ruido de valores que se repite cada (pw, ph) celdas, para que las texturas empalmen."""

    def __init__(self, seed, pw, ph):
        rnd = random.Random(seed)
        self.pw, self.ph = pw, ph
        self.grid = [[rnd.random() for _ in range(pw)] for _ in range(ph)]

    def at(self, x, y):
        x0, y0 = math.floor(x), math.floor(y)
        fx, fy = x - x0, y - y0
        fx, fy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)
        a, b = self.grid[y0 % self.ph], self.grid[(y0 + 1) % self.ph]
        i, j = x0 % self.pw, (x0 + 1) % self.pw
        return (a[i] + (a[j] - a[i]) * fx) * (1 - fy) + (b[i] + (b[j] - b[i]) * fx) * fy


class Fbm:
    """Suma de octavas de ruido sobre una imagen de w x h. `cell` es el tamaño de la mancha más grande."""

    def __init__(self, seed, w, h, cell, octaves=4, stretch=1.0):
        self.layers = []
        for o in range(octaves):
            pw = max(1, round(w / cell * 2**o))
            ph = max(1, round(h / (cell * stretch) * 2**o))
            self.layers.append((Noise(seed * 101 + o, pw, ph), pw / w, ph / h, 0.5**o))
        self.total = sum(l[3] for l in self.layers)

    def at(self, x, y):
        return sum(n.at(x * sx, y * sy) * a for n, sx, sy, a in self.layers) / self.total


def tone(colors, v, x, y, strength=0.9):
    """Elige un color de la rampa para una luz v entre 0 y 1, con tramado."""
    k = v * len(colors) + (BAYER[y % 4][x % 4] / 16 - 0.47) * strength
    return colors[max(0, min(len(colors) - 1, int(k)))]


# --- Tiles --------------------------------------------------------------------
VARIANTS = 16  # Una textura de 64x64 cortada en 4x4 tiles, para que no se note la repetición.


def solid_texture():
    s = 64
    c = Canvas(s, s)
    big, fine = Fbm(3, s, s, 32), Fbm(5, s, s, 6, 2)
    drip = Fbm(8, s, s, 5, 2, 8)
    for y in range(s):
        for x in range(s):
            v = 0.16 + 0.55 * big.at(x, y) + 0.22 * (fine.at(x, y) - 0.5)
            if drip.at(x, y) > 0.66:
                v -= 0.14
            row = y // 32
            jx, jy = (x + 16 * row) % 32, y % 32
            if jx == 0 or jy == 0:
                v = 0.02
            elif jx == 1 or jy == 1:
                v += 0.13
            c.px[y * s + x] = tone(SOLID, v, x, y)
            if (jx, jy) in ((4, 4), (28, 4), (4, 28), (28, 28)):
                c.px[y * s + x] = SOLID[6]
            elif (jx, jy) in ((4, 5), (28, 5), (4, 29), (28, 29)):
                c.px[y * s + x] = SOLID[0]
            elif big.at(x + 31, y + 17) > 0.70 and fine.at(x, y) > 0.55:
                c.px[y * s + x] = tone(RUST, 0.18 + 0.3 * fine.at(x, y), x, y)
    return c


def solid_tile(texture, wear, mask, variant):
    """Bloque de hormigón y chapa. `mask` indica qué lados dan al aire."""
    ox, oy = variant % 4 * T, variant // 4 * T
    c = Canvas(T, T)
    for y in range(T):
        for x in range(T):
            p = texture.get(ox + x, oy + y)
            # Luz que se apaga al alejarse del borde superior.
            if mask & UP and y < 9:
                p = mix(p, rgb("#46514f"), (9 - y) / 9 * 0.45)
            c.px[y * T + x] = p
    if mask & LEFT:
        c.rect(0, 0, 1, T, INK)
        for y in range(T):
            c.set(1, y, STEEL[4 if wear.at(oy + y, ox) > 0.45 else 3])
    if mask & RIGHT:
        c.rect(T - 1, 0, 1, T, INK)
        c.rect(T - 2, 0, 1, T, SOLID[1])
    if mask & DOWN:
        c.rect(0, T - 1, T, 1, INK)
        for x in range(T):  # Chorreado que cuelga del canto.
            c.rect(x, T - 2 - int(wear.at(ox + x, 7) * 4), 1, 1 + int(wear.at(ox + x, 7) * 4), SOLID[0])
    if mask & UP:
        for x in range(T):
            w = wear.at(ox + x, oy)
            c.set(x, 0, STEEL[6] if w > 0.5 else STEEL[5] if w > 0.34 else RUST[5])
            c.set(x, 1, STEEL[4] if w > 0.42 else RUST[4])
            c.set(x, 2, STEEL[2])
            c.set(x, 3, INK)
            if w > 0.62:
                c.rect(x, 4, 1, 1 + int((w - 0.62) * 22), RUST[2])
        if mask & LEFT:
            c.set(0, 0, INK)
        if mask & RIGHT:
            c.set(T - 1, 0, INK)
    return c


def catwalk(left, right):
    """Pasarela de rejilla oxidada."""
    c = Canvas(T, T)
    wear = Fbm(12, T, T, 5, 2)
    for x in range(T):
        w = wear.at(x, 3)
        c.set(x, 0, STEEL[6] if w > 0.42 else RUST[6])
        c.set(x, 1, STEEL[3] if x % 3 else INK)
        c.set(x, 2, STEEL[2] if x % 3 else INK)
        c.set(x, 3, RUST[4] if w > 0.5 else STEEL[3])
        c.set(x, 4, INK)
    for x in range(0, T, 8):
        c.line(x, 5, x + 3, 8, RUST[3])
        c.line(x + 4, 8, x + 7, 5, STEEL[2])
    c.rect(0, 9, T, 1, STEEL[2])
    c.rect(0, 10, T, 1, INK)
    for on, x in ((left, 0), (right, T - 2)):
        if on:
            c.rect(x, 0, 2, 11, STEEL[3])
            c.rect(x, 0, 2, 1, STEEL[6])
    return c


GOO = ramp("#080d07", "#0e180b", "#162610", "#223915", "#35531b", "#517423", "#7b9c34", "#b4cc62")


def toxic(frame):
    c = Canvas(T, T)
    for x in range(T):
        h = 3 + round(1.2 * math.sin(2 * math.pi * (x / T + frame / 4)))
        for y in range(h, T):
            c.set(x, y, tone(GOO, 0.62 - (y - h) * 0.034, x, y))
        c.set(x, h, GOO[7] if (x * 5 + frame * 3) % 7 < 3 else GOO[6])
        c.set(x, h + 1, GOO[5])
    bx, by = ((3, 9), (4, 8), (11, 11), (12, 9))[frame]
    c.frame(bx, by, 3, 3, GOO[5])
    return c


def toxic_body():
    c = Canvas(T, T)
    for y in range(T):
        for x in range(T):
            c.set(x, y, tone(GOO, 0.24 - y * 0.006, x, y))
    return c


def tileset():
    """16 columnas: una fila por variante de bloque y, al final, los tiles especiales."""
    texture, wear = solid_texture(), Fbm(21, 64, 64, 7, 2)
    tiles = [solid_tile(texture, wear, m, v) for v in range(VARIANTS) for m in range(16)]
    tiles += [catwalk(False, False), catwalk(True, False), catwalk(False, True), catwalk(True, True)]
    tiles += [toxic(i) for i in range(4)] + [toxic_body()]
    tiles += [Canvas(T, T)] * (16 * (VARIANTS + 1) - len(tiles))
    return sheet(tiles, 16)


# --- Fondos -------------------------------------------------------------------
W, H = 512, 320


def sky():
    """Cielo cerrado, con la luna detrás de las nubes y el resplandor sucio de la ciudad."""
    c = Canvas(W, H)
    night = ramp("#07090c", "#0a0d11", "#0e1216", "#13181c", "#191f23", "#20272a", "#293031", "#353a37", "#464538", "#5a5138", "#6f5e39")
    clouds, wisps = Fbm(31, W, H, 128, 5, 0.45), Fbm(33, W, H, 40, 3, 0.35)
    for y in range(H):
        glow = max(0.0, min(1.0, (y - 95) / 150)) ** 1.5
        for x in range(W):
            n = clouds.at(x, y)
            v = 0.10 + 0.36 * n + 0.72 * glow * (0.55 + 0.6 * n)
            d = math.hypot(x - 356, (y - 78) * 1.05)
            veil = max(0.0, (wisps.at(x, y) * 0.5 + n * 0.5 - 0.40) * 5)
            if d < 17:
                v = max(v, 0.95 - veil * 0.5)
                pale = ramp("#20272a", "#3a4240", "#5f6659", "#8b8d78", "#b3b096", "#cdc8ab")
                c.px[y * W + x] = tone(pale, v - 0.10 * (math.hypot(x - 350, y - 74) < 6), x, y)
                continue
            if d < 90:
                v += 0.30 * (1 - d / 90) ** 2 * (1.1 - min(1, veil * 0.5))
            c.px[y * W + x] = tone(night, v, x, y)
    return c


def skyline():
    """Siluetas de la planta: chimeneas con humo, grúa, tanques y cañerías."""
    c = Canvas(W, H)
    rnd = random.Random(6)
    far, body, rim = rgb("#12171a"), rgb("#090c0e"), rgb("#232b2d")
    amber, red = rgb("#a87a34"), rgb("#8e1f1a")
    smoke, puff = Fbm(41, W, H, 48, 4), Fbm(43, W, H, 14, 2)
    stacks = ((34, 15, 176), (66, 11, 142), (306, 17, 196), (338, 12, 158))
    for x0, cw, ch in stacks:  # Humo que se va con el viento.
        for y in range(0, 262 - ch):
            up = (262 - ch - y) / 110
            if up > 1:
                continue
            for x in range(W):
                dx = ((x - (x0 + cw / 2) - up**1.4 * 120 + W / 2) % W) - W / 2
                spread = 6 + up * 34
                v = (1 - abs(dx) / spread) * (1 - up) * 1.3 + (smoke.at(x, y) + puff.at(x, y) * 0.4 - 0.75) * 1.4
                if abs(dx) < spread and v > 0.12:
                    c.set(x, y, (30, 34, 34, (70, 110, 150)[min(2, int(v * 4 + BAYER[y % 4][x % 4] / 16))]))
    x = 0
    while x < W:  # Galpones lejanos, casi sin luces.
        bw, bh = min(rnd.randrange(26, 64), W - x), rnd.randrange(24, 74)
        c.rect(x, 262 - bh, bw, H, far)
        if rnd.random() < 0.5:
            for i in range(0, bw - 7, 8):  # Techo en diente de sierra.
                for k in range(7):
                    c.rect(x + i + k, 262 - bh - k, 1, k, far)
        for _ in range(rnd.randrange(0, 3)):
            c.rect(x + rnd.randrange(3, max(4, bw - 4)), 262 - rnd.randrange(6, bh), 2, 2, rnd.choice([amber, rgb("#5b4a2a")]))
        x += bw
    c.rect(0, 266, W, H, body)
    c.rect(0, 266, W, 1, rim)
    for x, cw, ch in stacks:
        for y in range(262 - ch, 270):
            flare = round(4 * max(0, (y - 190) / 72))
            c.rect(x - flare, y, cw + 2 * flare, 1, body)
            c.set(x - flare, y, rim)
        c.rect(x - 1, 262 - ch, cw + 2, 3, body)
        for k in range(14, ch, 26):
            c.rect(x - 1, 262 - ch + k, cw + 2, 1, rgb("#1a2022"))
        c.set(x + cw // 2, 262 - ch - 1, red)
        c.set(x + cw // 2, 262 - ch, red)
    mast = 226  # Grúa torre reticulada.
    for y in range(96, 268, 6):
        c.rect(mast, y, 1, 6, body)
        c.rect(mast + 6, y, 1, 6, body)
        c.line(mast, y, mast + 6, y + 6, body)
        c.line(mast + 6, y, mast, y + 6, body)
    for x in range(mast - 40, mast + 92, 6):
        c.line(x, 100, x + 6, 100, body)
        c.line(x, 95, x + 6, 95, body)
        c.line(x, 100, x + 3, 95, body)
        c.line(x + 3, 95, x + 6, 100, body)
    c.line(mast + 3, 82, mast - 38, 95, body)
    c.line(mast + 3, 82, mast + 84, 95, body)
    c.rect(mast + 2, 82, 3, 14, body)
    c.rect(mast - 40, 100, 14, 9, body)
    c.rect(mast + 70, 100, 1, 58, body)
    c.rect(mast + 68, 158, 5, 4, body)
    c.set(mast + 3, 81, red)
    for cx, r, ty in ((130, 28, 196), (184, 22, 212), (438, 34, 186)):  # Tanques.
        for y in range(ty - r // 2, 270):
            half = r if y >= ty else round(r * math.sqrt(max(0, 1 - ((ty - y) / (r / 2)) ** 2)))
            c.rect(cx - half, y, half * 2, 1, body)
            c.set(cx - half, y, rim)
        for y in range(ty, 266, 14):
            c.rect(cx - r, y, 2 * r, 1, rgb("#12171a"))
        for y in range(ty - 4, 266, 3):
            c.rect(cx + r - 8, y, 4, 1, rgb("#1a2022"))
    for y0 in (232, 240):
        c.rect(0, y0, W, 4, body)
        c.rect(0, y0, W, 1, rim)
    for x in range(12, W, 64):
        c.rect(x, 230, 4, 40, body)
    for x, y in ((155, 222), (396, 214), (92, 252)):
        c.rect(x, y, 3, 2, amber)
    return c


def rain():
    """Lluvia fina, 512x320, repetible en ambos ejes."""
    c = Canvas(W, H)
    rnd = random.Random(77)
    for _ in range(420):
        x, y, n = rnd.randrange(W), rnd.randrange(H), rnd.randrange(7, 17)
        a = rnd.choice((34, 50, 72))
        for i in range(n):
            c.px[((y + i) % H) * W + (x - i // 5) % W] = (150, 170, 176, a)
    return c


def fog():
    """Niebla baja, 512x96."""
    c = Canvas(W, 96)
    n = Fbm(51, W, 96, 96, 4, 0.5)
    for y in range(96):
        fall = math.sin(math.pi * y / 95) ** 1.3
        for x in range(W):
            v = (n.at(x, y) - 0.36) * 2.4 * fall
            k = int(max(0, min(1, v)) * 5 + BAYER[y % 4][x % 4] / 16)
            if k:
                c.px[y * W + x] = (112, 128, 122, min(k, 5) * 11)
    return c


def vignette():
    """Oscurece los bordes de la pantalla. Se estira al tamaño del lienzo."""
    w, h = 240, 150
    c = Canvas(w, h)
    for y in range(h):
        for x in range(w):
            d = math.hypot((x - w / 2) / (w / 2), (y - h / 2) / (h / 2) * 0.92)
            c.px[y * w + x] = (3, 4, 5, round(max(0.0, min(1.0, (d - 0.62) / 0.78)) ** 1.4 * 215))
    return c


# --- Paredes ------------------------------------------------------------------
def wall_base(seed):
    s = 128
    c = Canvas(s, s)
    big, fine = Fbm(60, s, s, 64), Fbm(61, s, s, 6, 2)
    drip, patch = Fbm(62, s, s, 9, 3, 9), Fbm(63 + seed, s, s, 42, 3)
    for y in range(s):
        for x in range(s):
            v = 0.20 + 0.46 * big.at(x, y) + 0.16 * (fine.at(x, y) - 0.5)
            if drip.at(x, y) > 0.60:
                v -= 0.12
            jx, jy = x % 64, y % 64
            if jx == 0 or jy == 0:
                v = 0.06
            elif jx == 1 or jy == 1:
                v += 0.10
            p = tone(WALL, v, x, y)
            edge = min(x, y, s - 1 - x, s - 1 - y)
            if edge > 5 and patch.at(x, y) > 0.68:  # Revoque caído: asoma el ladrillo.
                bx, by = (x + 5 * (y // 5 % 2)) % 10, y % 5
                p = rgb("#15110f") if bx == 0 or by == 0 else tone(RUST, 0.30 + 0.22 * fine.at(x, y), x, y)
            c.px[y * s + x] = p
    return c


def pipe_v(c, x, w, y0=0, y1=128, rusty=True):
    wear = Fbm(70 + x, 128, 128, 8, 2)
    for y in range(y0, y1):
        for i in range(w):
            v = 0.62 - abs(i / (w - 1) - 0.28) * 0.75
            colors = RUST if rusty and wear.at(x + i, y) > 0.56 else STEEL
            c.set(x + i, y, tone(colors, v * (0.8 if colors is STEEL else 1.0), x + i, y))
    c.rect(x - 1, y0, 1, y1 - y0, rgb("#0c1011"))
    c.rect(x + w, y0, 2, y1 - y0, rgb("#0c1011"))


def wall(kind):
    """Pared interior de 128x128: "plain", "pipes", "window" o "panel"."""
    c = wall_base(dict(plain=0, pipes=1, window=2, panel=3)[kind])
    dark = rgb("#0a0d0e")
    if kind == "pipes":
        pipe_v(c, 22, 9)
        pipe_v(c, 36, 5, rusty=False)
        for y in (18, 82):
            c.rect(19, y, 27, 5, STEEL[2])
            c.rect(19, y, 27, 1, STEEL[4])
            c.rect(19, y + 5, 27, 1, dark)
        for y in range(128):  # Cadena colgando.
            if y % 6 < 4:
                c.set(98 + (y // 6 % 2), y, STEEL[3])
                c.set(100 - (y // 6 % 2), y, STEEL[2])
    elif kind == "window":
        x0, y0, ww, hh = 22, 14, 84, 74
        rnd = random.Random(8)
        c.rect(x0 - 4, y0 - 4, ww + 8, hh + 8, dark)
        for gx in range(6):
            for gy in range(5):
                x, y = x0 + gx * 14, y0 + gy * 15
                state = rnd.choice(["open", "open", "dirty", "dirty", "broken"])
                for j in range(14):
                    for i in range(13):
                        p = CLEAR if state == "open" else (30, 40, 38, 150)
                        if state == "broken" and i + j * 0.7 + (i * 7 + j * 3) % 4 > 11:
                            p = CLEAR
                        if state == "dirty" and (i - j) % 9 < 2:
                            p = (74, 88, 82, 120)
                        c.px[(y + j) * 128 + x + i] = p
        c.rect(x0 - 4, y0 + hh + 3, ww + 8, 2, STEEL[4])
        c.rect(x0 - 4, y0 + hh + 5, ww + 8, 1, dark)
        for x in (30, 57, 88):  # Óxido que chorrea del marco.
            for y in range(94, 94 + 12 + x % 13):
                c.set(x, y, (69, 36, 21, 170))
    elif kind == "panel":
        c.rect(70, 34, 36, 54, dark)
        for y in range(35, 87):
            for x in range(71, 105):
                c.set(x, y, tone(STEEL, 0.34 - (y - 35) * 0.003, x, y))
        c.rect(71, 35, 34, 1, STEEL[4])
        c.rect(87, 36, 1, 51, dark)
        for i, col in enumerate(("#8e1f1a", "#2a2f2c", "#a87a34")):
            c.rect(75 + i * 4, 40, 2, 2, rgb(col))
        for y in range(62, 82, 3):
            c.rect(75, y, 9, 1, dark)
        c.rect(92, 46, 8, 11, rgb("#5f4c1e"))
        for x, y in ((96, 48), (95, 49), (95, 50), (94, 51), (96, 51), (95, 52), (95, 53), (94, 54)):
            c.set(x, y, INK)
        c.rect(84, 88, 3, 40, STEEL[1])
        c.rect(84, 88, 1, 40, STEEL[3])
        for x in range(8, 52):  # Conductos que cruzan.
            c.set(x, 100, STEEL[1])
    return c


def column():
    """Viga de acero remachada, 24x128."""
    c = Canvas(24, 128)
    wear = Fbm(81, 128, 128, 12, 3)
    for y in range(128):
        for x in range(24):
            flange = x < 6 or x >= 18
            v = (0.46 if x < 6 else 0.26 if flange else 0.12) - (0.12 if x in (5, 23) else 0) + (0.16 if x == 0 else 0)
            colors = RUST if wear.at(x, y) > 0.55 else STEEL
            c.px[y * 24 + x] = tone(colors, v + (wear.at(x, y) - 0.5) * 0.2, x, y)
        c.set(6, y, INK)
    for y in range(6, 128, 16):
        for x in (2, 20):
            c.set(x, y, STEEL[5])
            c.set(x, y + 1, INK)
    return c


# --- Objetos ------------------------------------------------------------------
def lamp():
    """Lámpara de sodio con cono de luz sucio. 128x144, anclada arriba al centro."""
    w, h = 128, 144
    c = Canvas(w, h)
    dust = Fbm(91, w, h, 22, 3)
    for y in range(12, h):
        half = 6 + (y - 12) * 0.42
        for x in range(w):
            d = abs(x - w / 2 + 0.5) / half
            if d < 1:
                v = (1 - (y - 12) / (h - 12)) ** 1.2 * (1 - d * d) * (0.65 + 0.7 * dust.at(x, y))
                k = int(v * 6 + BAYER[y % 4][x % 4] / 16)
                if k:
                    c.set(x, y, (214, 150, 66, min(k, 6) * 15))
    m = w // 2
    c.rect(m - 1, 0, 2, 5, INK)
    for i, y in enumerate(range(5, 10)):
        c.rect(m - 3 - i, y, 6 + 2 * i, 1, STEEL[1 if i > 1 else 3])
    c.rect(m - 7, 10, 14, 1, rgb("#ffe3a6"))
    c.rect(m - 6, 11, 12, 1, rgb("#e0a24a"))
    return c


def fan(frame):
    """Extractor industrial de 64x64 con luz fría del otro lado."""
    s = 64
    c = Canvas(s, s)
    grime = Fbm(95, s, s, 9, 2)
    for y in range(s):
        for x in range(s):
            dx, dy = x - 31.5, y - 31.5
            d = math.hypot(dx, dy)
            if d > 31.5:
                continue
            if d > 27:
                v = 0.30 + 0.35 * max(0, (-dx - dy) / d) + (grime.at(x, y) - 0.5) * 0.3
                c.set(x, y, tone(RUST if grime.at(x, y) > 0.62 else STEEL, v, x, y))
            else:
                a = (math.degrees(math.atan2(dy, dx)) + frame * 18 + d * 1.6) % 72
                if d < 6:
                    c.set(x, y, tone(STEEL, 0.42 - (dx + dy) * 0.03, x, y))
                elif a < 42:
                    c.set(x, y, tone(STEEL, 0.10 + a * 0.004, x, y))
                else:
                    c.set(x, y, tone(ramp("#141b1d", "#1f2a2c", "#2e3c3d", "#425352"), 0.9 - d * 0.02, x, y))
    for k in (10, 20, 31, 43, 53):
        half = round(math.sqrt(max(0, 27**2 - (k - 31.5) ** 2)))
        c.rect(k, 32 - half, 1, 2 * half, INK)
    return c


def barrel():
    """Tacho de residuos, abollado y con pérdidas."""
    c = Canvas(20, 26)
    wear = Fbm(97, 32, 32, 7, 2)
    for y in range(1, 25):
        for x in range(1, 19):
            v = 0.72 - abs((x - 1) / 17 - 0.26) * 0.85 + (wear.at(x, y) - 0.5) * 0.3
            c.set(x, y, tone(RUST if wear.at(x, y) > 0.58 else DRUM, v, x, y))
    for y in (1, 8, 17, 24):
        c.rect(0, y, 20, 1, DRUM[1])
        c.rect(2, y, 6, 1, DRUM[5])
    c.rect(5, 10, 9, 6, rgb("#0d0c08"))
    for x, y in ((9, 10), (8, 11), (9, 11), (10, 11), (7, 13), (8, 13), (10, 13), (11, 13), (7, 14), (11, 14)):
        c.set(x, y, DRUM[6])
    for x, y0, n in ((14, 2, 7), (15, 2, 12), (3, 18, 5)):  # Pérdidas.
        for y in range(y0, y0 + n):
            c.set(x, y, GOO[6 if y > y0 + n - 3 else 5])
    c.outline(INK)
    return c


def crate():
    """Cajón de madera húmeda con herrajes."""
    s = 32
    c = Canvas(s, s)
    grain, spots = Fbm(99, s, s, 16, 3, 0.16), Fbm(98, s, s, 9, 2)
    for y in range(s):
        for x in range(s):
            v = 0.24 + 0.42 * grain.at(x, y) - (0.14 if spots.at(x, y) > 0.6 else 0) + (0.10 if y < 8 else 0)
            if y % 8 == 0:
                v = 0.02
            elif y % 8 == 1:
                v += 0.12
            if x in (1, 2, 3, 4, 27, 28, 29, 30) or abs(x - y) < 3:
                v = 0.34 + 0.34 * grain.at(y, x) + (0.10 if x in (1, 27) or x - y == 2 else 0) - (0.2 if x in (4, 30) or x - y == -2 else 0)
            c.px[y * s + x] = tone(WOOD, v, x, y)
    for x, y in ((1, 1), (25, 1), (1, 25), (25, 25)):
        for j in range(6):
            for i in range(6):
                c.set(x + i, y + j, tone(STEEL, 0.40 - (i + j) * 0.025, i, j))
        c.set(x + 2, y + 2, STEEL[6])
    c.rect(1, 0, 30, 1, WOOD[6])
    c.frame(0, 0, s, s, INK)
    c.rect(1, 0, 30, 1, WOOD[6])
    return c


def goo():
    """Líquido radioactivo: dos gotas, charco y charco que se seca. Cuadros de 16x8."""
    out = []
    for w, h in ((4, 4), (3, 5)):
        c = Canvas(16, 8)
        x, y = 8 - w // 2, 7 - h
        c.rect(x, y, w, h, GOO[5])
        c.px[y * 16 + x] = c.px[y * 16 + x + w - 1] = CLEAR
        c.set(x + 1, y + 1, GOO[7])
        c.rect(x, y + h - 1, w, 1, GOO[3])
        out.append(c)
    for w, bright in ((15, 1), (11, 0)):
        c = Canvas(16, 8)
        x = 8 - w // 2
        c.rect(x, 6, w, 2, GOO[4])
        c.rect(x + 1, 5, w - 2, 1, GOO[6 + bright] if bright else GOO[5])
        c.rect(x, 7, w, 1, GOO[2])
        if bright:
            c.set(6, 3, GOO[5])
            c.set(10, 4, GOO[6])
        out.append(c)
    return out


def explosion(frame):
    """Bola de fuego sucia que se vuelve humo. Ocho cuadros de 112x112."""
    s = 112
    c = Canvas(s, s)
    n, m = Fbm(110 + frame, s, s, 30, 4), Fbm(130, s, s, 12, 2)
    radius = (13, 27, 36, 41, 45, 48, 50, 52)[frame]
    fire = ramp("#1a0d08", "#3b170b", "#6b2a0f", "#a34a14", "#d37e25", "#efb54c", "#fff0c0", "#fffbe8")
    smoke = ramp("#0a0c0b", "#111413", "#191d1b", "#232825", "#2f3530")
    for y in range(s):
        for x in range(s):
            dx, dy = x - s / 2 + 0.5, y - s / 2 + 0.5 + frame * 1.5
            d = math.hypot(dx, dy) / radius
            v = n.at(x, y) * 1.5 + 0.25 - d * 1.05
            if v <= 0.10:
                continue
            heat = v * 1.25 + (0.62, 0.42, 0.18, -0.06, -0.30, -0.6, -1, -1)[frame]
            if heat > 0.16:
                p = tone(fire, heat, x, y)
                if m.at(x, y) > 0.60 and heat < 0.75:
                    p = tone(GOO, 0.45 + heat * 0.5, x, y)
                c.set(x, y, p)
            else:
                solid = min(1.0, v * 2.2) * (1, 1, 1, 0.95, 0.8, 0.62, 0.42, 0.22)[frame]
                if dither(x, y, solid):
                    c.set(x, y, tone(smoke, 0.25 + v * 0.8, x, y))
    return c


def exit_door():
    """Portón del montacargas."""
    c = Canvas(56, 80)
    wear = Fbm(140, 64, 80, 12, 3)
    for y in range(2, 80):
        for x in range(2, 54):
            frame = x < 8 or x >= 48 or y < 18
            v = 0.40 if frame else 0.30 - 0.12 * ((x - 8) % 20 > 16) + 0.10 * (y % 10 == 0) - 0.12 * (y % 10 == 9)
            c.set(x, y, tone(RUST if wear.at(x, y) > 0.6 else STEEL, v + (wear.at(x, y) - 0.5) * 0.3, x, y))
    c.rect(8, 18, 40, 1, INK)
    c.rect(27, 18, 2, 62, INK)
    for i in range(0, 48, 8):
        for k in range(4):
            c.rect(4 + i + k, 14 - k, min(4, 49 - i - k), 1, rgb("#7d6426"))
    c.rect(20, 4, 16, 5, INK)
    c.rect(21, 5, 14, 3, rgb("#7fae6a"))
    c.rect(21, 5, 14, 1, rgb("#c6e6ac"))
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
                c.set(x, y, rgb("#d5dedc") if a < 0.45 else rgb("#66757a"))
    c.outline(INK)
    return c


def bullet():
    """Bala trazadora, 14x5, apuntando a la derecha."""
    c = Canvas(14, 5)
    for x in range(14):
        c.set(x, 2, (255, 214, 130, 40 + x * 14) if x < 9 else rgb("#fff3cf"))
    for x in range(8, 13):
        c.set(x, 1, rgb("#d08a3a"))
        c.set(x, 3, rgb("#a35a20"))
    c.set(13, 2, rgb("#ffffff"))
    return c


# --- HUD ----------------------------------------------------------------------
def hud_frame():
    """Marco de la barra de vida: 108x12, con hueco útil de 100x5 en (4, 3)."""
    c = Canvas(108, 12)
    for y in range(1, 10):
        for x in range(1, 107):
            c.set(x, y, tone(STEEL, 0.42 - y * 0.03, x, y))
    c.rect(3, 2, 102, 7, INK)
    c.rect(1, 1, 106, 1, STEEL[5])
    for x in (1, 106):
        c.set(x, 5, STEEL[6])
    c.outline(INK)
    return c


def shuriken_icons():
    full, empty = shuriken(0), Canvas(12, 12)
    for i, p in enumerate(full.px):
        if p[3]:
            empty.px[i] = rgb("#1f2628") if p != INK else INK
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
