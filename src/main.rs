mod audio;
mod bot;
mod clips;
mod controls;
mod dev;
mod game;
mod guard;
mod hud;
mod level;
mod objects;
mod player;
mod view;

#[cfg(test)]
mod tests;

use bevy::{
    input::InputSystems,
    prelude::*,
    window::{CursorOptions, MonitorSelection, WindowMode, WindowResolution},
};

fn main() {
    let shots = std::env::var("NINJA_SHOTS").ok();
    let windowed = std::env::var_os("NINJA_WINDOW").is_some();
    let window = Window {
        title: "Ninja".into(),
        // Trabajamos en píxeles físicos: el escalado del pixel art lo hacemos nosotros.
        resolution: WindowResolution::new(1920, 1080).with_scale_factor_override(1.0),
        mode: if windowed {
            WindowMode::Windowed
        } else {
            WindowMode::BorderlessFullscreen(MonitorSelection::Primary)
        },
        ..default()
    };
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(ImagePlugin::default_nearest()).set(WindowPlugin {
        primary_window: Some(window),
        primary_cursor_options: Some(CursorOptions {
            visible: windowed,
            ..default()
        }),
        ..default()
    }))
    .init_resource::<controls::Controls>()
    .init_resource::<controls::MenuInput>()
    .add_systems(PreUpdate, (controls::read, controls::log_gamepad).chain().after(InputSystems))
    .add_plugins((game::GamePlugin, view::ViewPlugin, hud::HudPlugin, audio::SoundPlugin));
    if let Some(folder) = shots {
        app.add_plugins(dev::ShotsPlugin { folder });
    }
    app.run();
}
