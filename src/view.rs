//! Dibujo: todo se pinta en un lienzo de baja resolución que después se agranda por un factor entero.

use bevy::{
    camera::{RenderTarget, visibility::RenderLayers},
    prelude::*,
    render::render_resource::TextureFormat,
};

use crate::{
    clips::{self, FRAME_H, FRAME_W},
    controls::Controls,
    game::{Bullet, Fx, Phase, Shuriken, Transient},
    guard::{Guard, Kind},
    level::{Cell, Level, Prop, TILE},
    objects::{self, Barrel, Crate, Explosion, Goo},
    player::{self, Player},
};

/// Alto de referencia del lienzo: el Ninja mide 54 px, o sea 1/5.
const CANVAS_HEIGHT: f32 = 270.0;
/// Cuánto se corre la cámara con el stick derecho. Hacia abajo es donde más hace falta.
const PEEK_X: f32 = 130.0;
const PEEK_UP: f32 = 76.0;
const PEEK_DOWN: f32 = 130.0;
const SCREEN_LAYER: RenderLayers = RenderLayers::layer(1);

pub mod z {
    pub const SKY: f32 = 0.0;
    pub const SKYLINE: f32 = 1.0;
    pub const RAIN: f32 = 1.5;
    pub const WALL: f32 = 2.0;
    pub const PROPS: f32 = 4.0;
    pub const BARRELS: f32 = 5.0;
    /// Detrás de los personajes, para que la niebla no los tape.
    pub const FOG: f32 = 8.0;
    pub const TOXIC: f32 = 9.0;
    pub const TILES: f32 = 10.0;
    pub const GUARDS: f32 = 20.0;
    pub const TRAIL: f32 = 29.0;
    pub const PLAYER: f32 = 30.0;
    pub const LIGHT: f32 = 32.0;
    pub const SPARKS: f32 = 35.0;
    pub const VIGNETTE: f32 = 50.0;
    pub const HUD: f32 = 60.0;
}

/// Lienzo actual: tamaño en píxeles de arte y factor de escala a la pantalla.
#[derive(Resource)]
pub struct Screen {
    pub size: Vec2,
    pub image: Handle<Image>,
    window: UVec2,
}

#[derive(Resource)]
pub struct Art {
    ninja: Sheet,
    guard: Sheet,
    hazmat: Sheet,
    tiles: Sheet,
    fan: Sheet,
    shuriken: Sheet,
    goo: Sheet,
    explosion: Sheet,
    bullet: Handle<Image>,
    barrel: Handle<Image>,
    crate_box: Handle<Image>,
    pub icons: Sheet,
    pub font: Sheet,
    pub hud_frame: Handle<Image>,
}

#[derive(Clone)]
pub struct Sheet {
    image: Handle<Image>,
    layout: Handle<TextureAtlasLayout>,
}

impl Sheet {
    pub fn sprite(&self, index: usize) -> Sprite {
        Sprite::from_atlas_image(
            self.image.clone(),
            TextureAtlas {
                layout: self.layout.clone(),
                index,
            },
        )
    }
}

#[derive(Component)]
struct GameCamera;
#[derive(Component)]
struct CanvasSprite;

/// Capa de fondo: qué fracción del movimiento de la cámara acompaña, y qué copia horizontal es.
#[derive(Component)]
struct Parallax {
    factor: f32,
    copy: f32,
}

#[derive(Component)]
struct FrameLoop {
    first: usize,
    len: usize,
    fps: f32,
}

/// Seguimiento de cámara: adelanto horizontal, altura y temblor.
#[derive(Resource, Default)]
pub struct Follow {
    look: f32,
    y: f32,
    /// Paneo con el stick derecho, suavizado.
    peek: Vec2,
    shake: f32,
    ready: bool,
}

#[derive(Component)]
struct Particle {
    vel: Vec2,
    gravity: f32,
    age: f32,
    life: f32,
    pos: Vec2,
}

/// Copia fantasma del Ninja durante la voltereta.
#[derive(Component)]
struct Ghost(f32);

#[derive(Component)]
struct Rain {
    copy: f32,
    row: f32,
}
#[derive(Component)]
struct Fog(f32);
#[derive(Component)]
struct Vignette;
/// Lámpara con mal contacto; el valor desfasa cada una.
#[derive(Component)]
struct Flicker(f32);

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(Color::BLACK))
            .init_resource::<Follow>()
            .add_systems(PreStartup, load)
            .add_systems(Startup, (setup_cameras, build_level))
            .add_systems(Update, (fit_canvas, dress_actors, dress_objects, flicker))
            .add_systems(
                PostUpdate,
                (
                    draw_player,
                    draw_guards,
                    draw_shurikens,
                    draw_objects,
                    follow_player,
                    parallax,
                    weather,
                    effects,
                    particles,
                    loops,
                    ghosts,
                )
                    .chain()
                    .in_set(Drawing)
                    .before(TransformSystems::Propagate),
            );
    }
}

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Drawing;

/// Alinea un sprite a la grilla de píxeles según su tamaño, sea par o impar.
pub fn snap(center: Vec2, size: Vec2) -> Vec2 {
    (center - size / 2.0).round() + size / 2.0
}

fn load(mut commands: Commands, assets: Res<AssetServer>, mut layouts: ResMut<Assets<TextureAtlasLayout>>) {
    let mut sheet = |name: &str, w: u32, h: u32, cols: u32, rows: u32| Sheet {
        image: assets.load(format!("sprites/{name}.png")),
        layout: layouts.add(TextureAtlasLayout::from_grid(UVec2::new(w, h), cols, rows, None, None)),
    };
    commands.insert_resource(Art {
        ninja: sheet("ninja", FRAME_W, FRAME_H, clips::COLS, clips::ninja::ROWS),
        guard: sheet("guard", FRAME_W, FRAME_H, clips::COLS, clips::guard::ROWS),
        hazmat: sheet("hazmat", FRAME_W, FRAME_H, clips::COLS, clips::hazmat::ROWS),
        tiles: sheet("tiles", 16, 16, 16, 17),
        fan: sheet("fan", 64, 64, 4, 1),
        shuriken: sheet("shuriken", 12, 12, 4, 1),
        goo: sheet("goo", 16, 8, 4, 1),
        explosion: sheet("explosion", 112, 112, 8, 1),
        bullet: assets.load("sprites/bullet.png"),
        barrel: assets.load("sprites/barrel.png"),
        crate_box: assets.load("sprites/crate.png"),
        icons: sheet("hud_shuriken", 12, 12, 2, 1),
        font: sheet("font", 7, 12, 16, 4),
        hud_frame: assets.load("sprites/hud_frame.png"),
    });
}

fn canvas_image(size: Vec2) -> Image {
    Image::new_target_texture(size.x as u32, size.y as u32, TextureFormat::Bgra8UnormSrgb, None)
}

fn setup_cameras(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let size = Vec2::new(480.0, CANVAS_HEIGHT);
    let image = images.add(canvas_image(size));
    commands.spawn((
        Camera2d,
        Camera { order: -1, ..default() },
        RenderTarget::Image(image.clone().into()),
        Msaa::Off,
        GameCamera,
    ));
    commands.spawn((Sprite::from_image(image.clone()), CanvasSprite, SCREEN_LAYER));
    commands.spawn((Camera2d, Msaa::Off, SCREEN_LAYER));
    commands.insert_resource(Screen {
        size,
        image,
        window: UVec2::ZERO,
    });
}

/// Elige el factor entero que deja el lienzo más cerca de 270 px de alto y cubre toda la pantalla.
pub fn canvas_for(window: UVec2) -> (Vec2, f32) {
    let scale = (window.y as f32 / CANVAS_HEIGHT).round().max(1.0);
    let even = |v: u32| (v as f32 / scale / 2.0).ceil() * 2.0;
    (Vec2::new(even(window.x), even(window.y)), scale)
}

fn fit_canvas(
    window: Single<&Window>,
    mut screen: ResMut<Screen>,
    mut images: ResMut<Assets<Image>>,
    mut target: Single<&mut RenderTarget, With<GameCamera>>,
    mut canvas: Single<(&mut Sprite, &mut Transform), With<CanvasSprite>>,
) {
    let now = window.physical_size();
    if now == screen.window || now.x == 0 || now.y == 0 {
        return;
    }
    let (size, scale) = canvas_for(now);
    info!("Pantalla {}x{}: lienzo {}x{} a {}x", now.x, now.y, size.x, size.y, scale);
    let image = images.add(canvas_image(size));
    **target = RenderTarget::Image(image.clone().into());
    canvas.0.image = image.clone();
    canvas.1.scale = Vec3::new(scale, scale, 1.0);
    *screen = Screen { size, image, window: now };
}

// --- Escenario ----------------------------------------------------------------

/// Posición de los tiles especiales en la hoja, después de las 16 variantes de bloque.
const CATWALK: usize = 256;
const TOXIC: usize = 260;

fn build_level(mut commands: Commands, level: Res<Level>, assets: Res<AssetServer>, art: Res<Art>) {
    let image = |name: &str| Sprite::from_image(assets.load(format!("sprites/{name}.png")));
    for (name, factor, depth) in [("sky", 0.06, z::SKY), ("skyline", 0.3, z::SKYLINE)] {
        for copy in [-1.0, 0.0, 1.0] {
            commands.spawn((image(name), Transform::from_xyz(0.0, 0.0, depth), Parallax { factor, copy }));
        }
    }

    for y in 0..level.height {
        for x in 0..level.width {
            let at = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) * TILE;
            let cell = level.cell(x, y);
            let same = |dx: i32, dy: i32| level.cell(x + dx, y + dy) == cell;
            let index = match cell {
                // Las cajas son objetos aparte, porque se rompen.
                Cell::Empty | Cell::Crate => continue,
                Cell::Metal => {
                    // Los bordes del mapa no llevan canto, así parece que sigue.
                    let open = |dx: i32, dy: i32| {
                        let (nx, ny) = (x + dx, y + dy);
                        (nx >= 0 && nx < level.width && ny >= 0 && ny < level.height) && !matches!(level.cell(nx, ny), Cell::Metal)
                    };
                    let mask = open(0, 1) as usize | (open(1, 0) as usize) << 1 | (open(0, -1) as usize) << 2 | (open(-1, 0) as usize) << 3;
                    // La textura es de 4x4 tiles; las filas del mundo van al revés que las de la imagen.
                    let variant = (3 - y.rem_euclid(4)) * 4 + x.rem_euclid(4);
                    variant as usize * 16 + mask
                }
                Cell::Catwalk => CATWALK + !same(-1, 0) as usize + 2 * !same(1, 0) as usize,
                Cell::Toxic if same(0, 1) => TOXIC + 4,
                Cell::Toxic => TOXIC,
            };
            let depth = if cell == Cell::Toxic { z::TOXIC } else { z::TILES };
            let mut tile = commands.spawn((art.tiles.sprite(index), Transform::from_translation(at.extend(depth))));
            if index == TOXIC {
                tile.insert(FrameLoop {
                    first: TOXIC,
                    len: 4,
                    fps: 3.5,
                });
            }
        }
    }

    // Pared del fondo, desde la fachada hasta el final.
    let (x0, size) = (level.interior as f32 * TILE + TILE, level.size());
    for row in 0..(size.y / 128.0).ceil() as i32 {
        for col in 0..((size.x - x0) / 128.0).ceil() as i32 {
            let kind = match (row, (col * 5 + row * 3) % 7) {
                (1 | 2, 0 | 3 | 5) => "wall_window",
                (_, 1 | 4) => "wall_pipes",
                (_, 2) => "wall_panel",
                _ => "wall_plain",
            };
            let at = Vec2::new(x0 + 64.0 + col as f32 * 128.0, 96.0 + row as f32 * 128.0);
            commands.spawn((image(kind), Transform::from_translation(at.extend(z::WALL))));
            if col % 2 == 1 {
                commands.spawn((image("column"), Transform::from_xyz(at.x - 64.0, at.y, z::WALL + 0.5)));
            }
        }
    }

    for &(prop, feet) in &level.props {
        match prop {
            Prop::Fan => {
                commands.spawn((
                    art.fan.sprite(0),
                    Transform::from_xyz(feet.x, feet.y, z::WALL + 0.7),
                    FrameLoop {
                        first: 0,
                        len: 4,
                        fps: 9.0,
                    },
                ));
            }
            Prop::Lamp => {
                let top = feet.y + TILE;
                commands.spawn((image("lamp"), Transform::from_xyz(feet.x, top - 72.0, z::LIGHT), Flicker(feet.x)));
                let ceiling = (0..40)
                    .map(|i| top + i as f32 * TILE)
                    .find(|y| level.solid_at(Vec2::new(feet.x, y + 1.0)));
                if let Some(ceiling) = ceiling.filter(|c| *c > top) {
                    commands.spawn((
                        Sprite::from_color(Color::srgb_u8(7, 8, 15), Vec2::new(2.0, ceiling - top)),
                        Transform::from_xyz(feet.x, (ceiling + top) / 2.0, z::PROPS),
                    ));
                }
            }
            Prop::Sign(n) => {
                let lines: &[&str] = match n {
                    1 => &["SALTAR: A / ESPACIO"],
                    2 => &["OTRA VEZ EN EL AIRE:", "DOBLE SALTO"],
                    3 => &["KATANA: X / J"],
                    4 => &["SHURIKEN: B / K"],
                    5 => &["AGACHARSE: ABAJO"],
                    6 => &["CORTE HACIA ARRIBA:", "ARRIBA + KATANA"],
                    7 => &["BAJAR DE LA PASARELA:", "ABAJO + SALTAR"],
                    _ => &["MIRAR ALREDEDOR:", "STICK DERECHO / SHIFT"],
                };
                for (i, line) in lines.iter().enumerate() {
                    for (offset, mut glyph) in glyphs(&art, line) {
                        glyph.color = Color::srgba(0.62, 0.66, 0.62, 0.8);
                        let at = feet + Vec2::new(offset, -(i as f32) * 13.0);
                        commands.spawn((glyph, Transform::from_translation(snap(at, GLYPH).extend(z::PROPS + 1.0))));
                    }
                }
            }
        }
    }
    for copy in [-1.0, 0.0, 1.0] {
        for row in [0.0, 1.0] {
            commands.spawn((image("rain"), Transform::from_xyz(0.0, 0.0, z::RAIN), Rain { copy, row }));
        }
        commands.spawn((image("fog"), Transform::from_xyz(0.0, 0.0, z::FOG), Fog(copy)));
    }
    commands.spawn((image("vignette"), Transform::from_xyz(0.0, 0.0, z::VIGNETTE), Vignette));
    commands.spawn((image("exit"), Transform::from_xyz(level.exit.x, level.exit.y + 40.0, z::PROPS)));
}

pub const GLYPH: Vec2 = Vec2::new(7.0, 12.0);
const ADVANCE: f32 = 6.0;

/// Letras de un texto centrado, cada una con su desplazamiento horizontal.
pub fn glyphs(art: &Art, text: &str) -> Vec<(f32, Sprite)> {
    let n = text.chars().count() as f32;
    text.chars()
        .enumerate()
        .filter(|(_, ch)| *ch != ' ')
        .map(|(i, ch)| {
            let index = clips::FONT_CHARS
                .chars()
                .position(|c| c == ch)
                .unwrap_or_else(|| panic!("falta la letra {ch:?}"));
            ((i as f32 - (n - 1.0) / 2.0) * ADVANCE, art.font.sprite(index))
        })
        .collect()
}

// --- Actores ------------------------------------------------------------------

fn dress_actors(
    mut commands: Commands,
    art: Res<Art>,
    players: Query<Entity, Added<Player>>,
    guards: Query<(Entity, &Guard), Added<Guard>>,
    bullets: Query<(Entity, &Bullet), Added<Bullet>>,
    stars: Query<(Entity, &Shuriken), Added<Shuriken>>,
    mut follow: ResMut<Follow>,
) {
    for e in &players {
        commands.entity(e).insert((art.ninja.sprite(0), Transform::default()));
        follow.ready = false;
    }
    for (e, guard) in &guards {
        let sheet = if guard.kind == Kind::Guard { &art.guard } else { &art.hazmat };
        commands.entity(e).insert((sheet.sprite(0), Transform::default()));
    }
    for (e, bullet) in &bullets {
        let mut sprite = Sprite::from_image(art.bullet.clone());
        sprite.flip_x = bullet.dir < 0.0;
        commands
            .entity(e)
            .insert((sprite, Transform::from_translation(bullet.pos.extend(z::SPARKS))));
    }
    for (e, star) in &stars {
        commands
            .entity(e)
            .insert((art.shuriken.sprite(0), Transform::from_translation(star.pos.extend(z::SPARKS))));
    }
}

fn dress_objects(
    mut commands: Commands,
    art: Res<Art>,
    crates: Query<Entity, Added<Crate>>,
    barrels: Query<(Entity, &Barrel), Added<Barrel>>,
    goo: Query<Entity, Added<Goo>>,
    blasts: Query<(Entity, &Explosion), Added<Explosion>>,
) {
    for e in &crates {
        commands
            .entity(e)
            .insert((Sprite::from_image(art.crate_box.clone()), Transform::default()));
    }
    for (e, barrel) in &barrels {
        let at = (barrel.pos + Vec2::Y * 13.0).extend(z::BARRELS);
        commands
            .entity(e)
            .insert((Sprite::from_image(art.barrel.clone()), Transform::from_translation(at)));
    }
    for e in &goo {
        commands.entity(e).insert((art.goo.sprite(0), Transform::default()));
    }
    for (e, blast) in &blasts {
        let at = snap(blast.pos, Vec2::splat(112.0)).extend(z::SPARKS + 1.0);
        commands
            .entity(e)
            .insert((art.explosion.sprite(0), Transform::from_translation(at)));
    }
}

fn draw_objects(
    time: Res<Time<Fixed>>,
    mut crates: Query<(&Crate, &mut Transform), (Without<Goo>, Without<Barrel>)>,
    mut barrels: Query<(&Barrel, &mut Sprite, &mut Transform), Without<Goo>>,
    mut goo: Query<(&Goo, &mut Sprite, &mut Transform), Without<Barrel>>,
    mut blasts: Query<(&Explosion, &mut Sprite), (Without<Goo>, Without<Barrel>)>,
) {
    let alpha = time.overstep_fraction();
    for (c, mut transform) in &mut crates {
        transform.translation = (c.prev.lerp(c.pos, alpha) + Vec2::Y * 16.0).round().extend(z::TILES);
    }
    for (b, mut sprite, mut transform) in &mut barrels {
        // Encendido, titila y tiembla para avisar que va a explotar.
        let on = b.fuse.is_some_and(|t| (t * 30.0) as i32 % 2 == 0);
        sprite.color = if on { Color::srgb(3.0, 6.0, 3.0) } else { Color::WHITE };
        transform.translation.x = b.pos.x.round() + if on { 1.0 } else { 0.0 };
    }
    for (g, mut sprite, mut transform) in &mut goo {
        let at = g.prev.lerp(g.pos, alpha);
        transform.translation = (at.round() + Vec2::Y * 4.0).extend(z::SPARKS - 1.0);
        let drying = g.age > objects::PUDDLE_LIFE * 0.75;
        set_frame(
            &mut sprite,
            if g.landed {
                2 + drying as usize
            } else {
                (g.age * 10.0) as usize % 2
            },
        );
    }
    for (blast, mut sprite) in &mut blasts {
        set_frame(&mut sprite, blast.frame());
    }
}

/// Centro del cuadro de un personaje a partir de sus pies.
fn frame_center(feet: Vec2) -> Vec2 {
    feet.round() + Vec2::Y * (clips::GROUND as f32 - FRAME_H as f32 / 2.0)
}

fn set_frame(sprite: &mut Sprite, index: usize) {
    if let Some(atlas) = &mut sprite.texture_atlas {
        atlas.index = index;
    }
}

fn draw_player(
    time: Res<Time<Fixed>>,
    real: Res<Time>,
    player: Single<(&Player, &mut Sprite, &mut Transform)>,
    mut commands: Commands,
    mut since: Local<f32>,
) {
    let (p, mut sprite, mut transform) = player.into_inner();
    let feet = p.prev.lerp(p.pos, time.overstep_fraction());
    transform.translation = frame_center(feet).extend(z::PLAYER);
    set_frame(&mut sprite, p.frame());
    sprite.flip_x = p.facing < 0.0;
    let blink = p.invulnerable > 0.0 && !p.is_dead() && (p.invulnerable * 16.0) as i32 % 2 == 0;
    sprite.color = Color::WHITE.with_alpha(if blink { 0.6 } else { 1.0 });

    *since += real.delta_secs();
    if p.flip > 0.0 && *since > 0.035 {
        *since = 0.0;
        let mut copy = sprite.clone();
        // El traje es negro: hay que multiplicar mucho para que se note el rastro.
        copy.color = Color::srgba(3.0, 3.6, 3.8, 0.35);
        commands.spawn((
            copy,
            Transform::from_translation(transform.translation.with_z(z::TRAIL)),
            Ghost(0.0),
            Transient,
        ));
    }
}

fn draw_guards(time: Res<Time<Fixed>>, mut guards: Query<(&Guard, &mut Sprite, &mut Transform)>) {
    for (g, mut sprite, mut transform) in &mut guards {
        let feet = g.prev.lerp(g.pos, time.overstep_fraction());
        transform.translation = frame_center(feet).extend(z::GUARDS);
        set_frame(&mut sprite, g.frame());
        sprite.flip_x = g.facing < 0.0;
        sprite.color = if g.flash > 0.0 { Color::srgb(5.0, 4.4, 4.0) } else { Color::WHITE };
    }
}

fn draw_shurikens(
    time: Res<Time<Fixed>>,
    mut stars: Query<(&Shuriken, &mut Sprite, &mut Transform)>,
    mut bullets: Query<(&Bullet, &mut Transform), Without<Shuriken>>,
) {
    for (b, mut transform) in &mut bullets {
        let at = b.prev.lerp(b.pos, time.overstep_fraction());
        transform.translation = snap(at, Vec2::new(14.0, 5.0)).extend(z::SPARKS);
    }
    for (s, mut sprite, mut transform) in &mut stars {
        let at = s.prev.lerp(s.pos, time.overstep_fraction());
        transform.translation = snap(at, Vec2::splat(12.0)).extend(z::SPARKS);
        set_frame(&mut sprite, (s.age * 40.0) as usize % 4);
    }
}

// --- Cámara -------------------------------------------------------------------

/// Corre la cámara para mirar alrededor, sin que el Ninja salga nunca de la pantalla.
pub fn peek(camera: Vec2, look: Vec2, feet: Vec2, half: Vec2) -> Vec2 {
    let reach = Vec2::new(PEEK_X, if look.y < 0.0 { PEEK_DOWN } else { PEEK_UP });
    let min = Vec2::new(feet.x + 24.0 - half.x, feet.y + 62.0 - half.y);
    let max = Vec2::new(feet.x - 24.0 + half.x, feet.y - 8.0 + half.y);
    (camera + look * reach).clamp(min, max)
}

fn follow_player(
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    level: Res<Level>,
    screen: Res<Screen>,
    player: Single<&Player>,
    controls: Res<Controls>,
    mut follow: ResMut<Follow>,
    mut camera: Single<&mut Transform, With<GameCamera>>,
) {
    let dt = time.delta_secs();
    let feet = player.prev.lerp(player.pos, fixed.overstep_fraction());
    // Se adelanta hacia donde mira, para ver lo que viene.
    let want = 40.0 * player.facing;
    let step = 130.0 * dt;
    follow.look += (want - follow.look).clamp(-step, step);
    // En vertical no sigue cada salto: solo se acomoda al pisar o si el Ninja se va de la zona cómoda.
    let base = feet.y + 58.0;
    if !follow.ready {
        (follow.y, follow.look, follow.ready) = (base, want, true);
    }
    if player.grounded {
        follow.y += (base - follow.y) * (1.0 - (-7.0 * dt).exp());
    }
    follow.y = follow.y.clamp(base - 64.0, base + 40.0);

    let half = screen.size / 2.0;
    let limit = level.size() - half;
    let limit = limit.max(half);
    let settled = Vec2::new(feet.x.round() + follow.look, follow.y).clamp(half, limit);
    let ease = 1.0 - (-9.0 * dt).exp();
    let peeked = follow.peek + (controls.look - follow.peek) * ease;
    follow.peek = if peeked.length() < 0.002 { Vec2::ZERO } else { peeked };
    let target = if follow.peek == Vec2::ZERO {
        settled
    } else {
        peek(settled, follow.peek, feet, half).clamp(half, limit)
    };
    follow.shake = (follow.shake - 22.0 * dt).max(0.0);
    let t = time.elapsed_secs();
    let shake = Vec2::new((t * 91.0).sin(), (t * 113.0).cos()) * follow.shake;
    let at = (target + shake).round();
    camera.translation = at.extend(camera.translation.z);
}

fn parallax(
    level: Res<Level>,
    screen: Res<Screen>,
    camera: Single<&Transform, (With<GameCamera>, Without<Parallax>)>,
    mut layers: Query<(&Parallax, &mut Transform)>,
) {
    const SIZE: Vec2 = Vec2::new(512.0, 320.0);
    let cam = camera.translation.truncate();
    let slack = ((SIZE.y - screen.size.y) / 2.0).max(0.0);
    for (layer, mut transform) in &mut layers {
        let x = -(cam.x * layer.factor).rem_euclid(SIZE.x) + SIZE.x / 2.0 + layer.copy * SIZE.x;
        let y = ((level.size().y * 0.35 - cam.y) * layer.factor * 0.5).clamp(-slack, slack);
        transform.translation = (cam + Vec2::new(x, y)).round().extend(transform.translation.z);
    }
}

fn loops(time: Res<Time>, phase: Res<Phase>, mut sprites: Query<(&FrameLoop, &mut Sprite)>) {
    if *phase == Phase::Paused {
        return;
    }
    for (anim, mut sprite) in &mut sprites {
        set_frame(&mut sprite, anim.first + (time.elapsed_secs() * anim.fps) as usize % anim.len);
    }
}

// --- Efectos ------------------------------------------------------------------

/// Generador pseudoaleatorio mínimo: alcanza para esparcir partículas.
struct Dice(u32);

impl Dice {
    fn roll(&mut self, lo: f32, hi: f32) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        lo + (hi - lo) * (self.0 % 10_000) as f32 / 10_000.0
    }
}

fn effects(mut fx: MessageReader<Fx>, mut commands: Commands, mut follow: ResMut<Follow>, mut seed: Local<u32>) {
    *seed = seed.wrapping_add(0x9E37_79B9) | 1;
    let mut dice = Dice(*seed);
    let mut burst = |at: Vec2, n: usize, dir: Vec2, spread: f32, life: f32, gravity: f32, size: f32, colors: &[(u8, u8, u8)]| {
        for i in 0..n {
            let (r, g, b) = colors[i % colors.len()];
            let vel = dir + Vec2::new(dice.roll(-spread, spread), dice.roll(-spread, spread));
            commands.spawn((
                Sprite::from_color(Color::srgb_u8(r, g, b), Vec2::splat(size)),
                Transform::from_translation(at.extend(z::SPARKS)),
                Particle {
                    vel,
                    gravity,
                    age: 0.0,
                    life: life * dice.roll(0.6, 1.2),
                    pos: at,
                },
                Transient,
            ));
        }
    };
    const DUST: [(u8, u8, u8); 3] = [(84, 92, 90), (58, 64, 63), (112, 120, 116)];
    const SPARK: [(u8, u8, u8); 3] = [(255, 244, 214), (224, 158, 74), (150, 78, 30)];
    const BLOOD: [(u8, u8, u8); 4] = [(112, 16, 14), (76, 10, 10), (142, 26, 20), (54, 8, 8)];
    let up = |v: f32| Vec2::Y * v;
    for event in fx.read() {
        match *event {
            Fx::Player(player::Event::Jump, at, _) => burst(at, 6, up(22.0), 34.0, 0.3, 60.0, 2.0, &DUST),
            Fx::Player(player::Event::Land, at, _) => burst(at + up(1.0), 9, up(18.0), 58.0, 0.32, 60.0, 2.0, &DUST),
            Fx::Player(player::Event::DoubleJump, at, _) => {
                burst(
                    at + up(6.0),
                    12,
                    up(-50.0),
                    62.0,
                    0.32,
                    0.0,
                    2.0,
                    &[(150, 172, 178), (92, 108, 112), (200, 212, 212)],
                );
            }
            Fx::Player(player::Event::Step, at, facing) => {
                burst(at + up(1.0), 2, Vec2::new(-30.0 * facing, 16.0), 14.0, 0.22, 40.0, 2.0, &DUST)
            }
            Fx::Player(player::Event::Hurt | player::Event::Died, at, _) => {
                follow.shake = 4.5;
                burst(at + up(28.0), 12, up(40.0), 110.0, 0.4, 420.0, 2.0, &BLOOD);
            }
            Fx::Player(player::Event::Splash, at, _) => {
                burst(
                    at + up(8.0),
                    26,
                    up(150.0),
                    90.0,
                    0.6,
                    520.0,
                    3.0,
                    &[(123, 156, 52), (81, 116, 35), (180, 204, 98)],
                );
            }
            Fx::Hit(at, dir) => {
                follow.shake = follow.shake.max(2.2);
                burst(at, 12, Vec2::new(105.0 * dir, 45.0), 95.0, 0.42, 420.0, 2.0, &BLOOD);
                burst(at, 4, Vec2::new(90.0 * dir, 30.0), 120.0, 0.18, 200.0, 1.0, &SPARK);
            }
            Fx::GuardDown(at, dir) => {
                follow.shake = 4.0;
                burst(at, 22, Vec2::new(80.0 * dir, 80.0), 150.0, 0.5, 420.0, 3.0, &BLOOD);
            }
            Fx::Clink(at, dir) => burst(at, 7, Vec2::new(-90.0 * dir, 30.0), 70.0, 0.25, 260.0, 1.0, &SPARK),
            Fx::BulletCut(at, dir) => {
                follow.shake = follow.shake.max(1.5);
                burst(at, 14, Vec2::new(-60.0 * dir, 30.0), 130.0, 0.26, 260.0, 1.0, &SPARK);
            }
            Fx::CrateBroken(at) => {
                follow.shake = follow.shake.max(2.0);
                burst(
                    at,
                    20,
                    up(70.0),
                    130.0,
                    0.55,
                    520.0,
                    4.0,
                    &[(83, 66, 45), (47, 36, 24), (108, 88, 62), (33, 25, 17)],
                );
            }
            Fx::BarrelHit(at) => burst(at, 8, up(40.0), 90.0, 0.3, 300.0, 2.0, &SPARK),
            Fx::Explosion(at) => {
                follow.shake = 6.0;
                burst(
                    at,
                    14,
                    up(90.0),
                    190.0,
                    0.6,
                    480.0,
                    3.0,
                    &[(102, 82, 36), (69, 36, 21), (211, 126, 37)],
                );
            }
            _ => {}
        }
    }
}

fn particles(
    time: Res<Time>,
    phase: Res<Phase>,
    mut commands: Commands,
    mut query: Query<(Entity, &mut Particle, &mut Transform, &Sprite)>,
) {
    if *phase == Phase::Paused {
        return;
    }
    let dt = time.delta_secs();
    for (entity, mut p, mut transform, sprite) in &mut query {
        p.age += dt;
        if p.age >= p.life {
            commands.entity(entity).despawn();
            continue;
        }
        p.vel.y -= p.gravity * dt;
        let vel = p.vel;
        p.pos += vel * dt;
        // Se achica al final en vez de volverse transparente: más retro.
        let size = sprite.custom_size.unwrap_or(Vec2::ONE);
        let scale = if p.age > p.life * 0.6 && size.x > 1.0 { 1.0 / size.x } else { 1.0 };
        transform.scale = Vec3::new(scale, scale, 1.0);
        transform.translation = snap(p.pos, size * scale).extend(z::SPARKS);
    }
}

/// Copias fantasma de la voltereta, que se desvanecen.
fn ghosts(time: Res<Time>, mut commands: Commands, mut ghosts: Query<(Entity, &mut Ghost, &mut Sprite)>) {
    for (entity, mut ghost, mut sprite) in &mut ghosts {
        ghost.0 += time.delta_secs();
        if ghost.0 > 0.16 {
            commands.entity(entity).despawn();
        } else {
            sprite.color.set_alpha(0.35 * (1.0 - ghost.0 / 0.16));
        }
    }
}

// --- Clima --------------------------------------------------------------------

/// Lluvia detrás de las paredes, niebla a ras del piso y bordes oscuros. Acompañan a la cámara.
fn weather(
    time: Res<Time>,
    phase: Res<Phase>,
    screen: Res<Screen>,
    camera: Single<&Transform, (With<GameCamera>, Without<Rain>, Without<Fog>, Without<Vignette>)>,
    mut rain: Query<(&Rain, &mut Transform), (Without<Fog>, Without<Vignette>)>,
    mut fog: Query<(&Fog, &mut Transform), Without<Vignette>>,
    mut vignette: Single<(&mut Sprite, &mut Transform), With<Vignette>>,
    mut clock: Local<f32>,
) {
    if *phase != Phase::Paused {
        *clock += time.delta_secs();
    }
    let (w, h) = (512.0, 320.0);
    let cam = camera.translation.truncate();
    for (r, mut transform) in &mut rain {
        let x = -(cam.x * 0.45 + *clock * 60.0).rem_euclid(w) + w / 2.0 + r.copy * w;
        let y = -(cam.y * 0.45 + *clock * 430.0).rem_euclid(h) + h / 2.0 + r.row * h;
        transform.translation = (cam + Vec2::new(x, y)).round().extend(z::RAIN);
    }
    for (f, mut transform) in &mut fog {
        // Pegada a la planta baja del nivel, corriéndose despacio.
        let x = cam.x - (cam.x * 1.15 + *clock * 9.0).rem_euclid(w) + w / 2.0 + f.0 * w;
        transform.translation = Vec2::new(x, 8.0 * TILE + 26.0).round().extend(z::FOG);
    }
    vignette.0.custom_size = Some(screen.size);
    vignette.1.translation = cam.extend(z::VIGNETTE);
}

/// La mayor parte del tiempo la luz está pareja; cada tanto falla unos instantes.
fn flicker(time: Res<Time>, mut lamps: Query<(&Flicker, &mut Sprite)>) {
    for (lamp, mut sprite) in &mut lamps {
        let t = time.elapsed_secs() + lamp.0 * 0.37;
        let failing = (t * 0.23).fract() < 0.10;
        let level = if failing && (t * 23.0).sin() + (t * 41.0).sin() > 0.2 {
            0.35
        } else {
            0.94 + 0.06 * (t * 9.0).sin()
        };
        sprite.color = Color::srgba(1.0, 1.0, 1.0, level);
    }
}
