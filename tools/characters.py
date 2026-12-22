"""Personajes: un esqueleto articulado dibujado como pixel art.

Ángulos en grados. 0 = el miembro cuelga hacia abajo, positivo = hacia adelante (derecha).
Los personajes miran siempre a la derecha; el juego los espeja.
"""

import math

from pixel import Canvas, rgb

FRAME_W, FRAME_H = 128, 80
CX, GROUND = 64, 72  # Centro del cuerpo y línea del piso dentro del cuadro.

OUTLINE = rgb("#07080f")


def ramp(*colors):
    return [rgb(c) for c in colors]


NINJA = dict(
    suit=ramp("#12152a", "#232a4a", "#38436e", "#6379b4"),
    far=ramp("#0d0f1e", "#161a30", "#222945", "#2f3960"),
    pad=ramp("#2a2d38", "#474c5c", "#6d7488", "#a8b2c8"),
    boot=ramp("#1a1c26", "#30333f", "#4d5262", "#7c8398"),
    sole=rgb("#dfe6f2"),
    cloth=ramp("#6e0f22", "#b0182f", "#e62e40", "#ff6a5e"),
    widths=dict(thigh=(4.3, 3.3), shin=(3.2, 2.3), upper=(3.0, 2.5), fore=(2.4, 2.0), chest=6.2, waist=4.4),
    kind="ninja",
)

GUARD = dict(
    suit=ramp("#2b2620", "#4c4438", "#6e6352", "#978a72"),
    far=ramp("#1d1a16", "#332e26", "#4a4337", "#5f5646"),
    pad=ramp("#7a3208", "#c25511", "#f07c1e", "#ffae4d"),
    boot=ramp("#17120f", "#2c241d", "#463a2f", "#665646"),
    sole=rgb("#191512"),
    cloth=ramp("#8a6a08", "#c99a10", "#f5c928", "#fff08a"),
    widths=dict(thigh=(5.0, 4.0), shin=(3.9, 3.0), upper=(3.9, 3.2), fore=(3.2, 2.7), chest=8.0, waist=6.6),
    kind="guard",
)


def direction(deg):
    r = math.radians(deg)
    return math.sin(r), math.cos(r)


class Figure:
    """Dibuja un cuadro a partir de una pose."""

    def __init__(self, pal, pose):
        self.pal = pal
        self.c = Canvas(FRAME_W, FRAME_H)
        self.pose = dict(
            lean=0, head=0, rot=0, hip=None, lift=0, dx=0,
            near_arm=(10, 20), far_arm=(-10, 20), near_leg=(6, 8), far_leg=(-8, 8),
            sword=None, scarf=(-70, 0.35, 0), item=None, slash=None, blink=False,
        )
        self.pose.update(pose)
        self.solve()

    # --- Cinemática ---------------------------------------------------------
    def solve(self):
        p = self.pose
        thigh, shin = 12.0, 11.5
        legs = {}
        for side in ("near", "far"):
            a, k = p[side + "_leg"]
            d1, d2 = direction(a), direction(a - k)
            knee = (d1[0] * thigh, d1[1] * thigh)
            legs[side] = (knee, (knee[0] + d2[0] * shin, knee[1] + d2[1] * shin), a - k)
        grounded = -max(l[1][1] for l in legs.values()) - 3.0
        hip_y = grounded if p["hip"] is None else min(p["hip"], grounded)
        hip = (p["dx"], hip_y - p["lift"])
        self.hip = hip
        self.legs = {s: tuple((hip[0] + q[0], hip[1] + q[1]) for q in l[:2]) + (l[2],) for s, l in legs.items()}
        up = direction(p["lean"])
        self.neck = (hip[0] + up[0] * 17, hip[1] - up[1] * 17)
        self.shoulder = (hip[0] + up[0] * 14.5, hip[1] - up[1] * 14.5)
        tilt = p["lean"] * 0.45 + p["head"]
        h = direction(tilt)
        self.head_at = (self.neck[0] + h[0] * 5.6, self.neck[1] - h[1] * 5.6)
        self.tilt = tilt
        self.arms = {}
        for side in ("near", "far"):
            a, e = p[side + "_arm"]
            d1, d2 = direction(a), direction(a + e)
            elbow = (self.shoulder[0] + d1[0] * 8.5, self.shoulder[1] + d1[1] * 8.5)
            self.arms[side] = (elbow, (elbow[0] + d2[0] * 8.5, elbow[1] + d2[1] * 8.5))
        # Giro de todo el cuerpo (voltereta, caída).
        self.pivot = (hip[0], hip[1] - 5)
        r = math.radians(p["rot"])
        self.cos, self.sin = math.cos(r), math.sin(r)

    def world(self, q):
        """De coordenadas del personaje a píxeles del cuadro, aplicando el giro."""
        x, y = q[0] - self.pivot[0], q[1] - self.pivot[1]
        return (
            CX + self.pivot[0] + x * self.cos - y * self.sin,
            GROUND + self.pivot[1] + x * self.sin + y * self.cos,
        )

    # --- Primitivas ---------------------------------------------------------
    def limb(self, a, b, ra, rb, tones, sep=True):
        """Cápsula de radio variable, sombreada con luz desde arriba a la izquierda."""
        ax, ay = self.world(a)
        bx, by = self.world(b)
        dx, dy = bx - ax, by - ay
        ll = dx * dx + dy * dy or 1e-6
        m = max(ra, rb) + 2
        for y in range(math.floor(min(ay, by) - m), math.ceil(max(ay, by) + m) + 1):
            for x in range(math.floor(min(ax, bx) - m), math.ceil(max(ax, bx) + m) + 1):
                px, py = x + 0.5, y + 0.5
                t = max(0.0, min(1.0, ((px - ax) * dx + (py - ay) * dy) / ll))
                r = ra + (rb - ra) * t
                ox, oy = px - (ax + dx * t), py - (ay + dy * t)
                d = math.hypot(ox, oy)
                if d <= r:
                    lit = (-0.45 * ox - 0.85 * oy) / r
                    tone = 3 if lit > 0.72 else 2 if lit > 0.12 else 1 if lit > -0.55 else 0
                    self.c.set(x, y, tones[tone])
                elif sep and d <= r + 0.9 and self.c.get(x, y)[3]:
                    self.c.set(x, y, OUTLINE)

    def local(self, at, w, h, tilt, fn):
        """Recorre un rectángulo centrado en `at` y rotado, pasando coordenadas locales a fn."""
        cx, cy = self.world(at)
        a = math.radians(tilt + self.pose["rot"])
        ca, sa = math.cos(a), math.sin(a)
        m = math.ceil(math.hypot(w, h) / 2) + 2
        for y in range(math.floor(cy) - m, math.floor(cy) + m + 1):
            for x in range(math.floor(cx) - m, math.floor(cx) + m + 1):
                px, py = x + 0.5 - cx, y + 0.5 - cy
                c = fn(px * ca + py * sa, -px * sa + py * ca, px, py)
                if c:
                    self.c.set(x, y, c)

    # --- Partes -------------------------------------------------------------
    def scarf(self):
        base, amp, phase = self.pose["scarf"]
        for k, (n, off) in enumerate(((6, 0.0), (5, 1.4))):
            q = (self.neck[0] - 2.5, self.neck[1] + 1)
            for i in range(n):
                a = base + (10 if k else -4) + math.degrees(amp) * math.sin(phase + off - i * 0.95) * (0.5 + i * 0.22)
                d = direction(a)
                nxt = (q[0] + d[0] * 4.6, q[1] + d[1] * 4.6)
                self.limb(q, nxt, 2.5 - i * 0.18, 2.3 - i * 0.18, self.pal["cloth"] if k == 0 else [self.pal["cloth"][0]] * 2 + self.pal["cloth"][1:3], sep=False)
                q = nxt

    def leg(self, side):
        p, w = self.pal, self.pal["widths"]
        tones = p["suit"] if side == "near" else p["far"]
        boot = p["boot"] if side == "near" else p["far"]
        knee, ankle, shin_a = self.legs[side]
        self.limb(self.hip, knee, *w["thigh"], tones)
        self.limb(knee, ankle, *w["shin"], tones, sep=False)
        mid = ((knee[0] + ankle[0]) / 2, (knee[1] + ankle[1]) / 2)
        self.limb(mid, ankle, w["shin"][1] + 0.5, w["shin"][1] + 0.3, boot, sep=False)
        if side == "near":
            self.limb(knee, (knee[0] + 0.4, knee[1] + 1.5), 2.2, 1.7, p["pad"], sep=False)
        # El pie acompaña a la canilla, pero en el piso queda apoyado.
        foot = shin_a + 90 if self.pose["hip"] is not None else 90 + max(-45, min(10, shin_a * 0.8))
        d = direction(foot)
        heel = (ankle[0] - d[0] * 1.2, ankle[1] - d[1] * 1.2 + 1)
        toe = (ankle[0] + d[0] * 5.0, ankle[1] + d[1] * 5.0 + 1)
        self.limb(heel, toe, 2.1, 1.7, boot, sep=False)
        n = direction(foot - 90)
        a, b = (self.world((q[0] + n[0] * 1.5, q[1] + n[1] * 1.5)) for q in (heel, toe))
        sole = p["sole"] if side == "near" else p["far"][3]
        self.c.line(math.floor(a[0]), math.floor(a[1]), math.floor(b[0]), math.floor(b[1]), sole)

    def torso(self):
        p, w = self.pal, self.pal["widths"]
        up = direction(self.pose["lean"])
        chest = (self.hip[0] + up[0] * 11.5, self.hip[1] - up[1] * 11.5)
        waist = (self.hip[0] + up[0] * 1.5, self.hip[1] - up[1] * 1.5)
        self.limb(waist, chest, w["waist"], w["chest"], p["suit"])
        if p["kind"] == "ninja":
            a = (chest[0] + 1.5, chest[1] - 1)
            self.limb(a, (a[0] - up[0] * 4, a[1] + up[1] * 4), 3.4, 2.8, p["pad"], sep=False)
            self.limb((waist[0] - 3.4, waist[1] + 0.5), (waist[0] + 3.4, waist[1] + 0.5), 1.4, 1.4, p["cloth"], sep=False)
        else:
            self.limb((waist[0], waist[1] - 2), chest, w["waist"] + 0.4, w["chest"] + 0.3, p["pad"], sep=False)
            for k in (2.5, 6.5):  # Bandas reflectivas del chaleco.
                q = (self.hip[0] + up[0] * (k + 1.5), self.hip[1] - up[1] * (k + 1.5))
                a, b = self.world((q[0] - 6.4, q[1])), self.world((q[0] + 6.4, q[1]))
                self.c.line(a[0], a[1], b[0] - 1, b[1], rgb("#f6f3c4"))

    def arm(self, side):
        p, w = self.pal, self.pal["widths"]
        tones = p["suit"] if side == "near" else p["far"]
        elbow, hand = self.arms[side]
        self.limb(self.shoulder, elbow, *w["upper"], tones)
        self.limb(elbow, hand, *w["fore"], tones, sep=False)
        mid = ((elbow[0] + hand[0]) / 2, (elbow[1] + hand[1]) / 2)
        self.limb(mid, hand, w["fore"][1] + 0.4, w["fore"][1] + 0.4, p["pad"] if side == "near" else p["far"], sep=False)
        if p["kind"] == "ninja" and side == "near":
            self.limb(self.shoulder, (self.shoulder[0], self.shoulder[1] + 0.8), 2.6, 2.4, p["pad"], sep=False)

    def head(self):
        p = self.pal
        blink = self.pose["blink"]
        if p["kind"] == "ninja":
            glow, core = rgb("#23c8e8"), rgb("#c9fbff")

            def fn(u, v, x, y):
                e = (u / 6.4) ** 2 + (v / 6.6) ** 2
                if e > 1:
                    return None
                if u > 0.2 and -1.9 < v < 0.9:
                    return p["suit"][0] if blink else core if -1.1 < v < 0.1 and u > 1.2 else glow
                if u > -1.2 and -2.9 < v < 1.9:
                    return p["suit"][0]
                lit = (-0.45 * x - 0.85 * y) / 6.5
                return p["suit"][3 if lit > 0.68 else 2 if lit > 0.15 else 1 if lit > -0.6 else 0]

            self.local(self.head_at, 13, 13, self.tilt, fn)
            # Bufanda alrededor del cuello.
            n = self.neck
            self.limb((n[0] - 3, n[1] + 0.8), (n[0] + 3.2, n[1] + 1.2), 2.5, 2.4, p["cloth"], sep=False)
        else:
            lens = rgb("#ff3b2f")

            def fn(u, v, x, y):
                if -8.6 < u < 9.4 and -2.6 < v < -0.9:  # Ala del casco.
                    return p["cloth"][1]
                if v <= -2.4 and (u / 7.4) ** 2 + ((v + 1.5) / 6.6) ** 2 <= 1:
                    if abs(u) < 1.1:
                        return p["cloth"][3]
                    return p["cloth"][3 if u < -3.2 and v < -4.5 else 2 if v < -3.6 else 1]
                if (u / 6.2) ** 2 + (v / 6.8) ** 2 > 1:
                    return None
                if u > 1.4 and -0.6 < v < 1.9:
                    return rgb("#ffd0a8") if u > 3.4 and v < 0.6 else lens
                if u > 1.5 and v >= 1.9:  # Filtro de la máscara antigás.
                    return p["boot"][3 if int(v) % 2 else 1]
                return p["boot"][2 if x < -1 else 1]

            self.local(self.head_at, 20, 18, self.tilt, fn)

    def sheath(self, with_handle):
        up = direction(self.pose["lean"])
        side = (up[1], up[0])
        low = (self.hip[0] - side[0] * 9, self.hip[1] - side[1] * 9 + 1)
        high = (self.shoulder[0] - side[0] * 1, self.shoulder[1] - side[1] * 1 - 5)
        self.limb(low, high, 1.5, 1.5, ramp("#1a0d14", "#3a1424", "#5d1f38", "#8a3352"), sep=False)
        if with_handle:
            d = (high[0] - low[0], high[1] - low[1])
            n = math.hypot(*d)
            d = (d[0] / n, d[1] / n)
            tip = (high[0] + d[0] * 7, high[1] + d[1] * 7)
            self.limb(high, tip, 1.3, 1.3, self.pal["cloth"], sep=False)
            self.limb((high[0] + d[1] * 2, high[1] - d[0] * 2), (high[0] - d[1] * 2, high[1] + d[0] * 2), 0.9, 0.9, ramp("#8a6a1a", "#d9a92e", "#f6d560", "#fff2a8"), sep=False)

    def katana(self, side, angle):
        hand = self.arms[side][1]
        d = direction(angle)
        n = (d[1], -d[0])
        end = (hand[0] + d[0] * 27, hand[1] + d[1] * 27)
        a, b = self.world((hand[0] + d[0] * 3, hand[1] + d[1] * 3)), self.world(end)
        steel, edge = rgb("#8fa3c4"), rgb("#ffffff")
        self.c.line(*a, *b, edge)
        a2, b2 = (self.world((q[0] + n[0], q[1] + n[1])) for q in ((hand[0] + d[0] * 3, hand[1] + d[1] * 3), (hand[0] + d[0] * 25, hand[1] + d[1] * 25)))
        self.c.line(*a2, *b2, steel)
        self.limb((hand[0] - d[0] * 4, hand[1] - d[1] * 4), (hand[0] + d[0] * 2, hand[1] + d[1] * 2), 1.2, 1.2, self.pal["cloth"], sep=False)
        g = (hand[0] + d[0] * 2.6, hand[1] + d[1] * 2.6)
        self.limb((g[0] + n[0] * 1.8, g[1] + n[1] * 1.8), (g[0] - n[0] * 1.8, g[1] - n[1] * 1.8), 0.9, 0.9, ramp("#8a6a1a", "#d9a92e", "#f6d560", "#fff2a8"), sep=False)

    def baton(self, side, angle, charged):
        hand = self.arms[side][1]
        d = direction(angle)
        q = lambda k: (hand[0] + d[0] * k, hand[1] + d[1] * k)
        self.limb(q(-4), q(12), 1.4, 1.6, ramp("#101014", "#24252e", "#3f414e", "#6c7083"), sep=False)
        tip = ramp("#1f6fd8", "#46b8ff", "#b9f1ff", "#ffffff") if charged else ramp("#23406b", "#2f5c96", "#4d86c4", "#86b9e6")
        self.limb(q(13), q(19), 1.9, 1.9, tip, sep=False)

    def crescent(self, a0, a1, radius, thick, fade):
        """Estela del corte: medialuna entre dos ángulos, más ancha en la punta que avanza."""
        cx, cy = CX + self.shoulder[0] + 2, GROUND + self.shoulder[1] + 3
        lo, hi = min(a0, a1), max(a0, a1)
        core, mid, rim = rgb("#ffffff"), rgb("#a5f3ff"), rgb("#2fb4e0")
        for y in range(FRAME_H):
            for x in range(FRAME_W):
                ox, oy = x + 0.5 - cx, (y + 0.5 - cy) * 1.38
                d = math.hypot(ox, oy)
                a = math.degrees(math.atan2(ox, oy))
                if a < lo - 90:
                    a += 360
                if not lo <= a <= hi:
                    continue
                t = (a - a0) / (a1 - a0)  # 0 = cola, 1 = filo.
                width = thick * math.sin(math.pi * min(1, t * 0.62 + 0.02)) * (1 - 0.35 * t)
                if radius - width <= d <= radius:
                    k = (radius - d) / max(width, 0.01)
                    if fade and (x + y) % 2:
                        continue
                    self.c.set(x, y, rim if k > 0.72 or t < 0.18 else core if k < 0.4 and not fade else mid)

    # --- Composición --------------------------------------------------------
    def draw(self):
        p = self.pose
        armed = p["sword"] is not None
        ninja = self.pal["kind"] == "ninja"
        if ninja:
            self.scarf()
        self.arm("far")
        self.leg("far")
        if ninja:
            self.sheath(not armed)
        self.torso()
        self.leg("near")
        self.head()
        if armed and ninja:
            self.katana("near", p["sword"])
        if not ninja and armed:
            self.baton("near", p["sword"], p["item"] == "charged")
        self.arm("near")
        if p["item"] == "shuriken":
            hx, hy = self.world(self.arms["near"][1])
            for i, j in ((0, 0), (2, 0), (-2, 0), (0, 2), (0, -2), (1, 0), (-1, 0), (0, 1), (0, -1)):
                self.c.set(math.floor(hx) + 2 + i, math.floor(hy) + j, rgb("#eef4ff"))
        self.c.outline(OUTLINE)
        if p["slash"]:
            self.crescent(*p["slash"])
        return self.c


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
             far_arm=(18, 62), scarf=(-62, 0.28, tau * i / 6), blink=False)
        for i in range(6)
    ]
    # Correr "a lo ninja": torso adelante y brazos hacia atrás.
    run = run_cycle(8, 50, 12, 82, 14, lambda t: dict(
        lean=27, head=-10, hip=-22.5 - 1.8 * math.cos(2 * t), near_arm=(-78 + 6 * math.sin(t), -8), far_arm=(-62 - 6 * math.sin(t), -10),
        scarf=(-92, 0.32, t)))
    air = dict(hip=-28)
    jump = [dict(air, lean=10, near_leg=(68, 92), far_leg=(-14, 28), near_arm=(-40, -14), far_arm=(62, 40), scarf=(-30, 0.25, i * 1.6)) for i in range(2)]
    fall = [dict(air, lean=4, near_leg=(38, 62), far_leg=(-22, 40), near_arm=(-112 + i * 8, -20), far_arm=(98 - i * 8, 24), scarf=(-152, 0.3, i * 1.9)) for i in range(2)]
    flip = [dict(hip=-24, rot=i * 60 + 20, lean=38, head=26, near_leg=(112, 122), far_leg=(98, 118), near_arm=(48, 48), far_arm=(58, 40),
                 scarf=(-100, 0.5, i * 1.0)) for i in range(6)]
    land = [dict(lean=26, near_leg=(58, 92), far_leg=(-6, 74), near_arm=(-48, -10), far_arm=(48, 26), scarf=(-120, 0.25, 1))]

    def slashes(legs, body):
        down = [  # Corte descendente.
            dict(lean=-6, near_arm=(-165, -28), sword=-205, far_arm=(30, 50)),
            dict(lean=14, near_arm=(118, 6), sword=112, far_arm=(-20, 20), slash=(205, 72, 50, 19, False)),
            dict(lean=20, near_arm=(58, 0), sword=46, far_arm=(-40, 10), slash=(178, 22, 50, 18, False)),
            dict(lean=18, near_arm=(42, -4), sword=28, far_arm=(-42, 10), slash=(118, 14, 49, 10, True)),
            dict(lean=12, near_arm=(30, 8), sword=30, far_arm=(-24, 20)),
        ]
        up = [  # Corte ascendente.
            dict(lean=20, near_arm=(-24, -20), sword=-40, far_arm=(20, 40)),
            dict(lean=14, near_arm=(62, 10), sword=80, far_arm=(-20, 20), slash=(-14, 104, 50, 18, False)),
            dict(lean=4, near_arm=(122, 10), sword=142, far_arm=(-36, 10), slash=(12, 164, 50, 19, False)),
            dict(lean=0, near_arm=(140, 12), sword=164, far_arm=(-36, 10), slash=(80, 176, 49, 10, True)),
            dict(lean=4, near_arm=(100, 30), sword=150, far_arm=(-20, 20)),
        ]
        out = []
        for seq in (down, up):
            out.append([dict(body, **legs, **f, scarf=(-84, 0.4, i * 1.3)) for i, f in enumerate(seq)])
        return out

    slash1, slash2 = slashes(dict(near_leg=(44, 46), far_leg=(-34, 12)), {})
    air1, air2 = slashes(dict(near_leg=(62, 96), far_leg=(-8, 62)), dict(hip=-28))
    throw = [
        dict(lean=-4, near_arm=(-140, -40), far_arm=(60, 20), near_leg=(28, 30), far_leg=(-24, 14), item="shuriken", scarf=(-70, 0.3, 0)),
        dict(lean=18, near_arm=(88, 4), far_arm=(-50, 0), near_leg=(40, 40), far_leg=(-32, 12), scarf=(-88, 0.4, 1)),
        dict(lean=14, near_arm=(66, 0), far_arm=(-40, 10), near_leg=(36, 36), far_leg=(-28, 12), scarf=(-88, 0.4, 2)),
    ]
    hurt = [dict(hip=-25, lean=-24, head=-12, near_arm=(70, 40), far_arm=(96, 20), near_leg=(44, 30), far_leg=(20, 50), scarf=(70, 0.4, 0))]
    death = [
        hurt[0],
        dict(lean=34, head=26, near_leg=(52, 110), far_leg=(10, 98), near_arm=(20, 20), far_arm=(40, 20), scarf=(-40, 0.2, 0)),
        dict(lean=62, head=34, near_leg=(40, 126), far_leg=(18, 108), near_arm=(28, 30), far_arm=(40, 30), scarf=(-50, 0.2, 1)),
        dict(hip=-5, lean=84, head=0, near_leg=(-86, 4), far_leg=(-80, 10), near_arm=(74, 20), far_arm=(60, 20), scarf=(-80, 0.1, 1)),
    ]
    return dict(idle=idle, run=run, jump=jump, fall=fall, flip=flip, land=land, slash1=slash1, slash2=slash2,
                air_slash1=air1, air_slash2=air2, throw=throw, hurt=hurt, death=death)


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


def render(pal, anims):
    """Devuelve (cuadros, {nombre: (primero, cantidad)})."""
    frames, index = [], {}
    for name, poses in anims.items():
        index[name] = (len(frames), len(poses))
        frames += [Figure(pal, p).draw() for p in poses]
    return frames, index
