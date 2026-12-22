"""Lienzo de pixel art mínimo: solo biblioteca estándar, con escritura de PNG."""

import math
import struct
import zlib


def rgb(h, a=255):
    h = h.lstrip("#")
    return (int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16), a)


def mix(a, b, t):
    return tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(4))


# Matriz de Bayer 4x4 para degradés con tramado, bien de 16 bits.
BAYER = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]


def dither(x, y, t):
    """True si el píxel queda "encendido" para una intensidad t entre 0 y 1."""
    return t > (BAYER[y % 4][x % 4] + 0.5) / 16


class Canvas:
    def __init__(self, w, h, fill=(0, 0, 0, 0)):
        self.w, self.h = w, h
        self.px = [fill] * (w * h)

    def get(self, x, y):
        if 0 <= x < self.w and 0 <= y < self.h:
            return self.px[y * self.w + x]
        return (0, 0, 0, 0)

    def set(self, x, y, c):
        if 0 <= x < self.w and 0 <= y < self.h:
            if c[3] == 255:
                self.px[y * self.w + x] = c
            elif c[3] > 0:
                d = self.px[y * self.w + x]
                a = c[3] / 255
                out = a + d[3] / 255 * (1 - a)
                self.px[y * self.w + x] = tuple(
                    round((c[i] * a + d[i] * d[3] / 255 * (1 - a)) / out) for i in range(3)
                ) + (round(out * 255),)

    def rect(self, x, y, w, h, c):
        for j in range(y, y + h):
            for i in range(x, x + w):
                self.set(i, j, c)

    def frame(self, x, y, w, h, c):
        self.rect(x, y, w, 1, c)
        self.rect(x, y + h - 1, w, 1, c)
        self.rect(x, y, 1, h, c)
        self.rect(x + w - 1, y, 1, h, c)

    def line(self, x0, y0, x1, y1, c):
        n = max(1, math.ceil(max(abs(x1 - x0), abs(y1 - y0))))
        for i in range(n + 1):
            self.set(math.floor(x0 + (x1 - x0) * i / n + 0.5), math.floor(y0 + (y1 - y0) * i / n + 0.5), c)

    def blit(self, src, dx, dy):
        for y in range(src.h):
            for x in range(src.w):
                c = src.px[y * src.w + x]
                if c[3]:
                    self.set(dx + x, dy + y, c)

    def outline(self, color):
        """Contorno de 1 px alrededor de todo lo dibujado."""
        add = []
        for y in range(self.h):
            for x in range(self.w):
                if self.px[y * self.w + x][3] == 0 and any(
                    self.get(x + i, y + j)[3] == 255 for i, j in ((1, 0), (-1, 0), (0, 1), (0, -1))
                ):
                    add.append(y * self.w + x)
        for i in add:
            self.px[i] = color

    def scaled(self, k):
        out = Canvas(self.w * k, self.h * k)
        for y in range(out.h):
            row = (y // k) * self.w
            for x in range(out.w):
                out.px[y * out.w + x] = self.px[row + x // k]
        return out

    def save(self, path):
        raw = bytearray()
        for y in range(self.h):
            raw.append(0)
            for p in self.px[y * self.w : (y + 1) * self.w]:
                raw += bytes(p)

        def chunk(kind, data):
            return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

        with open(path, "wb") as f:
            f.write(b"\x89PNG\r\n\x1a\n")
            f.write(chunk(b"IHDR", struct.pack(">IIBBBBB", self.w, self.h, 8, 6, 0, 0, 0)))
            f.write(chunk(b"IDAT", zlib.compress(bytes(raw), 9)))
            f.write(chunk(b"IEND", b""))


def sheet(frames, cols):
    w, h = frames[0].w, frames[0].h
    out = Canvas(w * cols, h * math.ceil(len(frames) / cols))
    for i, f in enumerate(frames):
        out.blit(f, (i % cols) * w, (i // cols) * h)
    return out
