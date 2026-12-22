//! Guardia de la fábrica: patrulla, persigue y pega con una picana, avisando antes del golpe.

use bevy::prelude::*;

use crate::{
    clips::{Clip, guard},
    level::Level,
};

pub const SIZE: Vec2 = Vec2::new(18.0, 50.0);
pub const DAMAGE: f32 = 20.0;
const HP: i32 = 4;
const PATROL_SPEED: f32 = 34.0;
const CHASE_SPEED: f32 = 88.0;
const PATROL_RANGE: f32 = 72.0;
const SIGHT: f32 = 165.0;
const REACH: f32 = 38.0;
const WINDUP: f32 = 0.38;
const STRIKE: f32 = 0.16;
const RECOVER: f32 = 0.5;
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
}

#[derive(Component, Clone, Debug)]
pub struct Guard {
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
    pub fn new(pos: Vec2) -> Self {
        Self {
            pos,
            prev: pos,
            vel: Vec2::ZERO,
            facing: -1.0,
            hp: HP,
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
        (self.mode == Mode::Strike && !self.landed).then(|| {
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
        self.t += dt;
        self.flash = (self.flash - dt).max(0.0);
        self.burn = (self.burn - dt).max(0.0);
        let mut walk = 0.0;
        match self.mode {
            Mode::Patrol | Mode::Look => {
                // De espaldas ve menos: premia acercarse por atrás.
                let seen = target.filter(|p| {
                    let ahead = (p.x - self.pos.x) * self.facing > 0.0;
                    self.sees(*p, level, if ahead { SIGHT } else { 46.0 })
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
            Mode::Chase => match target.filter(|p| self.sees(*p, level, SIGHT * 1.4)) {
                Some(p) => {
                    let dx = p.x - self.pos.x;
                    if dx.abs() > 4.0 {
                        self.facing = dx.signum();
                    }
                    // La demora inicial deja ver el "¡!" antes de que arranque.
                    if self.t > 0.22 {
                        if dx.abs() < REACH {
                            self.enter(Mode::Windup);
                        } else if self.can_walk(level) {
                            walk = CHASE_SPEED;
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
                if self.t > WINDUP {
                    self.landed = false;
                    self.enter(Mode::Strike);
                    events.push(Event::Swing);
                }
            }
            Mode::Strike => {
                if self.t > STRIKE {
                    self.enter(Mode::Recover);
                }
            }
            Mode::Recover => {
                if self.t > RECOVER {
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
        match self.mode {
            Mode::Patrol | Mode::Chase if self.vel.x.abs() > 1.0 => guard::WALK.first + (self.walked / 5.0) as usize % guard::WALK.len,
            Mode::Patrol | Mode::Look | Mode::Chase => guard::IDLE.first + (self.t * 4.0) as usize % guard::IDLE.len,
            Mode::Windup => at(guard::WINDUP, 0.1),
            Mode::Strike => at(Clip { len: 2, ..guard::STRIKE }, 0.06),
            Mode::Recover => guard::STRIKE.first + 2,
            Mode::Stagger => guard::HURT.first,
            Mode::Dead => at(guard::DEATH, 0.12),
        }
    }
}
