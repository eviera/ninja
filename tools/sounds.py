"""Sonidos sintetizados, sin samples externos: graves, metálicos y con eco de galpón."""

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


def sine(ph):
    return math.sin(2 * math.pi * ph)


def saw(ph):
    return 2 * (ph % 1) - 1


def lowpass(samples, cut):
    k, y, out = 1 - math.exp(-2 * math.pi * cut / RATE), 0.0, []
    for v in samples:
        y += k * (v - y)
        out.append(y)
    return out


def drive(samples, gain):
    return [math.tanh(v * gain) for v in samples]


def hall(samples, wet=0.35, tail=0.7, damp=2600, feedback=0.72):
    """Reverberación de galpón: cuatro ecos realimentados y apagados, más dos difusores."""
    n = len(samples) + int(tail * RATE)
    dry = samples + [0.0] * (n - len(samples))
    total = [0.0] * n
    k = 1 - math.exp(-2 * math.pi * damp / RATE)
    for delay in (1687, 2053, 2389, 2917):
        buf, i, low = [0.0] * delay, 0, 0.0
        for t in range(n):
            out = buf[i]
            low += k * (out - low)
            buf[i] = dry[t] + low * feedback
            i = i + 1 if i + 1 < delay else 0
            total[t] += out * 0.25
    for delay in (241, 83):
        buf, i = [0.0] * delay, 0
        for t in range(n):
            old = buf[i]
            v = total[t] + old * 0.6
            buf[i] = v
            total[t] = old - v * 0.6
            i = i + 1 if i + 1 < delay else 0
    fade = int(0.25 * RATE)
    return [(dry[t] + total[t] * wet) * min(1, (n - t) / fade) for t in range(n)]


def ambience(seconds, rate):
    """Zumbido de la planta: transformador, viento y golpes lejanos. Empalma al repetirse."""
    n, over = int(seconds * rate), int(1.5 * rate)
    rnd = random.Random(5)
    out, wind, rumble = [], 0.0, 0.0
    for i in range(n + over):
        t = i / rate
        hum = 0.30 * math.sin(2 * math.pi * 50 * t) + 0.17 * math.sin(2 * math.pi * 100.4 * t) + 0.06 * math.sin(2 * math.pi * 149.3 * t)
        hum *= 0.75 + 0.25 * math.sin(2 * math.pi * t / seconds * 3)
        drone = 0.20 * math.sin(2 * math.pi * 36.7 * t) + 0.12 * math.sin(2 * math.pi * 38.9 * t)
        white = rnd.uniform(-1, 1)
        wind += (0.035 + 0.025 * math.sin(2 * math.pi * t / seconds * 2)) * (white - wind)
        rumble += 0.006 * (white - rumble)
        out.append(hum * 0.5 + drone + wind * 0.55 + rumble * 2.4)
    for at, f, vol in ((2.6, 173, 0.10), (6.9, 118, 0.16), (7.35, 124, 0.09), (12.1, 211, 0.07)):  # Chapas a lo lejos.
        for i in range(int(2.6 * rate)):
            t = i / rate
            v = sum(math.sin(2 * math.pi * f * m * t) * math.exp(-t * d) for m, d in ((1, 1.6), (2.76, 2.6), (5.4, 5)))
            out[int(at * rate) + i] += v * vol * min(1, t * 60)
    for i in range(over):  # Funde la cola con el principio.
        k = i / over
        out[i] = out[i] * k + out[n + i] * (1 - k)
    return out[:n]


def save(path, samples, peak, rate=RATE, loop=False):
    top = max(abs(s) for s in samples) or 1
    fade = min(200, len(samples) // 4)
    data = bytearray()
    for i, s in enumerate(samples):
        edge = 1 if loop else min(1, i / 40, (len(samples) - i) / fade)
        data += struct.pack("<h", int(s / top * peak * edge * 32767))
    with wave.open(path, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(rate)
        w.writeframes(bytes(data))


def generate(folder):
    thud = lambda f, d, v: tone(d, f, f * 0.45, v, sine, 0.6, 2.2)
    swish = lambda d, lo, hi, v, seed=1: noise(d, lo, hi, v, 1.5, 0.32, 500, seed)
    blade = lambda v, d=0.5: ring(d, [2217, 3463, 4871, 6553], v, 5)
    sounds = {
        "jump": (0.22, blend((0, swish(0.17, 500, 1500, 1.0)), (0, thud(95, 0.08, 0.5)))),
        "double_jump": (0.30, hall(blend((0, swish(0.24, 400, 2300, 1.0)), (0.05, swish(0.18, 900, 3000, 0.6, 2))), 0.2, 0.25)),
        "land": (0.36, hall(blend((0, thud(88, 0.14, 1.0)), (0, noise(0.08, 900, 200, 0.6)), (0, ring(0.18, [187, 341], 0.25))), 0.18, 0.3)),
        "step": (0.09, blend((0, noise(0.05, 700, 200, 0.9)), (0, thud(110, 0.05, 0.5)), (0, ring(0.07, [263, 611], 0.18)))),
        "slash": (0.36, hall(blend((0, swish(0.19, 1300, 6500, 1.0)), (0.03, blade(0.16))), 0.16, 0.35)),
        "hit": (0.60, hall(blend((0, thud(130, 0.16, 1.0)), (0, noise(0.10, 2600, 300, 1.0)), (0.015, noise(0.16, 900, 180, 0.8, seed=3)), (0, blade(0.12, 0.3))), 0.15, 0.3)),
        "throw": (0.24, blend((0, swish(0.13, 2500, 6000, 1.0)), (0, blade(0.10, 0.12)))),
        "clink": (0.26, hall(blend((0, ring(0.35, [1873, 2791, 4130, 5507], 1.0, 4)), (0, noise(0.02, 6000, 2000, 0.6))), 0.35, 0.6)),
        "recharge": (0.13, blend((0, noise(0.012, 4000, 2000, 0.8)), (0.045, ring(0.12, [1430, 2260], 0.6, 4)))),
        "empty": (0.20, blend((0, noise(0.015, 1800, 700, 1.0)), (0.03, thud(150, 0.04, 0.4)))),
        "hurt": (0.62, hall(blend((0, thud(105, 0.24, 1.0)), (0, noise(0.13, 1500, 200, 0.9)), (0.01, lowpass(tone(0.26, 155, 82, 0.5, saw, vibrato=14), 700))), 0.18, 0.35)),
        "enemy_alert": (0.34, hall(lowpass(drive(blend((0, tone(0.5, 73, 69, 0.8, saw, decay=1.3)), (0, tone(0.5, 77.5, 73, 0.8, saw, decay=1.3))), 1.6), 520), 0.4, 0.7)),
        "enemy_swing": (0.44, hall(blend((0, swish(0.26, 250, 1300, 1.0)), (0.05, thud(70, 0.2, 0.4))), 0.2, 0.3)),
        "enemy_death": (0.56, hall(blend((0, thud(92, 0.3, 1.0)), (0, noise(0.2, 1400, 160, 0.9)), (0.04, lowpass(tone(0.5, 128, 52, 0.6, saw, vibrato=18), 480)), (0.42, thud(64, 0.2, 0.8)), (0.42, noise(0.1, 500, 120, 0.7))), 0.25, 0.6)),
        "gun_cock": (0.30, hall(blend((0, noise(0.018, 4200, 1500, 1.0)), (0, ring(0.06, [1210, 2470], 0.4)), (0.11, noise(0.022, 3000, 900, 1.0, seed=2)), (0.11, ring(0.08, [870, 1930], 0.5))), 0.2, 0.3)),
        "gunshot": (0.80, hall(drive(blend((0, noise(0.05, 9000, 2500, 1.8)), (0, noise(0.26, 2400, 160, 1.4, 2.6)), (0, thud(140, 0.2, 1.6))), 1.7), 0.5, 1.2, 1900, 0.78)),
        "bullet_cut": (0.52, hall(blend((0, ring(0.5, [1567, 2333, 3719, 5273, 7019], 1.0, 4)), (0, noise(0.04, 8000, 2500, 0.8)), (0, thud(210, 0.05, 0.5))), 0.35, 0.7)),
        "splash": (0.50, hall(blend((0, noise(0.42, 500, 1700, 1.0, 2.2)), (0, thud(82, 0.22, 0.8)), (0.12, noise(0.5, 3800, 6000, 0.22, 1.2, high=2500))), 0.2, 0.4)),
        "crate_break": (0.55, hall(blend((0, noise(0.11, 1900, 250, 1.2)), (0, thud(120, 0.12, 1.0)), (0.04, noise(0.06, 2600, 700, 0.8, seed=2)), (0.10, noise(0.08, 1500, 300, 0.6, seed=3)), (0.19, noise(0.06, 1100, 300, 0.35, seed=4))), 0.22, 0.4)),
        "barrel_hit": (0.46, hall(ring(0.6, [141, 307, 523, 811, 1303], 1.0, 2.2), 0.45, 0.8)),
        "explosion": (0.90, hall(drive(blend((0, noise(0.10, 5000, 900, 1.6)), (0, noise(0.9, 1100, 50, 2.6, 2.2)), (0, thud(74, 0.6, 2.0)), (0.2, noise(0.6, 420, 90, 1.2, 1.6, seed=6))), 1.8), 0.45, 1.6, 1500, 0.80)),
        "death": (0.62, hall(blend((0, thud(62, 0.7, 1.4)), *[(0.05, lowpass(tone(2.0, f, f * 0.94, 0.4, saw, decay=1.5), 420)) for f in (55, 58.3, 82.4)]), 0.5, 1.4)),
        "win": (0.50, hall(blend(*[(0, lowpass(tone(2.4, f, f, 0.32, saw, decay=1.6), 620)) for f in (55, 82.4, 110, 164.8)], (0, thud(55, 0.6, 1.0)), (0.1, ring(2.2, [220, 607, 1188], 0.3, 2.5))), 0.5, 1.4)),
        "pause": (0.28, hall(blend((0, thud(80, 0.12, 1.0)), (0, ring(0.2, [233, 419], 0.3))), 0.3, 0.4)),
    }
    for name, (peak, samples) in sounds.items():
        save(f"{folder}/{name}.wav", samples, peak)
    save(f"{folder}/ambience.wav", ambience(16, 22050), 0.42, 22050, loop=True)
    return len(sounds) + 1
