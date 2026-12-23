//! Reglas del juego: conecta al Ninja, los guardias y los shurikens en cada paso de simulación.

use bevy::prelude::*;

use crate::{
    controls::{Controls, MenuInput},
    guard::{self, Guard},
    level::{Level, TILE},
    objects::{self, Barrel, Crate, Goo},
    player::{self, Cut, Player},
};

/// Pasos de simulación por segundo.
pub const TICK_RATE: f64 = 120.0;
const SHURIKEN_SPEED: f32 = 430.0;
const SHURIKEN_LIFE: f32 = 1.1;
/// Apenas más rápida que el Ninja corriendo: se puede saltar, esquivar agachado o cortar con la katana.
const BULLET_SPEED: f32 = 212.5;
const BULLET_LIFE: f32 = 3.0;
const BULLET_DAMAGE: f32 = 15.0;
const KATANA_DAMAGE: i32 = 2;
const SHURIKEN_DAMAGE: i32 = 1;

#[derive(Resource, Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    Playing,
    Paused,
    /// Segundos desde que cayó el Ninja.
    Dead(f32),
    Won,
}

/// Micropausa al conectar un golpe, para que se sienta.
#[derive(Resource, Default)]
pub struct Hitstop(pub f32);

/// Todo lo que se ve o se escucha como consecuencia de la simulación.
#[derive(Message, Clone, Copy, Debug)]
pub enum Fx {
    Player(player::Event, Vec2, f32),
    Guard(guard::Event, Vec2),
    /// Golpe a un guardia: posición y dirección.
    Hit(Vec2, f32),
    GuardDown(Vec2, f32),
    Clink(Vec2, f32),
    /// Bala cortada en el aire por la katana.
    BulletCut(Vec2, f32),
    CrateBroken(Vec2),
    BarrelHit(Vec2),
    Explosion(Vec2),
    Won,
    Pause,
}

#[derive(Component)]
pub struct Shuriken {
    pub pos: Vec2,
    pub prev: Vec2,
    pub dir: f32,
    pub age: f32,
}

#[derive(Component)]
pub struct Bullet {
    pub pos: Vec2,
    pub prev: Vec2,
    pub dir: f32,
    age: f32,
}

/// Entidades que se borran al reiniciar el nivel.
#[derive(Component)]
pub struct Transient;

pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Time::<Fixed>::from_hz(TICK_RATE))
            .insert_resource(Level::factory())
            .insert_resource(Phase::Playing)
            .init_resource::<Hitstop>()
            .add_message::<Fx>()
            .add_systems(Startup, spawn_actors)
            .add_systems(Update, menu)
            .add_systems(
                FixedUpdate,
                (
                    remember_positions,
                    count_hitstop,
                    (
                        step_player,
                        step_guards,
                        step_shurikens,
                        step_bullets,
                        slash_things,
                        objects::step_crates,
                        objects::step_barrels,
                        objects::step_goo,
                        finish,
                    )
                        .chain()
                        .run_if(running),
                )
                    .chain(),
            );
    }
}

fn running(phase: Res<Phase>, stop: Res<Hitstop>) -> bool {
    stop.0 <= 0.0 && matches!(*phase, Phase::Playing | Phase::Dead(_))
}

fn count_hitstop(time: Res<Time>, mut stop: ResMut<Hitstop>) {
    stop.0 = (stop.0 - time.delta_secs()).max(0.0);
}

fn spawn_actors(mut commands: Commands, level: Res<Level>) {
    populate(&mut commands, &level);
}

fn populate(commands: &mut Commands, level: &Level) {
    commands.spawn((Player::new(level.start), Transient));
    for &(kind, pos) in &level.guards {
        commands.spawn((Guard::new(kind, pos), Transient));
    }
    for &corner in &level.crates {
        commands.spawn((Crate::new(corner), Transient));
    }
    for &pos in &level.barrels {
        commands.spawn((Barrel::new(pos), Transient));
    }
}

fn menu(
    input: Res<MenuInput>,
    mut phase: ResMut<Phase>,
    mut controls: ResMut<Controls>,
    mut fx: MessageWriter<Fx>,
    mut exit: MessageWriter<AppExit>,
    mut commands: Commands,
    old: Query<Entity, With<Transient>>,
    mut level: ResMut<Level>,
) {
    let mut restart = false;
    match *phase {
        Phase::Playing if input.pause => {
            *phase = Phase::Paused;
            fx.write(Fx::Pause);
        }
        Phase::Paused => {
            controls.clear_presses();
            if input.quit {
                exit.write(AppExit::Success);
            } else if input.pause {
                *phase = Phase::Playing;
                fx.write(Fx::Pause);
            }
        }
        Phase::Dead(t) if t > 1.0 => restart = input.confirm,
        Phase::Won => {
            if input.quit {
                exit.write(AppExit::Success);
            }
            restart = input.confirm;
        }
        _ => {}
    }
    if restart {
        old.iter().for_each(|e| commands.entity(e).despawn());
        *level = Level::factory();
        populate(&mut commands, &level);
        controls.clear_presses();
        *phase = Phase::Playing;
    }
}

/// Va siempre, incluso en pausa: así el dibujo interpolado queda quieto.
fn remember_positions(
    mut players: Query<&mut Player>,
    mut guards: Query<&mut Guard>,
    mut stars: Query<&mut Shuriken>,
    mut crates: Query<&mut Crate>,
    mut goo: Query<&mut Goo>,
    mut bullets: Query<&mut Bullet>,
) {
    bullets.iter_mut().for_each(|mut b| b.prev = b.pos);
    crates.iter_mut().for_each(|mut c| c.prev = c.pos);
    goo.iter_mut().for_each(|mut g| g.prev = g.pos);
    players.iter_mut().for_each(|mut p| p.prev = p.pos);
    guards.iter_mut().for_each(|mut g| g.prev = g.pos);
    stars.iter_mut().for_each(|mut s| s.prev = s.pos);
}

fn step_player(
    mut controls: ResMut<Controls>,
    level: Res<Level>,
    time: Res<Time>,
    mut player: Single<&mut Player>,
    mut fx: MessageWriter<Fx>,
    mut commands: Commands,
) {
    let mut events = Vec::new();
    player.step(controls.take(), &level, time.delta_secs(), &mut events);
    for event in events {
        if event == player::Event::Throw {
            let pos = player.throw_origin();
            commands.spawn((
                Shuriken {
                    pos,
                    prev: pos,
                    dir: player.facing,
                    age: 0.0,
                },
                Transient,
            ));
        }
        fx.write(Fx::Player(event, player.pos, player.facing));
    }
}

fn step_guards(
    level: Res<Level>,
    time: Res<Time>,
    mut player: Single<&mut Player>,
    mut guards: Query<&mut Guard>,
    mut stop: ResMut<Hitstop>,
    mut fx: MessageWriter<Fx>,
    mut commands: Commands,
) {
    let target = (!player.is_dead()).then_some(player.pos);
    let mut events = Vec::new();
    for mut guard in &mut guards {
        guard.step(target, &level, time.delta_secs(), &mut events);
        for e in events.drain(..) {
            if e == guard::Event::Shoot {
                let pos = guard.pos + Vec2::new(16.0 * guard.facing, guard::MUZZLE_HEIGHT);
                let bullet = Bullet {
                    pos,
                    prev: pos,
                    dir: guard.facing,
                    age: 0.0,
                };
                commands.spawn((bullet, Transient));
            }
            fx.write(Fx::Guard(e, guard.pos));
        }
        if let Some(area) = guard.strike_hitbox()
            && !area.intersect(player.hitbox()).is_empty()
        {
            let mut hurt = Vec::new();
            if player.take_damage(guard::DAMAGE, guard.pos.x, &mut hurt) {
                guard.landed = true;
                stop.0 = 0.07;
            }
            for e in hurt {
                fx.write(Fx::Player(e, player.pos, player.facing));
            }
        }
    }
}

fn step_shurikens(
    mut level: ResMut<Level>,
    time: Res<Time>,
    mut stars: Query<(Entity, &mut Shuriken)>,
    mut guards: Query<&mut Guard>,
    mut barrels: Query<&mut Barrel>,
    crates: Query<(Entity, &Crate)>,
    mut fx: MessageWriter<Fx>,
    mut commands: Commands,
) {
    let mut broken = Vec::new();
    for (entity, mut star) in &mut stars {
        star.age += time.delta_secs();
        star.pos.x += star.dir * SHURIKEN_SPEED * time.delta_secs();
        let area = Rect::from_center_size(star.pos, Vec2::splat(7.0));
        let touches = |r: Rect| !r.intersect(area).is_empty();
        if let Some(mut guard) = guards.iter_mut().find(|g| !g.is_dead() && touches(g.hitbox())) {
            strike(&mut guard, SHURIKEN_DAMAGE, star.dir, star.pos, &mut fx);
        } else if let Some(mut barrel) = barrels.iter_mut().find(|b| !b.is_lit() && touches(b.hitbox())) {
            barrel.light(objects::FUSE, &mut fx);
        } else if let Some((id, c)) = crates.iter().find(|(id, c)| !broken.contains(id) && touches(c.hitbox())) {
            broken.push(id);
            c.shatter(id, &mut level, &mut commands, &mut fx);
        } else if level.solid_at(star.pos) {
            fx.write(Fx::Clink(star.pos, star.dir));
        } else if star.age < SHURIKEN_LIFE {
            continue;
        }
        commands.entity(entity).despawn();
    }
}

/// Las balas chocan contra paredes y cajas, y harían explotar un balde si le dieran.
fn step_bullets(
    level: Res<Level>,
    time: Res<Time>,
    mut player: Single<&mut Player>,
    mut bullets: Query<(Entity, &mut Bullet)>,
    mut barrels: Query<&mut Barrel>,
    mut stop: ResMut<Hitstop>,
    mut fx: MessageWriter<Fx>,
    mut commands: Commands,
) {
    for (entity, mut bullet) in &mut bullets {
        bullet.age += time.delta_secs();
        bullet.pos.x += bullet.dir * BULLET_SPEED * time.delta_secs();
        let area = Rect::from_center_size(bullet.pos, Vec2::new(8.0, 4.0));
        let touches = |r: Rect| !r.intersect(area).is_empty();
        if player.parry_hitbox().is_some_and(touches) {
            fx.write(Fx::BulletCut(bullet.pos, bullet.dir));
            stop.0 = stop.0.max(0.04);
        } else if !player.is_dead() && touches(player.hitbox()) {
            // Durante la invulnerabilidad la atraviesa sin gastarse.
            let mut hurt = Vec::new();
            if !player.take_damage(BULLET_DAMAGE, bullet.pos.x - bullet.dir * 20.0, &mut hurt) {
                continue;
            }
            stop.0 = 0.06;
            for e in hurt {
                fx.write(Fx::Player(e, player.pos, player.facing));
            }
        } else if let Some(mut barrel) = barrels.iter_mut().find(|b| !b.is_lit() && touches(b.hitbox())) {
            barrel.light(objects::FUSE, &mut fx);
        } else if level.solid_at(bullet.pos) {
            fx.write(Fx::Clink(bullet.pos, bullet.dir));
        } else if bullet.age < BULLET_LIFE {
            continue;
        }
        commands.entity(entity).despawn();
    }
}

/// Entre el Ninja y un enemigo de arriba no puede haber un piso macizo; una pasarela sí.
fn open_above(level: &Level, from: Vec2, target: Vec2) -> bool {
    let steps = ((target.y - from.y) / 8.0) as i32;
    (0..=steps).all(|i| !level.solid_at(Vec2::new(target.x, from.y + 8.0 * i as f32)))
}

fn slash_things(
    player: Single<&Player>,
    mut level: ResMut<Level>,
    mut guards: Query<&mut Guard>,
    mut barrels: Query<&mut Barrel>,
    crates: Query<(Entity, &Crate)>,
    mut stop: ResMut<Hitstop>,
    mut fx: MessageWriter<Fx>,
    mut commands: Commands,
) {
    let Some((slash, area)) = player.slash_hitbox() else { return };
    let touches = |r: Rect| !r.intersect(area).is_empty();
    for mut guard in &mut guards {
        if guard.is_dead() || guard.last_slash == slash.id || !touches(guard.hitbox()) {
            continue;
        }
        if slash.kind == Cut::Up && !open_above(&level, player.pos + Vec2::Y * 30.0, guard.pos) {
            continue;
        }
        guard.last_slash = slash.id;
        let at = guard.center() + Vec2::new(-6.0 * player.facing, 6.0);
        let killed = strike(&mut guard, KATANA_DAMAGE, player.facing, at, &mut fx);
        stop.0 = if killed { 0.09 } else { 0.055 };
    }
    for mut barrel in &mut barrels {
        if !barrel.is_lit() && touches(barrel.hitbox()) {
            barrel.light(objects::FUSE, &mut fx);
            stop.0 = stop.0.max(0.04);
        }
    }
    for (entity, c) in &crates {
        if touches(c.hitbox()) {
            c.shatter(entity, &mut level, &mut commands, &mut fx);
            stop.0 = stop.0.max(0.04);
        }
    }
}

pub fn strike(guard: &mut Guard, damage: i32, dir: f32, at: Vec2, fx: &mut MessageWriter<Fx>) -> bool {
    let killed = guard.take_hit(damage, dir);
    fx.write(Fx::Hit(at, dir));
    if killed {
        fx.write(Fx::GuardDown(guard.center(), dir));
    }
    killed
}

fn finish(player: Single<&Player>, level: Res<Level>, time: Res<Time>, mut phase: ResMut<Phase>, mut fx: MessageWriter<Fx>) {
    match &mut *phase {
        Phase::Dead(t) => *t += time.delta_secs(),
        Phase::Playing if player.is_dead() => *phase = Phase::Dead(0.0),
        Phase::Playing if player.grounded && player.pos.distance(level.exit) < TILE => {
            *phase = Phase::Won;
            fx.write(Fx::Won);
        }
        _ => {}
    }
}
