"""Genera todos los gráficos y sonidos del juego.

Uso: python3 tools/generate.py
"""

import os
import sys

sys.dont_write_bytecode = True

import characters
import sounds
import world
from pixel import sheet

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SPRITES, SOUNDS = f"{ROOT}/assets/sprites", f"{ROOT}/assets/sounds"
COLS = 8


def character(name, pal, anims):
    frames, index = characters.render(pal, anims)
    sheet(frames, COLS).save(f"{SPRITES}/{name}.png")
    rows = -(-len(frames) // COLS)
    lines = [f"pub mod {name} {{", "    use super::Clip;", f"    pub const ROWS: u32 = {rows};"]
    lines += [f"    pub const {k.upper()}: Clip = Clip {{ first: {a}, len: {n} }};" for k, (a, n) in index.items()]
    return lines + ["}", ""]


def main():
    os.makedirs(SPRITES, exist_ok=True)
    os.makedirs(SOUNDS, exist_ok=True)
    code = [
        "// Generado por tools/generate.py. No editar a mano.",
        "#![allow(dead_code)]",
        "",
        "/// Tramo de cuadros consecutivos dentro de una hoja de sprites.",
        "#[derive(Clone, Copy, PartialEq, Eq, Debug)]",
        "pub struct Clip {",
        "    pub first: usize,",
        "    pub len: usize,",
        "}",
        "",
        f"pub const FRAME_W: u32 = {characters.FRAME_W};",
        f"pub const FRAME_H: u32 = {characters.FRAME_H};",
        "/// Fila del cuadro donde apoyan los pies.",
        f"pub const GROUND: u32 = {characters.GROUND};",
        f"pub const COLS: u32 = {COLS};",
        f'pub const FONT_CHARS: &str = "{world.CHARS}";',
        "",
    ]
    code += character("ninja", characters.NINJA, characters.ninja_anims())
    code += character("guard", characters.GUARD, characters.guard_anims())
    code += character("hazmat", characters.HAZARD, characters.hazmat_anims())
    with open(f"{ROOT}/src/clips.rs", "w") as f:
        f.write("\n".join(code).rstrip() + "\n")

    images = dict(
        tiles=world.tileset(), sky=world.sky(), skyline=world.skyline(), rain=world.rain(), fog=world.fog(),
        vignette=world.vignette(), wall_plain=world.wall("plain"), wall_pipes=world.wall("pipes"),
        wall_window=world.wall("window"), wall_panel=world.wall("panel"), column=world.column(), lamp=world.lamp(),
        fan=sheet([world.fan(i) for i in range(4)], 4), barrel=world.barrel(), exit=world.exit_door(),
        shuriken=sheet([world.shuriken(i) for i in range(4)], 4), bullet=world.bullet(), hud_frame=world.hud_frame(),
        crate=world.crate(), goo=sheet(world.goo(), 4), explosion=sheet([world.explosion(i) for i in range(8)], 8),
        hud_shuriken=world.shuriken_icons(), font=world.font(),
    )
    for name, img in images.items():
        img.save(f"{SPRITES}/{name}.png")
    print(f"{len(images) + 3} imágenes, {sounds.generate(SOUNDS)} sonidos")


main()
