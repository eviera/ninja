//! Interfaz: barra de vida, shurikens y carteles. Se dibuja en el mismo lienzo de pixel art.

use bevy::prelude::*;

use crate::{
    game::{Phase, Transient},
    player::{MAX_HP, Player},
    view::{Art, Drawing, GLYPH, Screen, glyphs, snap, z},
};

const BAR: Vec2 = Vec2::new(100.0, 5.0);
const MARGIN: f32 = 8.0;

/// Pegado a un punto de la pantalla: `anchor` va de -0.5 a 0.5 en cada eje.
#[derive(Component, Clone, Copy)]
struct Pinned {
    anchor: Vec2,
    offset: Vec2,
    size: Vec2,
    depth: f32,
}

#[derive(Component)]
enum Bar {
    /// Vida actual.
    Health,
    /// Rastro claro que baja despacio después de un golpe.
    Lost,
}

#[derive(Component)]
struct Star(u32);
#[derive(Component)]
struct RechargeBar;
#[derive(Component)]
struct Banner;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup)
            .add_systems(Update, (health, stars, banner))
            .add_systems(PostUpdate, pin.after(Drawing).before(TransformSystems::Propagate));
    }
}

const TOP_LEFT: Vec2 = Vec2::new(-0.5, 0.5);

/// `x` e `y` son la distancia de la esquina superior izquierda del elemento a la de la pantalla.
fn corner(x: f32, y: f32, size: Vec2, depth: f32) -> Pinned {
    Pinned {
        anchor: TOP_LEFT,
        offset: Vec2::new(x + size.x / 2.0, -y - size.y / 2.0),
        size,
        depth,
    }
}

fn setup(mut commands: Commands, art: Res<Art>) {
    let frame = Vec2::new(108.0, 12.0);
    commands.spawn((Sprite::from_image(art.hud_frame.clone()), corner(MARGIN, MARGIN, frame, 0.0)));
    let bar = corner(MARGIN + 4.0, MARGIN + 3.0, BAR, 1.0);
    commands.spawn((Sprite::from_color(Color::srgb_u8(176, 150, 112), BAR), bar, Bar::Lost));
    commands.spawn((
        Sprite::from_color(Color::srgb_u8(134, 24, 22), BAR),
        Pinned { depth: 2.0, ..bar },
        Bar::Health,
    ));
    let shine = Vec2::new(BAR.x, 1.0);
    commands.spawn((
        Sprite::from_color(Color::srgba(1.0, 0.8, 0.7, 0.16), shine),
        corner(MARGIN + 4.0, MARGIN + 3.0, shine, 3.0),
    ));
    for i in 0..5 {
        commands.spawn((
            art.icons.sprite(0),
            corner(MARGIN + 1.0 + i as f32 * 14.0, MARGIN + 14.0, Vec2::splat(12.0), 0.0),
            Star(i),
        ));
    }
    commands.spawn((
        Sprite::from_color(Color::srgb_u8(142, 156, 159), Vec2::new(11.0, 1.0)),
        corner(0.0, MARGIN + 27.0, Vec2::new(11.0, 1.0), 1.0),
        RechargeBar,
        Visibility::Hidden,
    ));
}

fn health(time: Res<Time>, player: Single<&Player>, mut bars: Query<(&Bar, &mut Sprite, &mut Pinned)>, mut shown: Local<f32>) {
    let hp = player.hp / MAX_HP;
    *shown = if hp >= *shown {
        hp
    } else {
        (*shown - 0.35 * time.delta_secs()).max(hp)
    };
    for (bar, mut sprite, mut pinned) in &mut bars {
        let width = (BAR.x * if matches!(bar, Bar::Health) { hp } else { *shown }).round();
        sprite.custom_size = Some(Vec2::new(width, BAR.y));
        pinned.size.x = width;
        pinned.offset.x = MARGIN + 4.0 + width / 2.0;
    }
}

fn stars(
    player: Single<&Player>,
    mut icons: Query<(&Star, &mut Sprite)>,
    mut bar: Single<(&mut Sprite, &mut Pinned, &mut Visibility), (With<RechargeBar>, Without<Star>)>,
) {
    for (star, mut sprite) in &mut icons {
        if let Some(atlas) = &mut sprite.texture_atlas {
            atlas.index = (star.0 >= player.shurikens) as usize;
        }
    }
    // Barrita de recarga debajo del próximo shuriken que vuelve.
    let width = (11.0 * player.recharge).ceil();
    *bar.2 = if player.shurikens < player.max_shurikens && width > 0.0 {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    bar.0.custom_size = Some(Vec2::new(width, 1.0));
    bar.1.size.x = width;
    bar.1.offset.x = MARGIN + 1.0 + player.shurikens as f32 * 14.0 + width / 2.0;
}

fn banner(phase: Res<Phase>, art: Res<Art>, mut commands: Commands, old: Query<Entity, With<Banner>>, mut shown: Local<Option<u8>>) {
    let (key, title, lines): (u8, &str, &[&str]) = match *phase {
        Phase::Playing => (0, "", &[]),
        Phase::Paused => (1, "PAUSA", &["START / ESC: SEGUIR", "VIEW / Q: SALIR DEL JUEGO"]),
        Phase::Dead(t) if t > 1.0 => (2, "CAÍSTE", &["A / ENTER: INTENTAR DE NUEVO"]),
        Phase::Dead(_) => (0, "", &[]),
        Phase::Won => (3, "¡NIVEL COMPLETADO!", &["A / ENTER: JUGAR DE NUEVO", "VIEW / Q: SALIR DEL JUEGO"]),
    };
    if *shown == Some(key) {
        return;
    }
    *shown = Some(key);
    old.iter().for_each(|e| commands.entity(e).despawn());
    if key == 0 {
        return;
    }
    let shade = Vec2::new(2000.0, 104.0);
    commands.spawn((
        Sprite::from_color(Color::srgba(0.012, 0.016, 0.016, 0.86), shade),
        Pinned {
            anchor: Vec2::ZERO,
            offset: Vec2::ZERO,
            size: shade,
            depth: 5.0,
        },
        Banner,
        Transient,
    ));
    for (offset, mut sprite) in glyphs(&art, title) {
        let size = GLYPH * 2.0;
        sprite.custom_size = Some(size);
        sprite.color = if key == 2 {
            Color::srgb_u8(150, 28, 24)
        } else {
            Color::srgb_u8(200, 206, 198)
        };
        let pinned = Pinned {
            anchor: Vec2::ZERO,
            offset: Vec2::new(offset * 2.0, 24.0),
            size,
            depth: 6.0,
        };
        commands.spawn((sprite, pinned, Banner, Transient));
    }
    for (i, line) in lines.iter().enumerate() {
        for (offset, mut sprite) in glyphs(&art, line) {
            sprite.color = Color::srgb_u8(142, 156, 159);
            let pinned = Pinned {
                anchor: Vec2::ZERO,
                offset: Vec2::new(offset, -8.0 - 16.0 * i as f32),
                size: GLYPH,
                depth: 6.0,
            };
            commands.spawn((sprite, pinned, Banner, Transient));
        }
    }
}

fn pin(
    mut commands: Commands,
    screen: Res<Screen>,
    camera: Query<&Transform, (With<Camera2d>, Without<Pinned>)>,
    mut fresh: Query<(Entity, &Pinned), Without<Transform>>,
    mut items: Query<(&Pinned, &mut Transform)>,
) {
    // La cámara del juego es la única que se mueve; la de pantalla queda en el origen.
    let cam = camera
        .iter()
        .map(|t| t.translation.truncate())
        .find(|t| *t != Vec2::ZERO)
        .unwrap_or_default();
    let place = |p: &Pinned| snap(cam + p.anchor * screen.size + p.offset, p.size).extend(z::HUD + p.depth);
    for (entity, pinned) in &mut fresh {
        commands.entity(entity).insert(Transform::from_translation(place(pinned)));
    }
    for (pinned, mut transform) in &mut items {
        transform.translation = place(pinned);
    }
}
