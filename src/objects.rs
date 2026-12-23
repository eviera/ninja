//! Objetos que se rompen: cajas, baldes tóxicos y el líquido que largan al explotar.

use bevy::prelude::*;

use crate::{
    game::{Fx, Hitstop, Transient, strike},
    guard::Guard,
    level::{Cell, Level, TILE},
    player::Player,
};

/// Demora entre el golpe y la explosión: da tiempo justo a salir de ahí.
pub const FUSE: f32 = 0.32;
/// Un balde alcanzado por otra explosión revienta casi enseguida.
const CHAIN_FUSE: f32 = 0.12;
const BLAST_RADIUS: f32 = 42.0;
const BLAST_DAMAGE_PLAYER: f32 = 15.0;
const BLAST_DAMAGE_GUARD: i32 = 2;
const DROPS: usize = 9;
const GOO_DAMAGE_PLAYER: f32 = 10.0;
const GOO_DAMAGE_GUARD: i32 = 1;
const GOO_BURN_PAUSE: f32 = 0.7;
const GOO_AIR_LIFE: f32 = 3.0;
pub const PUDDLE_LIFE: f32 = 2.6;
const GRAVITY: f32 = 900.0;
const EXPLOSION_TIME: f32 = 0.62;

fn overlap(a: Rect, b: Rect) -> bool {
    !a.intersect(b).is_empty()
}

// --- Cajas --------------------------------------------------------------------

/// Caja de 2x2 tiles. Quieta, ocupa la grilla del nivel; mientras cae, no.
#[derive(Component)]
pub struct Crate {
    /// Centro de la base.
    pub pos: Vec2,
    pub prev: Vec2,
    vel: f32,
    corner: IVec2,
    falling: bool,
}

impl Crate {
    pub fn new(corner: IVec2) -> Self {
        let pos = Vec2::new(corner.x as f32 + 1.0, corner.y as f32) * TILE;
        Self {
            pos,
            prev: pos,
            vel: 0.0,
            corner,
            falling: false,
        }
    }

    pub fn hitbox(&self) -> Rect {
        Rect::from_center_size(self.pos + Vec2::Y * TILE, Vec2::splat(TILE * 2.0))
    }

    pub fn shatter(&self, entity: Entity, level: &mut Level, commands: &mut Commands, fx: &mut MessageWriter<Fx>) {
        if !self.falling {
            level.set_crate(self.corner, false);
        }
        fx.write(Fx::CrateBroken(self.hitbox().center()));
        commands.entity(entity).despawn();
    }
}

/// Una caja sin apoyo cae; si le cae encima a alguien, se rompe (y a un guardia le duele).
pub fn step_crates(
    mut level: ResMut<Level>,
    time: Res<Time>,
    player: Single<&Player>,
    mut guards: Query<&mut Guard>,
    mut crates: Query<(Entity, &mut Crate)>,
    mut fx: MessageWriter<Fx>,
    mut commands: Commands,
) {
    let dt = time.delta_secs();
    for (entity, mut c) in &mut crates {
        let supported = |y: f32| [-8.0, 8.0].iter().any(|dx| level.floor_at(Vec2::new(c.pos.x + dx, y - 1.0)));
        if !c.falling {
            if supported(c.pos.y) {
                continue;
            }
            let corner = c.corner;
            level.set_crate(corner, false);
            (c.falling, c.vel) = (true, 0.0);
            continue;
        }
        let y = c.pos.y - (c.vel + GRAVITY * dt) * dt;
        let row = (y / TILE).floor();
        // Se apoya al cruzar el borde superior de un tile firme.
        if c.pos.y >= (row + 1.0) * TILE - 0.01 && supported(y + 1.0) {
            c.pos.y = (row + 1.0) * TILE;
            c.corner.y = row as i32 + 1;
            c.falling = false;
            let corner = c.corner;
            level.set_crate(corner, true);
            continue;
        }
        c.vel = (c.vel + GRAVITY * dt).min(500.0);
        c.pos.y = y;
        let area = c.hitbox();
        let guard = guards.iter_mut().find(|g| !g.is_dead() && overlap(g.hitbox(), area));
        if guard.is_some() || overlap(player.hitbox(), area) {
            if let Some(mut guard) = guard {
                let push = -guard.facing;
                strike(&mut guard, 2, push, area.center(), &mut fx);
            }
            c.shatter(entity, &mut level, &mut commands, &mut fx);
        } else if c.pos.y < -64.0 {
            commands.entity(entity).despawn();
        }
    }
}

// --- Baldes tóxicos -----------------------------------------------------------

#[derive(Component)]
pub struct Barrel {
    pub pos: Vec2,
    /// Segundos hasta explotar, si ya le pegaron.
    pub fuse: Option<f32>,
}

impl Barrel {
    pub fn new(pos: Vec2) -> Self {
        Self { pos, fuse: None }
    }

    pub fn is_lit(&self) -> bool {
        self.fuse.is_some()
    }

    pub fn center(&self) -> Vec2 {
        self.pos + Vec2::Y * 13.0
    }

    /// Un poco más alta que el dibujo, para que el shuriken tirado de pie también le dé.
    pub fn hitbox(&self) -> Rect {
        Rect::from_center_size(self.pos + Vec2::Y * 16.0, Vec2::new(20.0, 32.0))
    }

    pub fn light(&mut self, fuse: f32, fx: &mut MessageWriter<Fx>) {
        self.fuse = Some(fuse);
        fx.write(Fx::BarrelHit(self.center()));
    }
}

/// Animación de la explosión; el daño se aplica una sola vez, al reventar.
#[derive(Component)]
pub struct Explosion {
    pub pos: Vec2,
    age: f32,
}

impl Explosion {
    pub fn frame(&self) -> usize {
        ((self.age / EXPLOSION_TIME * 8.0) as usize).min(7)
    }
}

pub fn step_barrels(
    time: Res<Time>,
    mut player: Single<&mut Player>,
    mut guards: Query<&mut Guard>,
    mut barrels: Query<(Entity, &mut Barrel)>,
    mut blasts: Query<(Entity, &mut Explosion)>,
    mut stop: ResMut<Hitstop>,
    mut fx: MessageWriter<Fx>,
    mut commands: Commands,
) {
    let dt = time.delta_secs();
    for (entity, mut blast) in &mut blasts {
        blast.age += dt;
        if blast.age > EXPLOSION_TIME {
            commands.entity(entity).despawn();
        }
    }

    let mut burst = Vec::new();
    for (entity, mut barrel) in &mut barrels {
        if let Some(fuse) = &mut barrel.fuse {
            *fuse -= dt;
            if *fuse <= 0.0 {
                burst.push(barrel.center());
                commands.entity(entity).despawn();
            }
        }
    }
    for at in burst {
        fx.write(Fx::Explosion(at));
        stop.0 = stop.0.max(0.05);
        commands.spawn((Explosion { pos: at, age: 0.0 }, Transient));
        for i in 0..DROPS {
            // Abanico parejo hacia arriba y los costados, con velocidades alternadas.
            let angle = (i as f32 / (DROPS - 1) as f32 - 0.5) * 2.5;
            let speed = 190.0 + (i * 53 % 90) as f32;
            let vel = Vec2::new(angle.sin(), angle.cos()) * speed;
            commands.spawn((Goo::new(at, vel), Transient));
        }

        let reached = |r: Rect| at.distance(at.clamp(r.min, r.max)) < BLAST_RADIUS;
        if reached(player.hitbox()) {
            hurt_player(&mut player, BLAST_DAMAGE_PLAYER, at.x, &mut fx);
        }
        for mut guard in &mut guards {
            if !guard.is_dead() && !guard.kind.toxic_proof() && reached(guard.hitbox()) {
                let push = if guard.pos.x < at.x { -1.0 } else { 1.0 };
                guard.burn = GOO_BURN_PAUSE;
                strike(&mut guard, BLAST_DAMAGE_GUARD, push, at, &mut fx);
            }
        }
        for (_, mut other) in &mut barrels {
            if !other.is_lit() && reached(other.hitbox()) {
                other.light(CHAIN_FUSE, &mut fx);
            }
        }
    }
}

fn hurt_player(player: &mut Player, damage: f32, from_x: f32, fx: &mut MessageWriter<Fx>) {
    let mut events = Vec::new();
    player.take_damage(damage, from_x, &mut events);
    for e in events {
        fx.write(Fx::Player(e, player.pos, player.facing));
    }
}

// --- Líquido ------------------------------------------------------------------

/// Gota en el aire o charco en el piso. Quema a quien la toque sin traje protector.
#[derive(Component)]
pub struct Goo {
    pub pos: Vec2,
    pub prev: Vec2,
    vel: Vec2,
    pub age: f32,
    pub landed: bool,
}

impl Goo {
    pub fn new(pos: Vec2, vel: Vec2) -> Self {
        Self {
            pos,
            prev: pos,
            vel,
            age: 0.0,
            landed: false,
        }
    }

    pub fn hitbox(&self) -> Rect {
        let size = if self.landed { Vec2::new(14.0, 3.0) } else { Vec2::splat(6.0) };
        Rect::from_center_size(self.pos + Vec2::Y * size.y / 2.0, size)
    }

    /// Devuelve false cuando ya se secó.
    pub fn step(&mut self, level: &Level, dt: f32) -> bool {
        self.age += dt;
        if self.landed {
            // Si rompen la caja que tenía abajo, vuelve a caer.
            if !level.floor_at(self.pos - Vec2::Y * 2.0) {
                (self.landed, self.vel, self.age) = (false, Vec2::ZERO, 0.0);
            }
            return self.age < PUDDLE_LIFE;
        }
        let was_falling = self.vel.y <= 0.0;
        self.vel.y -= GRAVITY * dt;
        if level
            .move_body(&mut self.pos, &mut self.vel, Vec2::splat(4.0), dt, !was_falling)
            .ground
        {
            (self.landed, self.age) = (true, 0.0);
        }
        // Si cae en el desecho tóxico, se mezcla y desaparece.
        self.age < GOO_AIR_LIFE && level.cell_at(self.pos) != Cell::Toxic
    }
}

pub fn step_goo(
    level: Res<Level>,
    time: Res<Time>,
    mut player: Single<&mut Player>,
    mut guards: Query<&mut Guard>,
    mut drops: Query<(Entity, &mut Goo)>,
    mut fx: MessageWriter<Fx>,
    mut commands: Commands,
) {
    for (entity, mut goo) in &mut drops {
        if !goo.step(&level, time.delta_secs()) {
            commands.entity(entity).despawn();
            continue;
        }
        let area = goo.hitbox();
        if overlap(player.hitbox(), area) {
            hurt_player(&mut player, GOO_DAMAGE_PLAYER, goo.pos.x, &mut fx);
        }
        for mut guard in &mut guards {
            if !guard.is_dead() && !guard.kind.toxic_proof() && guard.burn == 0.0 && overlap(guard.hitbox(), area) {
                guard.burn = GOO_BURN_PAUSE;
                let push = if guard.pos.x < goo.pos.x { -1.0 } else { 1.0 };
                strike(&mut guard, GOO_DAMAGE_GUARD, push, goo.pos, &mut fx);
            }
        }
    }
}
