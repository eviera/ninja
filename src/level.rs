//! El nivel: se lee de un archivo de texto y resuelve las colisiones contra los tiles.

use bevy::math::{IVec2, Vec2};

use crate::guard::Kind;

pub const TILE: f32 = 16.0;

/// Cuántos píxeles se corre un cuerpo para esquivar una esquina al golpear con la cabeza.
const CORNER_NUDGE: i32 = 7;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cell {
    Empty,
    Metal,
    Crate,
    Catwalk,
    Toxic,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Prop {
    Lamp,
    Fan,
    Sign(u8),
}

/// Qué tocó un cuerpo al moverse.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Contacts {
    pub ground: bool,
    pub ceiling: bool,
    pub wall: bool,
}

#[derive(bevy::prelude::Resource)]
pub struct Level {
    pub width: i32,
    pub height: i32,
    /// Columna desde la que empieza el interior de la fábrica.
    pub interior: i32,
    pub start: Vec2,
    pub exit: Vec2,
    pub guards: Vec<(Kind, Vec2)>,
    pub barrels: Vec<Vec2>,
    /// Tile de abajo a la izquierda de cada caja de 2x2.
    pub crates: Vec<IVec2>,
    pub props: Vec<(Prop, Vec2)>,
    cells: Vec<Cell>,
}

impl Level {
    pub fn factory() -> Self {
        Self::parse(include_str!("../assets/levels/fabrica.txt"))
    }

    /// Las filas del texto van de arriba hacia abajo; en el mundo, Y crece hacia arriba.
    pub fn parse(text: &str) -> Self {
        let mut interior = i32::MAX;
        let mut rows: Vec<Vec<char>> = Vec::new();
        for line in text.lines() {
            if let Some(v) = line.strip_prefix("interior=") {
                interior = v.trim().parse().expect("interior= necesita un número");
            } else if !line.starts_with(';') && !line.trim().is_empty() {
                rows.push(line.trim_end().chars().collect());
            }
        }
        let height = rows.len() as i32;
        let width = rows.iter().map(Vec::len).max().unwrap_or(0) as i32;
        let mut level = Self {
            width,
            height,
            interior,
            start: Vec2::ZERO,
            exit: Vec2::ZERO,
            guards: vec![],
            barrels: vec![],
            crates: vec![],
            props: vec![],
            cells: vec![Cell::Empty; (width * height) as usize],
        };
        for (row, line) in rows.iter().enumerate() {
            let y = height - 1 - row as i32;
            for (x, &ch) in line.iter().enumerate() {
                let feet = Vec2::new((x as f32 + 0.5) * TILE, y as f32 * TILE);
                let cell = match ch {
                    '#' => Cell::Metal,
                    'X' => Cell::Crate,
                    '=' => Cell::Catwalk,
                    '~' => Cell::Toxic,
                    _ => Cell::Empty,
                };
                level.cells[(y * width) as usize + x] = cell;
                match ch {
                    'P' => level.start = feet,
                    'S' => level.exit = feet,
                    'E' => level.guards.push((Kind::Guard, feet)),
                    'H' => level.guards.push((Kind::BreakingBad, feet)),
                    'L' => level.props.push((Prop::Lamp, feet)),
                    'F' => level.props.push((Prop::Fan, feet)),
                    'B' => level.barrels.push(feet),
                    '1'..='9' => level.props.push((Prop::Sign(ch as u8 - b'0'), feet)),
                    _ => {}
                }
            }
        }
        // De abajo hacia arriba y de izquierda a derecha, cada tile de caja sin dueño inicia una nueva.
        let mut taken = std::collections::HashSet::new();
        for y in 0..height {
            for x in 0..width {
                if level.cell(x, y) == Cell::Crate && !taken.contains(&(x, y)) {
                    taken.extend([(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)]);
                    level.crates.push(IVec2::new(x, y));
                }
            }
        }
        level
    }

    pub fn size(&self) -> Vec2 {
        Vec2::new(self.width as f32, self.height as f32) * TILE
    }

    /// Fuera del mapa, los costados son pared y arriba o abajo es aire.
    pub fn cell(&self, x: i32, y: i32) -> Cell {
        if x < 0 || x >= self.width {
            Cell::Metal
        } else if y < 0 || y >= self.height {
            Cell::Empty
        } else {
            self.cells[(y * self.width + x) as usize]
        }
    }

    /// Pone o saca una caja de 2x2 de la grilla.
    pub fn set_crate(&mut self, corner: IVec2, present: bool) {
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let (x, y) = (corner.x + dx, corner.y + dy);
            if x >= 0 && x < self.width && y >= 0 && y < self.height {
                self.cells[(y * self.width + x) as usize] = if present { Cell::Crate } else { Cell::Empty };
            }
        }
    }

    pub fn cell_at(&self, p: Vec2) -> Cell {
        let t = tile_of(p);
        self.cell(t.x, t.y)
    }

    pub fn solid(&self, x: i32, y: i32) -> bool {
        matches!(self.cell(x, y), Cell::Metal | Cell::Crate)
    }

    pub fn solid_at(&self, p: Vec2) -> bool {
        let t = tile_of(p);
        self.solid(t.x, t.y)
    }

    /// Hay algo donde pararse (bloque o pasarela) en ese punto.
    pub fn floor_at(&self, p: Vec2) -> bool {
        self.solid_at(p) || self.cell_at(p) == Cell::Catwalk
    }

    /// `pos` es el punto entre los pies. `size` es el tamaño de la caja de colisión.
    pub fn overlaps(&self, pos: Vec2, size: Vec2) -> bool {
        let e = 0.001;
        let lo = tile_of(Vec2::new(pos.x - size.x / 2.0 + e, pos.y + e));
        let hi = tile_of(Vec2::new(pos.x + size.x / 2.0 - e, pos.y + size.y - e));
        (lo.y..=hi.y).any(|y| (lo.x..=hi.x).any(|x| self.solid(x, y)))
    }

    /// Mueve un cuerpo un paso, eje por eje. Los pasos son siempre menores a un tile.
    pub fn move_body(&self, pos: &mut Vec2, vel: &mut Vec2, size: Vec2, dt: f32, drop: bool) -> Contacts {
        let mut hit = Contacts::default();
        let half = size.x / 2.0;

        let x = pos.x + vel.x * dt;
        if self.overlaps(Vec2::new(x, pos.y), size) {
            pos.x = if vel.x > 0.0 {
                ((x + half) / TILE).floor() * TILE - half
            } else {
                ((x - half) / TILE).ceil() * TILE + half
            };
            vel.x = 0.0;
            hit.wall = true;
        } else {
            pos.x = x;
        }

        let y = pos.y + vel.y * dt;
        if vel.y > 0.0 {
            if self.overlaps(Vec2::new(pos.x, y), size) {
                // Si apenas roza una esquina, la esquiva en vez de cortar el salto.
                let nudge = (1..=CORNER_NUDGE)
                    .flat_map(|n| [n as f32, -n as f32])
                    .find(|n| !self.overlaps(Vec2::new(pos.x + n, y), size));
                if let Some(n) = nudge {
                    pos.x += n;
                    pos.y = y;
                } else {
                    pos.y = ((y + size.y) / TILE).floor() * TILE - size.y;
                    vel.y = 0.0;
                    hit.ceiling = true;
                }
            } else {
                pos.y = y;
            }
        } else {
            let top = (y / TILE).floor() * TILE + TILE;
            let on_catwalk = !drop && pos.y >= top - 0.01 && y < top && {
                let row = (y / TILE).floor() as i32;
                let lo = ((pos.x - half + 0.001) / TILE).floor() as i32;
                let hi = ((pos.x + half - 0.001) / TILE).floor() as i32;
                (lo..=hi).any(|x| self.cell(x, row) == Cell::Catwalk)
            };
            if on_catwalk || self.overlaps(Vec2::new(pos.x, y), size) {
                pos.y = top;
                vel.y = 0.0;
                hit.ground = true;
            } else {
                pos.y = y;
            }
        }
        hit
    }
}

pub fn tile_of(p: Vec2) -> IVec2 {
    (p / TILE).floor().as_ivec2()
}
