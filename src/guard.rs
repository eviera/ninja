//! Enemigos de la fábrica. Comparten patrulla y persecución, y siempre avisan antes de atacar:
//! el guardia pega de cerca con un caño; Breaking Bad, de traje amarillo, dispara de lejos.

use bevy::prelude::*;

use crate::{
    clips::{Clip, guard, hazmat},
    level::Level,
};

pub const SIZE: Vec2 = Vec2::new(18.0, 50.0);
pub const DAMAGE: f32 = 20.0;
const PATROL_SPEED: f32 = 34.0;
const PATROL_RANGE: f32 = 72.0;
/// Altura de la que sale la bala: pasa por encima del Ninja agachado y de los baldes.
pub const MUZZLE_HEIGHT: f32 = 42.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Guard,
    BreakingBad,
}

struct Traits {
    hp: i32,
    /// Hasta dónde ve, de frente.
    sight: f32,
    /// Distancia desde la que ataca.
    reach: f32,
    chase: f32,
    windup: f32,
    strike: f32,
    recover: f32,
}

impl Kind {
    /// El traje amarillo protege de los baldes: ni la explosión ni el líquido le hacen nada.
    pub fn toxic_proof(self) -> bool {
        self == Kind::BreakingBad
    }

    fn traits(self) -> Traits {
        match self {
            Kind::Guard => Traits {
                hp: 4,
                sight: 165.0,
                reach: 38.0,
                chase: 88.0,
                windup: 0.38,
                strike: 0.16,
                recover: 0.5,
            },
            // Aguanta un 50% más que el guardia.
            Kind::BreakingBad => Traits {
                hp: 6,
                sight: 215.0,
                reach: 190.0,
                chase: 46.0,
                windup: 0.6,
                strike: 0.14,
                recover: 1.05,
            },
        }
    }
}

const STAGGER: f32 = 0.28;
const GRAVITY: f32 = 1300.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Patrol,
    Look,
    Chase,
    Windup,
    Strike,
    Recover,
    Stagger,
    Dead,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    Alert,
    Swing,
    /// Levanta el arma y apunta.
    Aim,
    Shoot,
}

#[derive(Component, Clone, Debug)]
pub struct Guard {
    pub kind: Kind,
    pub pos: Vec2,
    pub prev: Vec2,
    pub vel: Vec2,
    pub facing: f32,
    pub hp: i32,
    pub mode: Mode,
    /// Tiempo en el modo actual.
    pub t: f32,
    /// Brillo blanco al recibir un golpe.
    pub flash: f32,
    /// Tiempo hasta que el líquido tóxico puede volver a quemarlo.
    pub burn: f32,
    /// Último corte de katana recibido, para no contarlo dos veces.
    pub last_slash: u32,
    /// El golpe en curso ya conectó.
    pub landed: bool,
    home: f32,
    walked: f32,
}

impl Guard {
    pub fn new(kind: Kind, pos: Vec2) -> Self {
        Self {
            kind,
            pos,
            prev: pos,
            vel: Vec2::ZERO,
            facing: -1.0,
            hp: kind.traits().hp,
            mode: Mode::Patrol,
            t: 0.0,
            flash: 0.0,
            burn: 0.0,
            last_slash: 0,
            landed: false,
            home: pos.x,
            walked: 0.0,
        }
    }

    pub fn is_dead(&self) -> bool {
        self.mode == Mode::Dead
    }

    pub fn center(&self) -> Vec2 {
        self.pos + Vec2::Y * SIZE.y / 2.0
    }

    pub fn hitbox(&self) -> Rect {
        Rect::from_center_size(self.center(), SIZE)
    }

    pub fn strike_hitbox(&self) -> Option<Rect> {
        (self.kind == Kind::Guard && self.mode == Mode::Strike && !self.landed).then(|| {
            let a = self.pos + Vec2::new(0.0, 10.0);
            Rect::from_corners(a, self.pos + Vec2::new(46.0 * self.facing, 54.0))
        })
    }

    fn enter(&mut self, mode: Mode) {
        self.mode = mode;
        self.t = 0.0;
    }

    /// Hay piso adelante y ninguna pared.
    fn can_walk(&self, level: &Level) -> bool {
        let ahead = self.pos + Vec2::new(self.facing * (SIZE.x / 2.0 + 4.0), 0.0);
        level.floor_at(ahead - Vec2::Y * 4.0) && ![8.0, 24.0, 40.0].iter().any(|h| level.solid_at(ahead + Vec2::Y * h))
    }

    fn sees(&self, target: Vec2, level: &Level, range: f32) -> bool {
        let d = target - self.pos;
        if d.x.abs() > range || d.y.abs() > 44.0 {
            return false;
        }
        let steps = (d.x.abs() / 8.0) as i32;
        (0..=steps).all(|i| !level.solid_at(self.pos + Vec2::new(d.x.signum() * 8.0 * i as f32, 36.0)))
    }

    /// `target` son los pies del Ninja, o nada si está muerto.
    pub fn step(&mut self, target: Option<Vec2>, level: &Level, dt: f32, events: &mut Vec<Event>) {
        let traits = self.kind.traits();
        self.t += dt;
        self.flash = (self.flash - dt).max(0.0);
        self.burn = (self.burn - dt).max(0.0);
        let mut walk = 0.0;
        match self.mode {
            Mode::Patrol | Mode::Look => {
                // De espaldas ve menos: premia acercarse por atrás.
                let seen = target.filter(|p| {
                    let ahead = (p.x - self.pos.x) * self.facing > 0.0;
                    self.sees(*p, level, if ahead { traits.sight } else { 46.0 })
                });
                if let Some(p) = seen {
                    self.facing = if p.x < self.pos.x { -1.0 } else { 1.0 };
                    self.enter(Mode::Chase);
                    events.push(Event::Alert);
                } else if self.mode == Mode::Look {
                    if self.t > 0.9 {
                        self.facing = -self.facing;
                        self.enter(Mode::Patrol);
                    }
                } else {
                    let far = (self.pos.x - self.home) * self.facing > PATROL_RANGE;
                    if far || !self.can_walk(level) {
                        self.enter(Mode::Look);
                    } else {
                        walk = PATROL_SPEED;
                    }
                }
            }
            Mode::Chase => match target.filter(|p| self.sees(*p, level, traits.sight * 1.4)) {
                Some(p) => {
                    let dx = p.x - self.pos.x;
                    if dx.abs() > 4.0 {
                        self.facing = dx.signum();
                    }
                    // La demora inicial deja ver el "¡!" antes de que arranque.
                    if self.t > 0.22 {
                        if dx.abs() < traits.reach {
                            self.enter(Mode::Windup);
                            if self.kind == Kind::BreakingBad {
                                events.push(Event::Aim);
                            }
                        } else if self.can_walk(level) {
                            walk = traits.chase;
                        }
                    }
                }
                None => {
                    if self.t > 0.5 {
                        self.home = self.pos.x;
                        self.enter(Mode::Look);
                    }
                }
            },
            Mode::Windup => {
                if self.t > traits.windup {
                    self.landed = false;
                    self.enter(Mode::Strike);
                    events.push(if self.kind == Kind::Guard { Event::Swing } else { Event::Shoot });
                }
            }
            Mode::Strike => {
                if self.t > traits.strike {
                    self.enter(Mode::Recover);
                }
            }
            Mode::Recover => {
                if self.t > traits.recover {
                    self.enter(Mode::Chase);
                }
            }
            Mode::Stagger => {
                if self.t > STAGGER {
                    self.enter(Mode::Chase);
                }
            }
            Mode::Dead => {}
        }
        if matches!(self.mode, Mode::Stagger | Mode::Dead) {
            self.vel.x -= (self.vel.x * 7.0 * dt).clamp(-self.vel.x.abs(), self.vel.x.abs());
        } else {
            self.vel.x = walk * self.facing;
            self.walked += walk * dt;
        }
        self.vel.y = (self.vel.y - GRAVITY * dt).max(-500.0);
        level.move_body(&mut self.pos, &mut self.vel, SIZE, dt, false);
    }

    /// `push` es la dirección del golpe. Devuelve true si murió.
    pub fn take_hit(&mut self, damage: i32, push: f32) -> bool {
        self.hp -= damage;
        self.flash = 0.09;
        self.facing = -push;
        if self.hp <= 0 {
            self.vel = Vec2::new(150.0 * push, 170.0);
            self.enter(Mode::Dead);
            return true;
        }
        // Un shuriken no corta un golpe ya lanzado; la katana sí.
        if damage > 1 || !matches!(self.mode, Mode::Windup | Mode::Strike) {
            self.vel.x = 110.0 * push;
            self.enter(Mode::Stagger);
        }
        false
    }

    pub fn frame(&self) -> usize {
        let at = |clip: Clip, seconds: f32| clip.first + ((self.t / seconds) as usize).min(clip.len - 1);
        let (idle, walk, windup, strike, hurt, death) = match self.kind {
            Kind::Guard => (guard::IDLE, guard::WALK, guard::WINDUP, guard::STRIKE, guard::HURT, guard::DEATH),
            Kind::BreakingBad => (hazmat::IDLE, hazmat::WALK, hazmat::AIM, hazmat::SHOOT, hazmat::HURT, hazmat::DEATH),
        };
        match self.mode {
            Mode::Patrol | Mode::Chase if self.vel.x.abs() > 1.0 => walk.first + (self.walked / 5.0) as usize % walk.len,
            Mode::Patrol | Mode::Look | Mode::Chase => idle.first + (self.t * 4.0) as usize % idle.len,
            Mode::Windup => at(windup, 0.1),
            Mode::Strike => at(Clip { len: 2, ..strike }, 0.07),
            Mode::Recover => strike.first + 2,
            Mode::Stagger => hurt.first,
            Mode::Dead => at(death, 0.12),
        }
    }
}
