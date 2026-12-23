//! Modo de prueba: NINJA_SHOTS=carpeta hace jugar al bot, acelerado, y guarda capturas del lienzo.
//! El bot se cura solo para poder mostrar el nivel entero.

use bevy::{
    input::InputSystems,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};

use crate::{
    bot,
    controls::{self, Controls, MenuInput},
    game::Phase,
    guard::Guard,
    level::Level,
    player::{MAX_HP, Player},
    view::Screen,
};

pub struct ShotsPlugin {
    pub folder: String,
}

#[derive(Resource)]
struct Folder(String);

const EVERY: f32 = 0.75;
const SPEED: f32 = 2.5;

impl Plugin for ShotsPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Folder(self.folder.clone()))
            .add_systems(Startup, |mut time: ResMut<Time<Virtual>>| time.set_relative_speed(SPEED))
            .add_systems(PreUpdate, drive.after(controls::read).after(InputSystems))
            .add_systems(Update, shoot);
    }
}

fn drive(
    player: Option<Single<&mut Player>>,
    guards: Query<&Guard>,
    level: Res<Level>,
    mut controls: ResMut<Controls>,
    mut menu: ResMut<MenuInput>,
    time: Res<Time>,
    mut paused: Local<bool>,
) {
    *menu = MenuInput::default();
    if let Some(mut player) = player {
        if player.hp <= 40.0 {
            player.hp = MAX_HP;
        }
        *controls = bot::play(&player, guards.iter(), &level);
    }
    // Cada tanto se agacha un momento, para ver esa postura con sus dos ataques.
    let beat = time.elapsed_secs() % 3.0;
    // Y a mitad de camino corta hacia arriba.
    if (1.6..1.65).contains(&beat) {
        controls.up = true;
        controls.attack = true;
    }
    // Y mira para abajo un rato, con la cámara.
    if (2.0..2.8).contains(&beat) {
        controls.look = Vec2::NEG_Y;
    }
    if beat < 0.9 {
        controls.down = true;
        controls.x = 0.0;
        controls.jump = false;
        controls.throw |= (0.1..0.15).contains(&beat);
        controls.attack |= (0.45..0.5).contains(&beat);
    }
    // Una pausa de muestra, para ver también ese cartel.
    let t = time.elapsed_secs();
    let want = (4.4..5.4).contains(&t);
    if want != *paused {
        *paused = want;
        menu.pause = true;
    }
}

fn shoot(
    time: Res<Time>,
    folder: Res<Folder>,
    screen: Res<Screen>,
    phase: Res<Phase>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut count: Local<u32>,
    mut ended: Local<f32>,
) {
    if time.elapsed_secs() > *count as f32 * EVERY + 0.5 {
        let path = format!("{}/{:03}.png", folder.0, *count);
        commands.spawn(Screenshot::image(screen.image.clone())).observe(save_to_disk(path));
        *count += 1;
    }
    if matches!(*phase, Phase::Won | Phase::Dead(_)) {
        *ended += time.delta_secs();
    }
    if *ended > 2.5 || time.elapsed_secs() > 50.0 {
        exit.write(AppExit::Success);
    }
}
