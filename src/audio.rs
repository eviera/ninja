//! Efectos de sonido.

use bevy::{audio::Volume, platform::collections::HashMap, prelude::*};

use crate::{
    game::Fx,
    guard,
    player::{self, Player},
};

const NAMES: [&str; 24] = [
    "jump",
    "double_jump",
    "land",
    "step",
    "slash",
    "hit",
    "throw",
    "clink",
    "recharge",
    "empty",
    "hurt",
    "enemy_alert",
    "enemy_swing",
    "enemy_death",
    "splash",
    "death",
    "win",
    "pause",
    "crate_break",
    "barrel_hit",
    "explosion",
    "gun_cock",
    "gunshot",
    "bullet_cut",
];

#[derive(Resource)]
struct Sounds(HashMap<&'static str, Handle<AudioSource>>);

pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (load, start_ambience)).add_systems(PostUpdate, play);
    }
}

fn load(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(Sounds(NAMES.iter().map(|n| (*n, assets.load(format!("sounds/{n}.wav")))).collect()));
}

/// Zumbido continuo de la planta.
fn start_ambience(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn((
        AudioPlayer::new(assets.load::<AudioSource>("sounds/ambience.wav")),
        PlaybackSettings::LOOP.with_volume(Volume::Linear(0.55)),
    ));
}

fn play(mut fx: MessageReader<Fx>, sounds: Res<Sounds>, player: Query<&Player>, mut commands: Commands, mut count: Local<u32>) {
    let ear = player.iter().next().map_or(Vec2::ZERO, |p| p.pos);
    for event in fx.read() {
        let (name, at) = match *event {
            Fx::Player(e, at, _) => {
                let name = match e {
                    player::Event::Jump => "jump",
                    player::Event::DoubleJump => "double_jump",
                    player::Event::Land => "land",
                    player::Event::Step => "step",
                    player::Event::Slash => "slash",
                    player::Event::Throw => "throw",
                    player::Event::NoShuriken => "empty",
                    player::Event::Recharged => "recharge",
                    player::Event::Hurt => "hurt",
                    player::Event::Splash => "splash",
                    player::Event::Died => "death",
                };
                (name, at)
            }
            Fx::Guard(guard::Event::Alert, at) => ("enemy_alert", at),
            Fx::Guard(guard::Event::Swing, at) => ("enemy_swing", at),
            Fx::Guard(guard::Event::Aim, at) => ("gun_cock", at),
            Fx::Guard(guard::Event::Shoot, at) => ("gunshot", at),
            Fx::BulletCut(at, _) => ("bullet_cut", at),
            Fx::Hit(at, _) => ("hit", at),
            Fx::GuardDown(at, _) => ("enemy_death", at),
            Fx::Clink(at, _) => ("clink", at),
            Fx::CrateBroken(at) => ("crate_break", at),
            Fx::BarrelHit(at) => ("barrel_hit", at),
            Fx::Explosion(at) => ("explosion", at),
            Fx::Won => ("win", ear),
            Fx::Pause => ("pause", ear),
        };
        // Más lejos, más bajo; y una variación mínima de tono para que no suene a disco rayado.
        let volume = (1.0 - ear.distance(at) / 420.0).clamp(0.0, 1.0);
        if volume == 0.0 {
            continue;
        }
        *count = count.wrapping_add(1);
        let speed = if matches!(name, "win" | "death" | "pause") {
            1.0
        } else {
            0.92 + (*count * 37 % 11) as f32 * 0.015
        };
        commands.spawn((
            AudioPlayer::new(sounds.0[name].clone()),
            PlaybackSettings::DESPAWN.with_volume(Volume::Linear(volume)).with_speed(speed),
        ));
    }
}
