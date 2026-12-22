//! Reglas del juego: conecta al Ninja, los guardias y los shurikens en cada paso de simulación.

use bevy::prelude::*;

use crate::{
    controls::{Controls, MenuInput},
    guard::{self, Guard},
    level::{Level, TILE},
    player::{self, Player},
};

/// Pasos de simulación por segundo.
pub const TICK_RATE: f64 = 120.0;
const SHURIKEN_SPEED: f32 = 430.0;
const SHURIKEN_LIFE: f32 = 1.1;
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
                    (step_player, step_guards, step_shurikens, slash_guards, finish)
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
    commands.spawn((Player::new(level.start), Transient));
    for &pos in &level.guards {
        commands.spawn((Guard::new(pos), Transient));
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
    level: Res<Level>,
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
        spawn_actors(commands, level);
        controls.clear_presses();
        *phase = Phase::Playing;
    }
}

/// Va siempre, incluso en pausa: así el dibujo interpolado queda quieto.
fn remember_positions(mut players: Query<&mut Player>, mut guards: Query<&mut Guard>, mut stars: Query<&mut Shuriken>) {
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
            let pos = player.pos + Vec2::new(10.0 * player.facing, 33.0);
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
) {
    let target = (!player.is_dead()).then_some(player.pos);
    let mut events = Vec::new();
    for mut guard in &mut guards {
        guard.step(target, &level, time.delta_secs(), &mut events);
        events.drain(..).for_each(|e| {
            fx.write(Fx::Guard(e, guard.pos));
        });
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
    level: Res<Level>,
    time: Res<Time>,
    mut stars: Query<(Entity, &mut Shuriken)>,
    mut guards: Query<&mut Guard>,
    mut fx: MessageWriter<Fx>,
    mut commands: Commands,
) {
    for (entity, mut star) in &mut stars {
        star.age += time.delta_secs();
        star.pos.x += star.dir * SHURIKEN_SPEED * time.delta_secs();
        let area = Rect::from_center_size(star.pos, Vec2::splat(8.0));
        let hit = guards.iter_mut().find(|g| !g.is_dead() && !g.hitbox().intersect(area).is_empty());
        if let Some(mut guard) = hit {
            strike(&mut guard, SHURIKEN_DAMAGE, star.dir, star.pos, &mut fx);
        } else if level.solid_at(star.pos) {
            fx.write(Fx::Clink(star.pos, star.dir));
        } else if star.age < SHURIKEN_LIFE {
            continue;
        }
        commands.entity(entity).despawn();
    }
}

fn slash_guards(player: Single<&Player>, mut guards: Query<&mut Guard>, mut stop: ResMut<Hitstop>, mut fx: MessageWriter<Fx>) {
    let Some((id, area)) = player.slash_hitbox() else { return };
    for mut guard in &mut guards {
        if guard.is_dead() || guard.last_slash == id || guard.hitbox().intersect(area).is_empty() {
            continue;
        }
        guard.last_slash = id;
        let at = guard.center() + Vec2::new(-6.0 * player.facing, 6.0);
        let killed = strike(&mut guard, KATANA_DAMAGE, player.facing, at, &mut fx);
        stop.0 = if killed { 0.09 } else { 0.055 };
    }
}

fn strike(guard: &mut Guard, damage: i32, dir: f32, at: Vec2, fx: &mut MessageWriter<Fx>) -> bool {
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
