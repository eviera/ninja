//! El Ninja. Toda la lógica de movimiento vive en `Player::step`, que no depende del motor.

use bevy::prelude::*;

use crate::{
    clips::{Clip, ninja},
    controls::Controls,
    level::{Cell, Level},
};

/// Caja de colisión parado y agachado.
pub const SIZE: Vec2 = Vec2::new(16.0, 46.0);
const CROUCH_SIZE: Vec2 = Vec2::new(16.0, 30.0);

// --- Sensación del movimiento (píxeles y segundos). Tocar acá para ajustar. ---
const RUN_SPEED: f32 = 205.0;
const GROUND_ACCEL: f32 = 2300.0;
const GROUND_BRAKE: f32 = 2900.0;
const AIR_ACCEL: f32 = 1650.0;
/// Altura del salto y tiempo hasta el punto más alto: de acá salen gravedad e impulso.
const JUMP_HEIGHT: f32 = 84.0;
const JUMP_RISE_TIME: f32 = 0.35;
const DOUBLE_JUMP_HEIGHT: f32 = 74.0;
/// Se cae más rápido de lo que se sube, para que el salto no flote.
const FALL_GRAVITY: f32 = 1.35;
const MAX_FALL: f32 = 540.0;
/// Cerca del punto más alto la gravedad afloja, para dar tiempo a apuntar.
const APEX_SPEED: f32 = 55.0;
const APEX_GRAVITY: f32 = 0.55;
/// Al soltar el botón se corta el impulso: toque corto, salto corto.
const JUMP_CUT: f32 = 0.42;
/// Margen para saltar justo después de dejar un borde.
const COYOTE: f32 = 0.09;
/// Margen para apretar saltar justo antes de tocar el piso.
const JUMP_BUFFER: f32 = 0.12;
const DROP_TIME: f32 = 0.16;
const FLIP_TIME: f32 = 0.36;

const GRAVITY: f32 = 2.0 * JUMP_HEIGHT / (JUMP_RISE_TIME * JUMP_RISE_TIME);

// --- Combate ---
pub const MAX_HP: f32 = 100.0;
const SLASH_FRAMES: [f32; 5] = [0.025, 0.05, 0.055, 0.05, 0.07];
/// Cuadro desde el que el corte ya pegó: agacharse, pararse, darse vuelta o tirar lo interrumpe.
const SLASH_RECOVERY: usize = 3;
/// Cuadro desde el que se puede encadenar otro corte.
const SLASH_CHAIN: usize = 4;
/// Un ataque apretado un poco antes de tiempo sale apenas se puede.
const ATTACK_BUFFER: f32 = 0.18;
const THROW_TIME: f32 = 0.2;
const THROW_COOLDOWN: f32 = 0.18;
const HURT_TIME: f32 = 0.22;
const INVULNERABLE: f32 = 1.0;
const TOXIC_DAMAGE: f32 = 20.0;

/// Lo que pasó durante un paso, para que el resto del juego ponga sonido y efectos.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    Jump,
    DoubleJump,
    Land,
    Step,
    Slash,
    Throw,
    NoShuriken,
    Recharged,
    Hurt,
    Splash,
    Died,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cut {
    /// De arriba hacia abajo.
    Down,
    /// Diagonal, de arriba adelante hacia abajo atrás.
    Cross,
    /// Barrido a lo ancho, agachado.
    Low,
    /// Hacia arriba, para alcanzar a quien esté en una pasarela.
    Up,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Slash {
    pub t: f32,
    pub kind: Cut,
    /// Cambia con cada corte: evita golpear dos veces al mismo enemigo.
    pub id: u32,
}

#[derive(Component, Clone, Debug)]
pub struct Player {
    pub pos: Vec2,
    /// Posición en el paso anterior, para interpolar el dibujo.
    pub prev: Vec2,
    pub vel: Vec2,
    pub facing: f32,
    pub grounded: bool,
    pub crouching: bool,
    pub hp: f32,
    pub shurikens: u32,
    pub max_shurikens: u32,
    /// Segundos que tarda en volver cada shuriken.
    pub recharge_time: f32,
    pub recharge: f32,
    pub max_air_jumps: u32,
    pub slash: Option<Slash>,
    pub invulnerable: f32,
    pub flip: f32,
    air_jumps: u32,
    coyote: f32,
    jump_buffer: f32,
    rising: bool,
    drop: f32,
    throwing: f32,
    throw_cooldown: f32,
    attack_buffer: f32,
    throw_buffer: f32,
    combo: Cut,
    combo_window: f32,
    slash_id: u32,
    hurt: f32,
    landing: f32,
    dead: f32,
    run_distance: f32,
    clock: f32,
    safe: Vec2,
    on_catwalk: bool,
}

impl Player {
    pub fn new(pos: Vec2) -> Self {
        Self {
            pos,
            prev: pos,
            vel: Vec2::ZERO,
            facing: 1.0,
            grounded: true,
            crouching: false,
            hp: MAX_HP,
            shurikens: 5,
            max_shurikens: 5,
            recharge_time: 1.5,
            recharge: 0.0,
            max_air_jumps: 1,
            slash: None,
            invulnerable: 0.0,
            flip: 0.0,
            air_jumps: 1,
            coyote: 0.0,
            jump_buffer: 0.0,
            rising: false,
            drop: 0.0,
            throwing: 0.0,
            throw_cooldown: 0.0,
            attack_buffer: 0.0,
            throw_buffer: 0.0,
            combo: Cut::Down,
            combo_window: 0.0,
            slash_id: 0,
            hurt: 0.0,
            landing: 0.0,
            dead: 0.0,
            run_distance: 0.0,
            clock: 0.0,
            safe: pos,
            on_catwalk: false,
        }
    }

    pub fn is_dead(&self) -> bool {
        self.hp <= 0.0
    }

    fn size(&self) -> Vec2 {
        if self.crouching { CROUCH_SIZE } else { SIZE }
    }

    pub fn hitbox(&self) -> Rect {
        let size = self.size();
        Rect::from_center_size(self.pos + Vec2::Y * size.y / 2.0, size)
    }

    /// De dónde sale el shuriken.
    pub fn throw_origin(&self) -> Vec2 {
        self.pos + Vec2::new(10.0 * self.facing, if self.crouching { 20.0 } else { 31.0 })
    }

    pub fn step(&mut self, input: Controls, level: &Level, dt: f32, events: &mut Vec<Event>) {
        self.clock += dt;
        for t in [
            &mut self.coyote,
            &mut self.jump_buffer,
            &mut self.drop,
            &mut self.throwing,
            &mut self.throw_cooldown,
            &mut self.attack_buffer,
            &mut self.throw_buffer,
            &mut self.combo_window,
            &mut self.hurt,
            &mut self.landing,
            &mut self.invulnerable,
            &mut self.flip,
        ] {
            *t = (*t - dt).max(0.0);
        }
        let dead = self.is_dead();
        if dead {
            self.dead += dt;
        }
        let input = if dead || self.hurt > 0.0 { Controls::default() } else { input };

        self.recharge_shurikens(dt, events);
        self.crouch(input, level);
        self.run(input, dead, dt);
        self.jump(input, events);
        self.fall(input, dt);
        self.fight(input, dt, events);

        let was_grounded = self.grounded;
        let speed = self.vel.y;
        let size = self.size();
        let contacts = level.move_body(&mut self.pos, &mut self.vel, size, dt, self.drop > 0.0);
        self.grounded = contacts.ground;
        if self.grounded {
            self.coyote = COYOTE;
            self.air_jumps = self.max_air_jumps;
            self.rising = false;
            self.flip = 0.0;
            if !was_grounded && speed < -120.0 {
                self.landing = 0.09;
                events.push(Event::Land);
            }
            self.remember_safe_ground(level);
            self.footsteps(dt, events);
        }
        if !dead && level.cell_at(self.pos + Vec2::Y * 6.0) == Cell::Toxic {
            self.fall_in_toxic(events);
        }
    }

    fn recharge_shurikens(&mut self, dt: f32, events: &mut Vec<Event>) {
        if self.shurikens >= self.max_shurikens {
            self.recharge = 0.0;
            return;
        }
        self.recharge += dt / self.recharge_time;
        if self.recharge >= 1.0 {
            self.recharge = 0.0;
            self.shurikens += 1;
            events.push(Event::Recharged);
        }
    }

    fn crouch(&mut self, input: Controls, level: &Level) {
        // La postura responde siempre en el acto, aunque haya un corte o un lanzamiento en curso.
        let before = self.crouching;
        let stuck = before && level.overlaps(self.pos, SIZE);
        self.crouching = self.grounded && !self.is_dead() && (input.down || stuck);
        if self.crouching == before {
            return;
        }
        if self.slash_recovering() {
            self.end_slash();
        } else if let Some(slash) = &mut self.slash {
            // El corte sigue por donde iba, pero en la postura nueva.
            slash.kind = match slash.kind {
                _ if self.crouching => Cut::Low,
                Cut::Low => Cut::Down,
                kind => kind,
            };
        }
    }

    fn slash_recovering(&self) -> bool {
        self.slash_frame().is_some_and(|i| i >= SLASH_RECOVERY)
    }

    fn end_slash(&mut self) {
        self.slash = None;
        self.combo_window = 0.3;
    }

    fn run(&mut self, input: Controls, dead: bool, dt: f32) {
        // Agachado frena, pero puede darse vuelta.
        let target = if self.crouching { 0.0 } else { input.x * RUN_SPEED };
        let accel = if !self.grounded {
            // En el aire, sin tocar nada, se conserva casi toda la velocidad.
            if input.x == 0.0 { AIR_ACCEL * 0.55 } else { AIR_ACCEL }
        } else if target == 0.0 || target * self.vel.x < 0.0 {
            GROUND_BRAKE
        } else {
            GROUND_ACCEL
        };
        if self.hurt == 0.0 || dead {
            self.vel.x += (target - self.vel.x).clamp(-accel * dt, accel * dt);
        }
        if input.x != 0.0 && input.x.signum() != self.facing && self.throwing == 0.0 {
            if self.slash_recovering() {
                self.end_slash();
            }
            if self.slash.is_none() {
                self.facing = input.x.signum();
            }
        }
    }

    fn jump(&mut self, input: Controls, events: &mut Vec<Event>) {
        if input.jump {
            self.jump_buffer = JUMP_BUFFER;
        }
        if self.jump_buffer > 0.0 && self.coyote > 0.0 {
            self.jump_buffer = 0.0;
            self.coyote = 0.0;
            if input.down && self.on_catwalk {
                self.drop = DROP_TIME;
                return;
            }
            self.vel.y = (2.0 * GRAVITY * JUMP_HEIGHT).sqrt();
            self.rising = true;
            events.push(Event::Jump);
        } else if input.jump && self.air_jumps > 0 {
            self.jump_buffer = 0.0;
            self.air_jumps -= 1;
            self.vel.y = (2.0 * GRAVITY * DOUBLE_JUMP_HEIGHT).sqrt();
            // El doble salto permite cambiar de dirección en el acto.
            if input.x != 0.0 {
                self.vel.x = input.x * RUN_SPEED;
            }
            self.rising = true;
            self.flip = FLIP_TIME;
            events.push(Event::DoubleJump);
        }
        if self.rising && !input.jump_held && self.vel.y > 0.0 {
            self.vel.y *= JUMP_CUT;
            self.rising = false;
        }
    }

    fn fall(&mut self, input: Controls, dt: f32) {
        let factor = if self.vel.y.abs() < APEX_SPEED && input.jump_held && !self.grounded {
            APEX_GRAVITY
        } else if self.vel.y < 0.0 {
            FALL_GRAVITY
        } else {
            1.0
        };
        self.vel.y = (self.vel.y - GRAVITY * factor * dt).max(-MAX_FALL);
    }

    fn fight(&mut self, input: Controls, dt: f32, events: &mut Vec<Event>) {
        if input.attack {
            self.attack_buffer = ATTACK_BUFFER;
        }
        if input.throw {
            self.throw_buffer = ATTACK_BUFFER;
        }
        if let Some(slash) = &mut self.slash {
            slash.t += dt;
            if slash.t >= SLASH_FRAMES.iter().sum() {
                self.end_slash();
            }
        }
        if self.hurt > 0.0 || self.is_dead() {
            self.slash = None;
            return;
        }
        if self.attack_buffer > 0.0 && self.slash_frame().is_none_or(|i| i >= SLASH_CHAIN) {
            if self.slash.is_some() {
                self.end_slash();
            }
            self.attack_buffer = 0.0;
            self.combo = match self.combo {
                _ if input.up => Cut::Up,
                _ if self.crouching => Cut::Low,
                Cut::Down if self.combo_window > 0.0 => Cut::Cross,
                _ => Cut::Down,
            };
            self.slash_id += 1;
            self.throwing = 0.0;
            if input.x != 0.0 {
                self.facing = input.x.signum();
            }
            self.slash = Some(Slash {
                t: 0.0,
                kind: self.combo,
                id: self.slash_id,
            });
            events.push(Event::Slash);
        }
        let free = self.slash.is_none() || self.slash_recovering();
        if self.throw_buffer > 0.0 && free && self.throw_cooldown == 0.0 {
            self.throw_buffer = 0.0;
            if self.slash.is_some() && self.shurikens > 0 {
                self.end_slash();
            }
            if self.shurikens > 0 {
                if input.x != 0.0 {
                    self.facing = input.x.signum();
                }
                self.shurikens -= 1;
                self.throwing = THROW_TIME;
                self.throw_cooldown = THROW_COOLDOWN;
                self.flip = 0.0;
                events.push(Event::Throw);
            } else {
                events.push(Event::NoShuriken);
            }
        }
    }

    fn slash_frame(&self) -> Option<usize> {
        let mut t = self.slash?.t;
        for (i, d) in SLASH_FRAMES.iter().enumerate() {
            if t < *d {
                return Some(i);
            }
            t -= d;
        }
        Some(SLASH_FRAMES.len() - 1)
    }

    /// Zona que cubre la hoja, según el corte.
    fn blade(&self, cut: Cut) -> Rect {
        let (back, front, low, high) = match cut {
            Cut::Down | Cut::Cross => (8.0, 50.0, 0.0, 64.0),
            Cut::Low => (8.0, 50.0, 0.0, 34.0),
            Cut::Up => (30.0, 36.0, 34.0, 104.0),
        };
        let a = self.pos + Vec2::new(-back * self.facing, low);
        Rect::from_corners(a, self.pos + Vec2::new(front * self.facing, high))
    }

    /// Lo que corta la katana, solo mientras la estela está activa.
    pub fn slash_hitbox(&self) -> Option<(Slash, Rect)> {
        let slash = self.slash?;
        matches!(self.slash_frame()?, 1 | 2).then(|| (slash, self.blade(slash.kind)))
    }

    /// Lo que la katana desvía. Es más generoso que el corte: cubre casi todo el movimiento.
    pub fn parry_hitbox(&self) -> Option<Rect> {
        let slash = self.slash?;
        (self.slash_frame()? < 4).then(|| self.blade(slash.kind))
    }

    /// Devuelve true si el golpe entró.
    pub fn take_damage(&mut self, amount: f32, from_x: f32, events: &mut Vec<Event>) -> bool {
        if self.invulnerable > 0.0 || self.is_dead() {
            return false;
        }
        let away = if self.pos.x < from_x { -1.0 } else { 1.0 };
        self.vel = Vec2::new(190.0 * away, 210.0);
        self.grounded = false;
        self.coyote = 0.0;
        self.lose_hp(amount, events);
        true
    }

    fn lose_hp(&mut self, amount: f32, events: &mut Vec<Event>) {
        self.hp = (self.hp - amount).max(0.0);
        self.hurt = HURT_TIME;
        self.invulnerable = INVULNERABLE;
        self.rising = false;
        self.flip = 0.0;
        self.slash = None;
        events.push(if self.is_dead() { Event::Died } else { Event::Hurt });
    }

    /// Caer al desecho tóxico siempre duele y devuelve al último piso firme.
    fn fall_in_toxic(&mut self, events: &mut Vec<Event>) {
        events.push(Event::Splash);
        self.lose_hp(TOXIC_DAMAGE, events);
        self.vel = Vec2::ZERO;
        self.pos = self.safe;
        self.prev = self.safe;
    }

    /// Solo cuenta como firme un lugar con piso a ambos lados, para no reaparecer en un borde.
    fn remember_safe_ground(&mut self, level: &Level) {
        let below = |dx: f32| self.pos + Vec2::new(dx, -4.0);
        self.on_catwalk = !level.solid_at(below(-7.0)) && !level.solid_at(below(0.0)) && !level.solid_at(below(7.0));
        if [-26.0, 0.0, 26.0].iter().all(|dx| level.floor_at(below(*dx))) {
            self.safe = self.pos;
        }
    }

    fn footsteps(&mut self, dt: f32, events: &mut Vec<Event>) {
        if self.vel.x.abs() < 25.0 {
            self.run_distance = 0.0;
            return;
        }
        let half = |d: f32| (d / (STRIDE / 2.0)).floor();
        let before = half(self.run_distance);
        self.run_distance += self.vel.x.abs() * dt;
        if half(self.run_distance) != before {
            events.push(Event::Step);
        }
    }

    /// Cuadro de animación que corresponde a este momento.
    pub fn frame(&self) -> usize {
        let at = |clip: Clip, i: usize| clip.first + i.min(clip.len - 1);
        let cycle = |clip: Clip, fps: f32| clip.first + (self.clock * fps) as usize % clip.len;
        if self.is_dead() {
            return at(ninja::DEATH, (self.dead / 0.13) as usize);
        }
        if self.hurt > 0.0 {
            return at(ninja::HURT, 0);
        }
        if let (Some(slash), Some(i)) = (self.slash, self.slash_frame()) {
            let clip = match (slash.kind, self.grounded) {
                (Cut::Low, _) => ninja::CROUCH_SLASH,
                (Cut::Up, true) => ninja::UP_SLASH,
                (Cut::Up, false) => ninja::AIR_UP_SLASH,
                (Cut::Down, true) => ninja::SLASH1,
                (Cut::Down, false) => ninja::AIR_SLASH1,
                (Cut::Cross, true) => ninja::SLASH2,
                (Cut::Cross, false) => ninja::AIR_SLASH2,
            };
            return at(clip, i);
        }
        if self.throwing > 0.0 {
            let clip = if self.crouching { ninja::CROUCH_THROW } else { ninja::THROW };
            return at(clip, ((1.0 - self.throwing / THROW_TIME) * 3.4) as usize);
        }
        if self.crouching {
            return cycle(ninja::CROUCH, 3.0);
        }
        if self.flip > 0.0 {
            return at(ninja::FLIP, ((1.0 - self.flip / FLIP_TIME) * 6.0) as usize);
        }
        if !self.grounded && self.coyote == 0.0 {
            return cycle(if self.vel.y > -30.0 { ninja::JUMP } else { ninja::FALL }, 12.0);
        }
        if self.vel.x.abs() > 25.0 {
            return ninja::RUN.first + (self.run_distance / STRIDE * ninja::RUN.len as f32) as usize % ninja::RUN.len;
        }
        if self.landing > 0.0 {
            return at(ninja::LAND, 0);
        }
        cycle(ninja::IDLE, 7.0)
    }
}

/// Distancia que recorre un ciclo completo de la animación de correr.
const STRIDE: f32 = 104.0;
