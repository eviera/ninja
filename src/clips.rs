// Generado por tools/generate.py. No editar a mano.
#![allow(dead_code)]

/// Tramo de cuadros consecutivos dentro de una hoja de sprites.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Clip {
    pub first: usize,
    pub len: usize,
}

pub const FRAME_W: u32 = 128;
pub const FRAME_H: u32 = 112;
/// Fila del cuadro donde apoyan los pies.
pub const GROUND: u32 = 104;
pub const COLS: u32 = 8;
pub const FONT_CHARS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!?.,:-+/ÁÉÍÓÚÑ¡¿ ";

pub mod ninja {
    use super::Clip;
    pub const ROWS: u32 = 10;
    pub const IDLE: Clip = Clip { first: 0, len: 6 };
    pub const RUN: Clip = Clip { first: 6, len: 8 };
    pub const JUMP: Clip = Clip { first: 14, len: 2 };
    pub const FALL: Clip = Clip { first: 16, len: 2 };
    pub const FLIP: Clip = Clip { first: 18, len: 6 };
    pub const LAND: Clip = Clip { first: 24, len: 1 };
    pub const SLASH1: Clip = Clip { first: 25, len: 5 };
    pub const SLASH2: Clip = Clip { first: 30, len: 5 };
    pub const AIR_SLASH1: Clip = Clip { first: 35, len: 5 };
    pub const AIR_SLASH2: Clip = Clip { first: 40, len: 5 };
    pub const UP_SLASH: Clip = Clip { first: 45, len: 5 };
    pub const AIR_UP_SLASH: Clip = Clip { first: 50, len: 5 };
    pub const THROW: Clip = Clip { first: 55, len: 3 };
    pub const CROUCH: Clip = Clip { first: 58, len: 2 };
    pub const CROUCH_SLASH: Clip = Clip { first: 60, len: 5 };
    pub const CROUCH_THROW: Clip = Clip { first: 65, len: 3 };
    pub const HURT: Clip = Clip { first: 68, len: 1 };
    pub const DEATH: Clip = Clip { first: 69, len: 4 };
}

pub mod guard {
    use super::Clip;
    pub const ROWS: u32 = 3;
    pub const IDLE: Clip = Clip { first: 0, len: 4 };
    pub const WALK: Clip = Clip { first: 4, len: 8 };
    pub const WINDUP: Clip = Clip { first: 12, len: 2 };
    pub const STRIKE: Clip = Clip { first: 14, len: 3 };
    pub const HURT: Clip = Clip { first: 17, len: 1 };
    pub const DEATH: Clip = Clip { first: 18, len: 3 };
}

pub mod hazmat {
    use super::Clip;
    pub const ROWS: u32 = 3;
    pub const IDLE: Clip = Clip { first: 0, len: 4 };
    pub const WALK: Clip = Clip { first: 4, len: 8 };
    pub const AIM: Clip = Clip { first: 12, len: 2 };
    pub const SHOOT: Clip = Clip { first: 14, len: 3 };
    pub const HURT: Clip = Clip { first: 17, len: 1 };
    pub const DEATH: Clip = Clip { first: 18, len: 3 };
}
