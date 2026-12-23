"""Personajes: un esqueleto articulado, iluminado como volumen y reducido a rampas de 16 bits.

Ángulos en grados. 0 = el miembro cuelga hacia abajo, positivo = hacia adelante (derecha).
Los personajes miran siempre a la derecha; el juego los espeja.
"""

import math

from pixel import BAYER, Canvas, rgb

FRAME_W, FRAME_H = 128, 112
CX, GROUND = 64, 104  # Centro del cuerpo y línea del piso dentro del cuadro.

OUTLINE = rgb("#040506")


def ramp(*colors):
    return [rgb(c) for c in colors]


# Rampas de 8 tonos: sombras frías, luces apagadas.
BLACK = ramp("#050608", "#090a0d", "#0e1014", "#14171c", "#1c2026", "#2a3037", "#4b565e", "#8496a0")
STEEL = ramp("#0a0c0e", "#14181b", "#20262a", "#313a3f", "#48545a", "#667479", "#8e9c9f", "#c8d2d0")
LEATHER = ramp("#090706", "#120d0a", "#1e1610", "#2d2118", "#3e2e21", "#54402e", "#74593f", "#9b7c5a")
FATIGUE = ramp("#080a09", "#101412", "#1a201c", "#262e28", "#353f37", "#485347", "#66715f", "#909a80")
RUBBER = ramp("#050505", "#0a0b0b", "#111313", "#1a1d1c", "#262a28", "#373c39", "#565d58", "#848c84")
HAZMAT = ramp("#140f05", "#291f0a", "#443411", "#644d18", "#876a20", "#a8862b", "#c7a53f", "#e6cd72")
BRASS = ramp("#0f0b05", "#1c1509", "#2f2410", "#4a3918", "#675022", "#87692f", "#aa8842", "#d2b36a")

NINJA = dict(
    kind="ninja", suit=BLACK, trim=BLACK, boot=BLACK, glove=BLACK, fold=0.10,
    thigh=(4.0, 3.9, 2.7), shin=(2.7, 2.8, 1.7), upper=(2.7, 2.6, 2.1), fore=(2.2, 2.1, 1.6), chest=5.6, waist=3.9, foot=5.2,
)
GUARD = dict(
    kind="guard", suit=FATIGUE, trim=LEATHER, boot=RUBBER, glove=LEATHER, fold=0.13,
    thigh=(4.9, 4.7, 3.5), shin=(3.5, 3.7, 2.7), upper=(3.9, 3.8, 3.0), fore=(3.1, 3.3, 2.5), chest=7.3, waist=6.2, foot=5.8,
)
HAZARD = dict(
    kind="hazmat", suit=HAZMAT, trim=HAZMAT, boot=RUBBER, glove=RUBBER, fold=0.17,
    thigh=(5.2, 5.1, 4.1), shin=(4.1, 4.4, 3.5), upper=(3.8, 3.9, 3.3), fore=(3.3, 3.5, 2.7), chest=6.9, waist=6.4, foot=5.6,
)


def direction(deg):
    r = math.radians(deg)
    return math.sin(r), math.cos(r)


def shade(nx, ny, nz):
    """Luz tenue desde arriba más un contorno frío del lado de atrás."""
    v = 0.10 + 0.52 * max(0.0, -0.30 * nx - 0.72 * ny + 0.50 * nz)
    if nz < 0.72 and -0.75 * nx - 0.60 * ny > 0.42:
        v += 0.42
    if ny > 0.3:
        v -= 0.10 * ny
    return v


def tone(colors, v, x, y):
    k = v * 8 + (BAYER[y % 4][x % 4] / 16 - 0.47) * 0.55
    return colors[max(0, min(7, int(k)))]


class Figure:
    """Dibuja un cuadro a partir de una pose."""

    THIGH, SHIN, TORSO, ARM = 13.0, 12.6, 17.0, 9.0

    def __init__(self, pal, pose):
        self.pal = pal
        self.c = Canvas(FRAME_W, FRAME_H)
        self.dim = 1.0
        self.pose = dict(
            lean=0, head=0, rot=0, hip=None, lift=0, dx=0,
            near_arm=(10, 20), far_arm=(-10, 20), near_leg=(6, 8), far_leg=(-8, 8),
            sword=None, item=None, sweep=None, flash=False, wind=0.0,
        )
        self.pose.update(pose)
        self.solve()

    # --- Cinemática ---------------------------------------------------------
    def solve(self):
        p = self.pose
        legs = {}
        for side in ("near", "far"):
            a, k = p[side + "_leg"]
            d1, d2 = direction(a), direction(a - k)
            knee = (d1[0] * self.THIGH, d1[1] * self.THIGH)
            legs[side] = (knee, (knee[0] + d2[0] * self.SHIN, knee[1] + d2[1] * self.SHIN), a - k)
        grounded = -max(l[1][1] for l in legs.values()) - 2.6
        hip_y = grounded if p["hip"] is None else min(p["hip"], grounded)
        hip = (p["dx"], hip_y - p["lift"])
        self.hip = hip
        self.legs = {s: tuple((hip[0] + q[0], hip[1] + q[1]) for q in l[:2]) + (l[2],) for s, l in legs.items()}
        up = direction(p["lean"])
        self.neck = (hip[0] + up[0] * self.TORSO, hip[1] - up[1] * self.TORSO)
        self.shoulder = (hip[0] + up[0] * (self.TORSO - 2.6), hip[1] - up[1] * (self.TORSO - 2.6))
        self.tilt = p["lean"] * 0.45 + p["head"]
        h = direction(self.tilt)
        self.head_at = (self.neck[0] + h[0] * 5.0, self.neck[1] - h[1] * 5.0)
        self.arms = {}
        for side in ("near", "far"):
            a, e = p[side + "_arm"]
            d1, d2 = direction(a), direction(a + e)
            elbow = (self.shoulder[0] + d1[0] * self.ARM, self.shoulder[1] + d1[1] * self.ARM)
            self.arms[side] = (elbow, (elbow[0] + d2[0] * self.ARM, elbow[1] + d2[1] * self.ARM))
        self.pivot = (hip[0], hip[1] - 5)
        r = math.radians(p["rot"])
        self.cos, self.sin = math.cos(r), math.sin(r)

    def world(self, q):
        x, y = q[0] - self.pivot[0], q[1] - self.pivot[1]
        return CX + self.pivot[0] + x * self.cos - y * self.sin, GROUND + self.pivot[1] + x * self.sin + y * self.cos

    # --- Primitivas ---------------------------------------------------------
    def limb(self, a, b, radii, colors, sep=True, fold=None, boost=0.0):
        """Cápsula con radio variable a lo largo (`radii`), sombreada como volumen y con pliegues."""
        ax, ay = self.world(a)
        bx, by = self.world(b)
        dx, dy = bx - ax, by - ay
        ll = dx * dx + dy * dy or 1e-6
        length = math.sqrt(ll)
        fold = self.pal["fold"] if fold is None else fold
        radii = radii if isinstance(radii, tuple) else (radii, radii)
        m = max(radii) + 2
        for y in range(math.floor(min(ay, by) - m), math.ceil(max(ay, by) + m) + 1):
            for x in range(math.floor(min(ax, bx) - m), math.ceil(max(ax, bx) + m) + 1):
                px, py = x + 0.5, y + 0.5
                t = max(0.0, min(1.0, ((px - ax) * dx + (py - ay) * dy) / ll))
                s = t * (len(radii) - 1)
                i = min(int(s), len(radii) - 2)
                r = radii[i] + (radii[i + 1] - radii[i]) * (s - i)
                ox, oy = px - (ax + dx * t), py - (ay + dy * t)
                d = math.hypot(ox, oy)
                if d <= r:
                    nx, ny = ox / r, oy / r
                    v = shade(nx, ny, math.sqrt(max(0.0, 1 - nx * nx - ny * ny))) + boost
                    across = (ox * dy - oy * dx) / (length or 1)
                    if fold and math.sin(t * length * 1.15 + across * 0.9 + radii[0] * 5) > 0.55:
                        v -= fold
                    self.c.set(x, y, tone(colors, v * self.dim, x, y))
                elif sep and d <= r + 0.8 and self.c.get(x, y)[3]:
                    self.c.set(x, y, OUTLINE)

    def local(self, at, size, tilt, fn):
        """Recorre un cuadrado rotado alrededor de `at`, pasando coordenadas locales a fn."""
        cx, cy = self.world(at)
        a = math.radians(tilt + self.pose["rot"])
        ca, sa = math.cos(a), math.sin(a)
        for y in range(math.floor(cy) - size, math.floor(cy) + size + 1):
            for x in range(math.floor(cx) - size, math.floor(cx) + size + 1):
                px, py = x + 0.5 - cx, y + 0.5 - cy
                c = fn(px * ca + py * sa, -px * sa + py * ca, px, py, x, y)
                if c:
                    self.c.set(x, y, c)

    def dome(self, u, v, rx, ry, px, py, colors, x, y, lift=0.0):
        """Tono de un punto sobre un elipsoide, o nada si cae afuera."""
        e = (u / rx) ** 2 + (v / ry) ** 2
        if e > 1:
            return None
        n = math.sqrt(e) or 1
        d = math.hypot(px, py) or 1
        return tone(colors, shade(px / d * n, py / d * n, math.sqrt(1 - e)) + lift, x, y)

    # --- Partes -------------------------------------------------------------
    def leg(self, side):
        p = self.pal
        self.dim = 1.0 if side == "near" else 0.62
        knee, ankle, shin_a = self.legs[side]
        self.limb(self.hip, knee, p["thigh"], p["suit"])
        self.limb(knee, ankle, p["shin"], p["suit"], sep=False)
        mid = (knee[0] + (ankle[0] - knee[0]) * 0.42, knee[1] + (ankle[1] - knee[1]) * 0.42)
        if p["kind"] == "ninja":  # Vendas en la canilla.
            self.limb(mid, ankle, (p["shin"][1] + 0.1, p["shin"][2] + 0.1), p["suit"], sep=False, fold=0.2, boost=0.05)
        else:
            self.limb(mid, ankle, (p["shin"][2] + 0.8, p["shin"][2] + 0.3), p["boot"], sep=False, fold=0)
        foot = shin_a + 90 if self.pose["hip"] is not None else 90 + max(-45, min(8, shin_a * 0.8))
        d = direction(foot)
        heel = (ankle[0] - d[0] * 1.4, ankle[1] - d[1] * 1.4 + 0.9)
        toe = (ankle[0] + d[0] * p["foot"], ankle[1] + d[1] * p["foot"] + 1.1)
        self.limb(heel, toe, (2.0, 1.9, 1.3), p["boot"], sep=False, fold=0)
        self.dim = 1.0

    def torso(self):
        p = self.pal
        up = direction(self.pose["lean"])
        at = lambda k, side=0.0: (self.hip[0] + up[0] * k + up[1] * side, self.hip[1] - up[1] * k + up[0] * side)
        w, c = p["waist"], p["chest"]
        self.limb(at(1.5), at(11.8), (w, w + 0.2, c), p["suit"])
        if p["kind"] == "ninja":
            self.limb(at(12.5, -2.5), at(6.5, 3.5), (0.9, 0.7), p["suit"], sep=False, fold=0, boost=0.16)  # Solapa cruzada.
            self.limb(at(2.6, -3.6), at(2.6, 3.6), (1.5, 1.5), p["suit"], sep=False, fold=0.2, boost=0.07)
        elif p["kind"] == "guard":  # Delantal de cuero de soldador.
            self.limb(at(-3.5, 1.8), at(9.5, 1.6), (4.4, 4.6, 4.2), LEATHER, sep=False, fold=0.08)
            self.limb(at(3.0, -5.6), at(3.0, 5.8), (0.9, 0.9), RUBBER, sep=False, fold=0)
            self.limb(at(13.0, -2.0), at(9.0, 2.0), (0.8, 0.8), RUBBER, sep=False, fold=0)
        else:  # Cierre y arnés del traje.
            self.limb(at(1.0, 3.6), at(12.0, 3.6), (0.6, 0.6), HAZMAT, sep=False, fold=0, boost=-0.2)
            self.limb(at(2.4, -5.8), at(2.4, 6.0), (1.0, 1.0), RUBBER, sep=False, fold=0)

    def arm(self, side):
        p = self.pal
        self.dim = 1.0 if side == "near" else 0.62
        elbow, hand = self.arms[side]
        self.limb(self.shoulder, elbow, p["upper"], p["suit"])
        self.limb(elbow, hand, p["fore"], p["suit"], sep=False)
        cuff = (elbow[0] + (hand[0] - elbow[0]) * 0.45, elbow[1] + (hand[1] - elbow[1]) * 0.45)
        if p["kind"] == "ninja":
            self.limb(cuff, hand, (p["fore"][1] + 0.1, p["fore"][2] + 0.1), p["suit"], sep=False, fold=0.2, boost=0.05)
        else:
            self.limb(cuff, hand, (p["fore"][2] + 0.6, p["fore"][2] + 0.2), p["glove"], sep=False, fold=0)
        self.dim = 1.0

    def head(self):
        p, n = self.pal, self.neck
        h = direction(self.tilt)
        if p["kind"] == "ninja":
            back = (-h[1], -h[0])
            k = (self.head_at[0] + back[0] * 4.2, self.head_at[1] + back[1] * 4.2 - 1.0)
            for i, (length, drop) in enumerate(((7.5, 3.2), (6.0, 5.4))):  # Puntas del trapo.
                sway = math.sin(self.pose["wind"] + i * 1.3) * 1.6
                self.limb(k, (k[0] - length, k[1] + drop + sway), (1.1, 0.6), p["suit"], sep=False, fold=0)
            self.limb((n[0] - 1.6, n[1] + 1.4), (n[0] + 1.8, n[1] + 1.8), (2.9, 2.7), p["suit"], sep=False, fold=0.14)
            skin, dark = rgb("#a57a5c"), rgb("#5a3c2c")

            def fn(u, v, px, py, x, y):
                if u > -0.2 and -1.7 < v < 0.7 and (u / 4.7) ** 2 + (v / 5.4) ** 2 <= 1:
                    if v < -0.6:
                        return dark if u < 3.4 else rgb("#2c1d16")
                    return rgb("#e9e4d6") if 2.0 < u < 3.0 else rgb("#0a0808") if 3.0 <= u < 4.0 else skin
                return self.dome(u, v, 4.7, 5.4, px, py, p["suit"], x, y)

            self.local(self.head_at, 7, self.tilt, fn)
        elif p["kind"] == "guard":
            self.limb((n[0] - 1.5, n[1] + 1.5), (n[0] + 2.0, n[1] + 1.8), (3.6, 3.4), p["suit"], sep=False)
            glow = rgb("#ffb347") if self.pose["item"] == "charged" else rgb("#c4631c")

            def fn(u, v, px, py, x, y):
                if u > 0.2 and u < 5.6 - max(0, v - 2) * 0.35 and -4.2 < v < 6.4:  # Máscara de soldar.
                    if 2.0 < u and -1.8 < v < -0.4:
                        return glow
                    edge = u < 1.3 or v < -3.2
                    return tone(STEEL, (0.62 if edge else 0.30) - v * 0.022, x, y)
                return self.dome(u, v, 5.2, 5.7, px, py, RUBBER, x, y)

            self.local(self.head_at, 9, self.tilt, fn)
        else:
            self.limb((n[0] - 1.6, n[1] + 1.8), (n[0] + 1.8, n[1] + 2.0), (4.4, 4.2), p["suit"], sep=False)

            def fn(u, v, px, py, x, y):
                if (u - 5.0) ** 2 + (v - 3.2) ** 2 < 5.0:  # Filtro del respirador.
                    return tone(RUBBER, 0.75 if u < 4.2 and v < 2.6 else 0.36, x, y)
                if (u - 1.6) ** 2 + (v - 4.6) ** 2 < 3.0:
                    return tone(RUBBER, 0.55 if v < 4 else 0.25, x, y)
                if u > 0.6 and -2.6 < v < 1.4 and (u / 5.8) ** 2 + (v / 6.2) ** 2 <= 1:  # Visor oscuro.
                    return rgb("#9db07a") if v < -1.4 and 2.4 < u < 4.4 else rgb("#28331f") if v < -0.6 else rgb("#0b0f0a")
                return self.dome(u + 0.3, v, 5.9, 6.4, px, py, p["suit"], x, y)

            self.local(self.head_at, 9, self.tilt, fn)

    def sheath(self, with_handle):
        up = direction(self.pose["lean"])
        side = (up[1], up[0])
        low = (self.hip[0] - side[0] * 9, self.hip[1] - side[1] * 9 + 1)
        high = (self.shoulder[0] - side[0] * 1.5, self.shoulder[1] - side[1] * 1.5 - 5)
        self.limb(low, high, 1.1, BLACK, sep=False, fold=0, boost=0.08)
        if with_handle:
            n = math.hypot(high[0] - low[0], high[1] - low[1])
            d = ((high[0] - low[0]) / n, (high[1] - low[1]) / n)
            self.limb(high, (high[0] + d[0] * 7, high[1] + d[1] * 7), 0.9, BLACK, sep=False, fold=0.25, boost=0.12)
            self.limb((high[0] + d[1] * 1.6, high[1] - d[0] * 1.6), (high[0] - d[1] * 1.6, high[1] + d[0] * 1.6), 0.7, BRASS, sep=False, fold=0)

    def katana(self, angle):
        hand = self.arms["near"][1]
        d = direction(angle)
        n = (d[1], -d[0])
        q = lambda k, s=0.0: self.world((hand[0] + d[0] * k + n[0] * s, hand[1] + d[1] * k + n[1] * s))
        self.c.line(*q(3, 0.9), *q(24, 0.9), rgb("#5b6a70"))
        self.c.line(*q(3), *q(28), rgb("#dfe8e6"))
        grip = lambda k: (hand[0] + d[0] * k, hand[1] + d[1] * k)
        self.limb(grip(-4.5), grip(2), 0.9, BLACK, sep=False, fold=0.25, boost=0.12)
        g = grip(2.6)
        self.limb((g[0] + n[0] * 1.5, g[1] + n[1] * 1.5), (g[0] - n[0] * 1.5, g[1] - n[1] * 1.5), 0.7, BRASS, sep=False, fold=0)

    def pipe(self, angle, charged):
        """Caño de acero pesado, con una llave en la punta."""
        hand = self.arms["near"][1]
        d = direction(angle)
        n = (d[1], -d[0])
        q = lambda k, s=0.0: (hand[0] + d[0] * k + n[0] * s, hand[1] + d[1] * k + n[1] * s)
        self.limb(q(-5), q(19), 1.2, STEEL, sep=False, fold=0)
        self.limb(q(17), q(21), 2.3, STEEL, sep=False, fold=0)
        self.limb(q(20, 2.2), q(23, 2.0), 0.9, STEEL, sep=False, fold=0)
        self.limb(q(20, -2.2), q(23, -2.0), 0.9, STEEL, sep=False, fold=0)
        if charged:  # Destello: aviso de que baja el golpe.
            x, y = self.world(q(21))
            for i, j in ((0, 0), (1, 0), (-1, 0), (0, 1), (0, -1), (2, 0), (-2, 0), (0, 2), (0, -2)):
                self.c.set(math.floor(x) + i, math.floor(y) + j, rgb("#ffe9c2"))

    def pistol(self, angle):
        hand = self.arms["near"][1]
        d = direction(angle)
        n = (d[1], -d[0])
        q = lambda k, s=0.0: (hand[0] + d[0] * k + n[0] * s, hand[1] + d[1] * k + n[1] * s)
        self.limb(q(0, -1.6), q(1, 1.2), 1.1, RUBBER, sep=False, fold=0)
        self.limb(q(0, 1.6), q(8, 1.6), 1.2, STEEL, sep=False, fold=0, boost=-0.04)
        if self.pose["flash"]:  # Fogonazo.
            x0, y0 = self.world(q(10, 1.6))
            for y in range(-6, 7):
                for x in range(-1, 14):
                    r = math.hypot(x * 0.62, y) + abs(math.sin(math.atan2(y, x + 0.1) * 4)) * 2.2
                    if r < 6:
                        self.c.set(math.floor(x0) + x, math.floor(y0) + y, rgb("#fff4cf" if r < 2.8 else "#f0a63a" if r < 4.6 else "#9c4a16"))

    def trail(self, path, t0, t1, thick, strength, side=1):
        """Estela del filo: un borde blanco fino que se deshace hacia adentro."""
        pts = []
        for i in range(121):
            t = t0 + (t1 - t0) * i / 120
            (x, y), (xa, ya), (xb, yb) = path(t), path(t - 0.01), path(t + 0.01)
            dx, dy = xb - xa, yb - ya
            n = math.hypot(dx, dy) or 1
            pts.append((CX + x, GROUND + y, -dy / n * side, dx / n * side, i / 120))
        for y in range(FRAME_H):
            for x in range(FRAME_W):
                q = min(pts, key=lambda p: (p[0] - x - 0.5) ** 2 + (p[1] - y - 0.5) ** 2)
                ox, oy = x + 0.5 - q[0], y + 0.5 - q[1]
                width = thick * math.sin(math.pi * (0.03 + 0.80 * q[4]))
                if abs(ox) > width + 1 or abs(oy) > width + 1:
                    continue
                d = ox * q[2] + oy * q[3]
                if math.hypot(ox, oy) > width + 0.7 or not 0 <= d <= max(width, 1.0):
                    continue
                k = d / max(width, 1.0)
                if d < 1.2 and q[4] > 0.12:
                    self.c.set(x, y, (240, 245, 243, round(250 * strength)))
                else:
                    a = (1 - k) * (0.25 + 0.75 * q[4]) * strength
                    a = min(3, int(a * 4 + BAYER[y % 4][x % 4] / 16)) / 3
                    self.c.set(x, y, (150, 172, 178, round(190 * a)))

    # --- Composición --------------------------------------------------------
    def draw(self):
        p = self.pose
        kind, armed = self.pal["kind"], p["sword"] is not None
        self.arm("far")
        self.leg("far")
        if kind == "ninja":
            self.sheath(not armed)
        self.torso()
        self.leg("near")
        self.head()
        if armed:
            if kind == "ninja":
                self.katana(p["sword"])
            elif kind == "guard":
                self.pipe(p["sword"], p["item"] == "charged")
            else:
                self.pistol(p["sword"])
        self.arm("near")
        if p["item"] == "shuriken":
            hx, hy = self.world(self.arms["near"][1])
            for i, j in ((0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)):
                self.c.set(math.floor(hx) + 2 + i, math.floor(hy) + j, rgb("#b9c6c8"))
        self.c.outline(OUTLINE)
        if p["sweep"]:
            self.trail(*p["sweep"])
        return self.c


def curve(p0, p1, p2):
    """Curva de Bézier de tres puntos."""
    return lambda t: tuple((1 - t) ** 2 * a + 2 * t * (1 - t) * b + t * t * c for a, b, c in zip(p0, p1, p2))


# --- Animaciones ------------------------------------------------------------
def run_cycle(n, swing, bias, flex, rest, extra):
    frames = []
    for i in range(n):
        th = 2 * math.pi * i / n

        def leg(t):
            return (bias + swing * math.sin(t), rest + flex * max(0.0, math.cos(t)))

        pose = dict(near_leg=leg(th), far_leg=leg(th + math.pi))
        pose.update(extra(th))
        frames.append(pose)
    return frames


def ninja_anims():
    tau = 2 * math.pi
    idle = [
        dict(lean=6 + math.sin(tau * i / 6), near_leg=(24, 32), far_leg=(-16, 14), near_arm=(4 + 3 * math.sin(tau * i / 6), 52),
             far_arm=(18, 62))
        for i in range(6)
    ]
    run = run_cycle(8, 48, 12, 84, 14, lambda t: dict(
        lean=25, head=-10, hip=-24.0 - 1.8 * math.cos(2 * t), near_arm=(-12 - 50 * math.sin(t), 78), far_arm=(-12 + 50 * math.sin(t), 78), wind=t * 2))
    air = dict(hip=-30)
    jump = [dict(air, lean=10, near_leg=(68, 92), far_leg=(-14, 28), near_arm=(-40, -14), far_arm=(62, 40)) for i in range(2)]
    fall = [dict(air, lean=4, near_leg=(38, 62), far_leg=(-22, 40), near_arm=(-112 + i * 8, -20), far_arm=(98 - i * 8, 24)) for i in range(2)]
    flip = [dict(hip=-24, rot=i * 60 + 20, lean=38, head=26, near_leg=(112, 122), far_leg=(98, 118), near_arm=(48, 48), far_arm=(58, 40)) for i in range(6)]
    land = [dict(lean=26, near_leg=(58, 92), far_leg=(-6, 74), near_arm=(-48, -10), far_arm=(48, 26))]

    def slashes(legs, body):
        # Medio óvalo delante del cuerpo.
        path = lambda t: (4 + 47 * math.cos(math.radians(118 - 178 * t)), -40 - 44 * math.sin(math.radians(118 - 178 * t)))
        down = [  # Corte descendente.
            dict(lean=-6, near_arm=(-165, -28), sword=-205, far_arm=(30, 50)),
            dict(lean=14, near_arm=(118, 6), sword=112, far_arm=(-20, 20), sweep=(path, 0.0, 0.62, 11, 1.0)),
            dict(lean=20, near_arm=(58, 0), sword=46, far_arm=(-40, 10), sweep=(path, 0.15, 1.0, 11, 0.95)),
            dict(lean=18, near_arm=(42, -4), sword=28, far_arm=(-42, 10), sweep=(path, 0.55, 1.0, 7, 0.45)),
            dict(lean=12, near_arm=(30, 8), sword=30, far_arm=(-24, 20)),
        ]
        # Corte diagonal: de arriba adelante hacia abajo atrás.
        path = curve((44, -62), (62, -6), (-24, -3))
        cross = [
            dict(lean=-4, near_arm=(140, 24), sword=196, far_arm=(-30, 20)),
            dict(lean=12, near_arm=(104, 8), sword=96, far_arm=(-10, 30), sweep=(path, 0.0, 0.55, 10, 1.0)),
            dict(lean=24, near_arm=(34, 0), sword=10, far_arm=(20, 40), sweep=(path, 0.12, 0.95, 9, 1.0)),
            dict(lean=26, near_arm=(4, -6), sword=-34, far_arm=(30, 40), sweep=(path, 0.5, 1.0, 6, 0.45)),
            dict(lean=18, near_arm=(-8, 0), sword=-40, far_arm=(20, 40)),
        ]
        # Corte hacia arriba, solo con el joystick arriba: alcanza a quien esté en una pasarela.
        over = lambda t: (2 + 34 * math.cos(math.radians(-5 + 150 * t)), -52 - 47 * math.sin(math.radians(-5 + 150 * t)))
        rise = [
            dict(lean=12, head=-14, near_arm=(38, 10), sword=70, far_arm=(-20, 30)),
            dict(lean=0, head=-24, near_arm=(122, 14), sword=140, far_arm=(-30, 20), sweep=(over, 0.0, 0.6, 9, 1.0, -1)),
            dict(lean=-6, head=-26, near_arm=(168, 8), sword=184, far_arm=(-34, 20), sweep=(over, 0.1, 1.0, 9, 1.0, -1)),
            dict(lean=-6, head=-22, near_arm=(178, 10), sword=204, far_arm=(-30, 20), sweep=(over, 0.5, 1.0, 6, 0.45, -1)),
            dict(lean=0, head=-14, near_arm=(150, 30), sword=200, far_arm=(-20, 20)),
        ]
        out = []
        for seq in (down, cross, rise):
            out.append([dict(body, **legs, **f) for f in seq])
        return out

    slash1, slash2, up_slash = slashes(dict(near_leg=(44, 46), far_leg=(-34, 12)), {})
    air1, air2, air_up = slashes(dict(near_leg=(62, 96), far_leg=(-8, 62)), dict(hip=-30))
    throw = [
        dict(lean=-4, near_arm=(-140, -40), far_arm=(60, 20), near_leg=(28, 30), far_leg=(-24, 14), item="shuriken"),
        dict(lean=18, near_arm=(88, 4), far_arm=(-50, 0), near_leg=(40, 40), far_leg=(-32, 12)),
        dict(lean=14, near_arm=(66, 0), far_arm=(-40, 10), near_leg=(36, 36), far_leg=(-28, 12)),
    ]
    low = dict(near_leg=(84, 104), far_leg=(8, 104))
    breath = lambda i: dict(low, lean=24 + 2 * i, head=-10)
    crouch = [dict(breath(i), near_arm=(20, 60), far_arm=(40, 50)) for i in (0, 1)]
    # Agachado, la katana barre a lo ancho a la altura de las piernas.
    path = lambda t: (4 + 48 * math.sin(math.pi * t), -19 - 11 * math.cos(math.pi * t))
    crouch_slash = [
        dict(low, lean=14, near_arm=(-60, -30), sword=-104, far_arm=(50, 30)),
        dict(low, lean=30, head=-12, near_arm=(70, 14), sword=94, far_arm=(-30, 10), sweep=(path, 0.0, 0.6, 6, 1.0)),
        dict(low, lean=34, head=-14, near_arm=(62, 16), sword=84, far_arm=(-40, 10), sweep=(path, 0.12, 1.0, 6, 1.0)),
        dict(low, lean=32, head=-12, near_arm=(48, 10), sword=70, far_arm=(-40, 10), sweep=(path, 0.55, 1.0, 5, 0.45)),
        dict(low, lean=28, head=-10, near_arm=(40, 20), sword=66, far_arm=(-10, 30)),
    ]
    crouch_throw = [
        dict(low, lean=12, near_arm=(-120, -30), far_arm=(60, 20), item="shuriken"),
        dict(low, lean=32, head=-12, near_arm=(76, 6), far_arm=(-40, 0)),
        dict(low, lean=30, head=-12, near_arm=(60, 6), far_arm=(-30, 10)),
    ]
    hurt = [dict(hip=-25, lean=-24, head=-12, near_arm=(70, 40), far_arm=(96, 20), near_leg=(44, 30), far_leg=(20, 50))]
    death = [
        hurt[0],
        dict(lean=34, head=26, near_leg=(52, 110), far_leg=(10, 98), near_arm=(20, 20), far_arm=(40, 20)),
        dict(lean=62, head=34, near_leg=(40, 126), far_leg=(18, 108), near_arm=(28, 30), far_arm=(40, 30)),
        dict(hip=-5, lean=84, head=0, near_leg=(-86, 4), far_leg=(-80, 10), near_arm=(74, 20), far_arm=(60, 20)),
    ]
    return dict(idle=idle, run=run, jump=jump, fall=fall, flip=flip, land=land, slash1=slash1, slash2=slash2,
                air_slash1=air1, air_slash2=air2, up_slash=up_slash, air_up_slash=air_up, throw=throw, crouch=crouch, crouch_slash=crouch_slash,
                crouch_throw=crouch_throw, hurt=hurt, death=death)


def guard_anims():
    tau = 2 * math.pi
    idle = [dict(lean=2, near_leg=(10, 10), far_leg=(-12, 8), near_arm=(6 + 2 * math.sin(tau * i / 4), 34), far_arm=(-4, 24), sword=62) for i in range(4)]
    walk = run_cycle(8, 27, 4, 40, 8, lambda t: dict(
        lean=7, hip=-24.5 - 0.8 * math.cos(2 * t), near_arm=(-20 * math.sin(t), 40), far_arm=(20 * math.sin(t), 26), sword=66 - 8 * math.sin(t)))
    windup = [
        dict(lean=-6, near_leg=(26, 26), far_leg=(-20, 10), near_arm=(-120, -20), far_arm=(50, 30), sword=-190),
        dict(lean=-12, near_leg=(30, 30), far_leg=(-24, 10), near_arm=(-150, -24), far_arm=(60, 30), sword=-214, item="charged"),
    ]
    strike = [
        dict(lean=24, near_leg=(48, 48), far_leg=(-34, 10), near_arm=(94, 4), far_arm=(-40, 10), sword=92, item="charged"),
        dict(lean=28, near_leg=(48, 48), far_leg=(-34, 10), near_arm=(58, 0), far_arm=(-44, 10), sword=52, item="charged"),
        dict(lean=18, near_leg=(40, 40), far_leg=(-28, 10), near_arm=(40, 10), far_arm=(-20, 20), sword=44),
    ]
    hurt = [dict(lean=-20, head=-10, near_arm=(60, 40), far_arm=(80, 20), near_leg=(30, 20), far_leg=(-6, 24), sword=130)]
    death = [
        dict(hip=-26, lean=-34, head=-14, near_arm=(90, 20), far_arm=(110, 10), near_leg=(50, 30), far_leg=(24, 40)),
        dict(hip=-14, lean=-62, head=-10, near_arm=(110, 10), far_arm=(130, 10), near_leg=(66, 30), far_leg=(50, 50)),
        dict(hip=-6, lean=-86, head=0, near_arm=(-100, -10), far_arm=(-70, 0), near_leg=(84, 14), far_leg=(78, 30)),
    ]
    return dict(idle=idle, walk=walk, windup=windup, strike=strike, hurt=hurt, death=death)


def hazmat_anims():
    tau = 2 * math.pi
    idle = [dict(lean=4, head=2 * math.sin(tau * i / 4), near_leg=(12, 12), far_leg=(-12, 8), near_arm=(14 + 2 * math.sin(tau * i / 4), 30),
                 far_arm=(24, 40), sword=40) for i in range(4)]
    walk = run_cycle(8, 23, 4, 36, 10, lambda t: dict(
        lean=7, hip=-25.4 - 0.7 * math.cos(2 * t), near_arm=(16 - 8 * math.sin(t), 34), far_arm=(20 + 8 * math.sin(t), 44), sword=46))
    stance = dict(near_leg=(24, 26), far_leg=(-22, 12))
    aim = [
        dict(stance, lean=2, near_arm=(56, 20), far_arm=(50, 40), sword=70),
        dict(stance, lean=5, head=4, near_arm=(88, 2), far_arm=(72, 24), sword=90),
    ]
    shoot = [
        dict(stance, lean=1, head=2, near_arm=(94, 6), far_arm=(78, 28), sword=94, flash=True),
        dict(stance, lean=-3, near_arm=(108, 14), far_arm=(92, 34), sword=114),
        dict(stance, lean=2, near_arm=(76, 10), far_arm=(66, 30), sword=80),
    ]
    hurt = [dict(lean=-20, head=-12, near_arm=(70, 40), far_arm=(80, 20), near_leg=(30, 20), far_leg=(-6, 24), sword=130)]
    death = [
        dict(hip=-28, lean=-30, head=-16, near_arm=(100, 20), far_arm=(110, 10), near_leg=(50, 30), far_leg=(24, 40)),
        dict(hip=-15, lean=-60, head=-10, near_arm=(116, 10), far_arm=(130, 10), near_leg=(66, 30), far_leg=(50, 50)),
        dict(hip=-6, lean=-86, head=0, near_arm=(-100, -10), far_arm=(-70, 0), near_leg=(84, 14), far_leg=(78, 30)),
    ]
    return dict(idle=idle, walk=walk, aim=aim, shoot=shoot, hurt=hurt, death=death)


def render(pal, anims):
    """Devuelve (cuadros, {nombre: (primero, cantidad)})."""
    frames, index = [], {}
    for name, poses in anims.items():
        index[name] = (len(frames), len(poses))
        frames += [Figure(pal, p).draw() for p in poses]
    return frames, index
