"""Efectos de sonido sintetizados, sin samples externos."""

import math
import random
import struct
import wave

RATE = 44100


def square(ph, duty=0.5):
    return 1.0 if ph % 1 < duty else -1.0


def tri(ph):
    return 4 * abs(ph % 1 - 0.5) - 1


def tone(dur, f0, f1, vol=0.5, shape=square, curve=1.0, decay=2.0, vibrato=0):
    """Barrido de frecuencia con caída exponencial."""
    n, ph, out = int(dur * RATE), 0.0, []
    for i in range(n):
        t = i / n
        f = f0 + (f1 - f0) * t**curve + vibrato * math.sin(i / RATE * 2 * math.pi * 28)
        ph += f / RATE
        out.append(shape(ph) * vol * (1 - t) ** decay)
    return out


def noise(dur, c0, c1, vol=0.5, decay=2.0, attack=0.0, high=0.0, seed=1):
    """Ruido filtrado: el corte pasa de c0 a c1 (Hz). `high` recorta graves."""
    rnd, n = random.Random(seed), int(dur * RATE)
    lp = hp = 0.0
    out = []
    for i in range(n):
        t = i / n
        k = 1 - math.exp(-2 * math.pi * (c0 + (c1 - c0) * t) / RATE)
        lp += k * (rnd.uniform(-1, 1) - lp)
        hp += (1 - math.exp(-2 * math.pi * high / RATE)) * (lp - hp)
        env = min(1, t / attack) if attack else 1
        out.append((lp - hp) * vol * env * (1 - t) ** decay)
    return out


def ring(dur, freqs, vol, decay=3.0):
    """Golpe metálico: parciales inarmónicos."""
    n = int(dur * RATE)
    return [
        sum(math.sin(2 * math.pi * f * i / RATE) * (1 - i / n) ** (decay + k) for k, f in enumerate(freqs)) * vol / len(freqs)
        for i in range(n)
    ]


def blend(*parts):
    """Mezcla partes dadas como (inicio en segundos, muestras)."""
    out = [0.0] * max(int(s * RATE) + len(p) for s, p in parts)
    for s, p in parts:
        o = int(s * RATE)
        for i, v in enumerate(p):
            out[o + i] += v
    return out


def save(path, samples, peak):
    top = max(abs(s) for s in samples) or 1
    fade = min(200, len(samples) // 4)
    data = bytearray()
    for i, s in enumerate(samples):
        edge = min(1, i / 40, (len(samples) - i) / fade)
        data += struct.pack("<h", int(s / top * peak * edge * 32767))
    with wave.open(path, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes(bytes(data))


def generate(folder):
    quarter = lambda p: square(p, 0.25)
    sounds = {
        "jump": (0.30, tone(0.16, 260, 620, shape=quarter, curve=0.7, decay=1.4)),
        "double_jump": (0.34, blend((0, tone(0.12, 380, 820, shape=quarter, decay=1.2)), (0.05, tone(0.17, 560, 1240, shape=quarter, decay=1.6)), (0, noise(0.2, 5000, 900, 0.5, high=600)))),
        "land": (0.32, blend((0, noise(0.09, 900, 200, 1.0)), (0, tone(0.09, 130, 60, 0.6, tri)))),
        "step": (0.10, blend((0, noise(0.045, 1800, 500, 0.8)), (0, ring(0.05, [420, 910], 0.4)))),
        "slash": (0.42, blend((0, noise(0.17, 2500, 9000, 1.0, 1.6, 0.25, 1500)), (0.01, tone(0.13, 1900, 700, 0.10, tri)))),
        "hit": (0.55, blend((0, noise(0.12, 5000, 500, 1.2)), (0, tone(0.13, 230, 70, 0.7)), (0, ring(0.16, [1250, 2130], 0.5)))),
        "throw": (0.34, blend((0, noise(0.12, 7000, 3000, 0.8, 1.5, 0.15, 2000)), (0, tone(0.12, 1100, 1700, 0.18, tri)))),
        "clink": (0.30, ring(0.22, [2640, 3910, 5230, 6870], 1.0, 3.5)),
        "recharge": (0.20, blend((0, tone(0.06, 1180, 1180, 0.4, tri)), (0.05, tone(0.12, 1760, 1760, 0.4, tri)))),
        "empty": (0.18, tone(0.07, 190, 150, 0.4)),
        "hurt": (0.55, blend((0, tone(0.26, 420, 110, 0.6, vibrato=60)), (0, noise(0.16, 3000, 400, 0.8)))),
        "enemy_alert": (0.28, blend((0, tone(0.07, 620, 620, 0.5)), (0.08, tone(0.13, 930, 930, 0.5)))),
        "enemy_swing": (0.42, blend((0, noise(0.2, 1200, 4000, 0.9, 1.6, 0.2, 400)), (0.03, tone(0.16, 95, 70, 0.5, vibrato=30)))),
        "enemy_death": (0.50, blend((0, tone(0.42, 380, 45, 0.6, curve=0.6, vibrato=40)), (0.02, noise(0.34, 2600, 150, 0.8)))),
        "splash": (0.50, blend((0, noise(0.4, 900, 3500, 0.9, 2.2)), (0.05, tone(0.3, 300, 90, 0.4, tri, vibrato=80)))),
        "crate_break": (0.50, blend((0, noise(0.16, 2600, 300, 1.0)), (0, tone(0.08, 190, 80, 0.6)), (0.05, noise(0.09, 1800, 500, 0.6, seed=2)), (0.1, noise(0.1, 1400, 300, 0.4, seed=3)))),
        "barrel_hit": (0.42, blend((0, ring(0.24, [310, 742, 1190, 1730], 1.0, 2.5)), (0, noise(0.04, 3000, 800, 0.5)))),
        "explosion": (0.75, blend((0, noise(0.6, 1800, 60, 1.6, 2.4)), (0, tone(0.4, 120, 32, 0.9, tri)), (0.06, noise(0.4, 900, 3200, 0.3, 2.2, seed=4)))),
        "death": (0.55, blend(*[(i * 0.14, tone(0.24, f, f * 0.94, 0.5, quarter)) for i, f in enumerate((440, 370, 311, 220))])),
        "win": (0.50, blend(*[(i * 0.11, tone(0.32, f, f, 0.45, quarter)) for i, f in enumerate((523, 659, 784, 1047, 1319))])),
        "pause": (0.25, tone(0.09, 700, 500, 0.4, tri)),
    }
    for name, (peak, samples) in sounds.items():
        save(f"{folder}/{name}.wav", samples, peak)
    return len(sounds)
