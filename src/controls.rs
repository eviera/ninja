//! Entrada: junta teclado y control en una sola estructura que lee el juego.

use bevy::{input::gamepad::GamepadEvent, prelude::*};

const STICK_DEADZONE: f32 = 0.25;

/// Las pulsaciones quedan guardadas hasta que un paso de simulación las consume, así no se
/// pierde ninguna aunque un cuadro no tenga pasos de física.
#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct Controls {
    pub x: f32,
    pub up: bool,
    pub down: bool,
    pub jump_held: bool,
    pub jump: bool,
    pub attack: bool,
    pub throw: bool,
    /// Hacia dónde correr la cámara, de -1 a 1 en cada eje. No mueve al Ninja.
    pub look: Vec2,
}

impl Controls {
    pub fn take(&mut self) -> Self {
        let now = *self;
        self.clear_presses();
        now
    }

    pub fn clear_presses(&mut self) {
        (self.jump, self.attack, self.throw) = (false, false, false);
    }
}

/// Botones de menú, válidos solo durante el cuadro actual.
#[derive(Resource, Default, Clone, Copy)]
pub struct MenuInput {
    pub pause: bool,
    pub quit: bool,
    pub confirm: bool,
}

pub fn read(keys: Res<ButtonInput<KeyCode>>, pads: Query<&Gamepad>, mut controls: ResMut<Controls>, mut menu: ResMut<MenuInput>) {
    use GamepadButton as Pad;
    use KeyCode::*;
    let pad_held = |b: &[Pad]| pads.iter().any(|p| p.any_pressed(b.iter().copied()));
    let pad_hit = |b: &[Pad]| pads.iter().any(|p| p.any_just_pressed(b.iter().copied()));

    // Con Shift, las direcciones del teclado mueven la cámara en vez del Ninja.
    let looking = keys.any_pressed([ShiftLeft, ShiftRight]);
    let mut look = Vec2::ZERO;
    if looking {
        let axis = |plus: [KeyCode; 2], minus: [KeyCode; 2]| keys.any_pressed(plus) as i32 as f32 - keys.any_pressed(minus) as i32 as f32;
        look = Vec2::new(
            axis([ArrowRight, KeyD], [ArrowLeft, KeyA]),
            axis([ArrowUp, KeyW], [ArrowDown, KeyS]),
        );
    }
    let walk_key = |k: [KeyCode; 2]| !looking && keys.any_pressed(k);

    let mut x = 0.0;
    if walk_key([ArrowRight, KeyD]) || pad_held(&[Pad::DPadRight]) {
        x += 1.0;
    }
    if walk_key([ArrowLeft, KeyA]) || pad_held(&[Pad::DPadLeft]) {
        x -= 1.0;
    }
    let mut up = walk_key([ArrowUp, KeyW]) || pad_held(&[Pad::DPadUp]);
    let mut down = walk_key([ArrowDown, KeyS]) || pad_held(&[Pad::DPadDown]);
    for pad in &pads {
        let stick = pad.left_stick();
        if stick.x.abs() > STICK_DEADZONE && x == 0.0 {
            // Un poco de margen: a tres cuartos del recorrido ya corre a fondo.
            x = (stick.x / 0.75).clamp(-1.0, 1.0);
        }
        // Tiene que apuntar claramente hacia arriba o abajo, para no confundirse al correr en diagonal.
        up |= stick.y > 0.5 && stick.y > stick.x.abs();
        down |= stick.y < -0.5 && -stick.y > stick.x.abs();
        // Sin salto al salir de la zona muerta: la cámara arranca despacio.
        let right = pad.right_stick();
        let push = ((right.length() - STICK_DEADZONE) / (0.95 - STICK_DEADZONE)).clamp(0.0, 1.0);
        look += right.normalize_or_zero() * push;
    }
    controls.look = look.clamp(Vec2::NEG_ONE, Vec2::ONE);
    controls.x = x;
    controls.up = up;
    controls.down = down;
    controls.jump_held = keys.any_pressed([Space, KeyZ]) || pad_held(&[Pad::South]);
    controls.jump |= keys.any_just_pressed([Space, KeyZ]) || pad_hit(&[Pad::South]);
    controls.attack |= keys.any_just_pressed([KeyJ, KeyX]) || pad_hit(&[Pad::West]);
    controls.throw |= keys.any_just_pressed([KeyK, KeyC]) || pad_hit(&[Pad::East, Pad::RightTrigger, Pad::RightTrigger2]);

    *menu = MenuInput {
        pause: keys.any_just_pressed([Escape, KeyP]) || pad_hit(&[Pad::Start]),
        quit: keys.just_pressed(KeyQ) || pad_hit(&[Pad::Select]),
        confirm: keys.any_just_pressed([Enter, Space]) || pad_hit(&[Pad::South, Pad::Start]),
    };
}

/// Diagnóstico del control: con NINJA_INPUT=1 muestra en la terminal todo lo que llega.
pub fn log_gamepad(mut events: MessageReader<GamepadEvent>, verbose: Local<Option<bool>>) {
    let mut verbose = verbose;
    let verbose = *verbose.get_or_insert_with(|| std::env::var_os("NINJA_INPUT").is_some());
    for event in events.read() {
        match event {
            GamepadEvent::Connection(c) => info!("Control: {:?}", c.connection),
            GamepadEvent::Button(b) if verbose => info!("Botón {:?} = {:.2}", b.button, b.value),
            GamepadEvent::Axis(a) if verbose && a.value.abs() > 0.3 => info!("Eje {:?} = {:.2}", a.axis, a.value),
            _ => {}
        }
    }
}
