//! Jugador automático simple. Sirve para probar que el nivel se puede terminar y para sacar capturas.

use bevy::math::Vec2;

use crate::{
    controls::Controls,
    guard::Guard,
    level::{Cell, Level},
    player::{self, Player},
};

pub fn play<'a>(p: &Player, guards: impl Iterator<Item = &'a Guard>, level: &Level) -> Controls {
    let mut input = Controls {
        x: 1.0,
        jump_held: true,
        ..Default::default()
    };
    let near = guards
        .filter(|g| !g.is_dead() && (g.pos.y - p.pos.y).abs() < 40.0)
        .map(|g| g.pos.x - p.pos.x)
        .filter(|dx| *dx > -50.0)
        .min_by(|a, b| a.abs().total_cmp(&b.abs()));
    if let Some(dx) = near {
        if dx.abs() < 46.0 {
            input.attack = p.slash.is_none();
            input.x = if dx < 0.0 { -0.3 } else { 0.0 };
        } else if dx < 180.0 && p.grounded {
            input.throw = p.shurikens > 0;
        }
    }
    let ahead = p.pos.x + player::SIZE.x / 2.0;
    let wall = [4.0, 20.0, 40.0]
        .iter()
        .any(|h| level.solid_at(Vec2::new(ahead + 12.0, p.pos.y + h)));
    let pit = |x: f32| {
        (0..24)
            .map(|i| Vec2::new(x, p.pos.y - 4.0 - 16.0 * i as f32))
            .find(|q| level.floor_at(*q) || level.cell_at(*q) == Cell::Toxic)
            .is_none_or(|q| level.cell_at(q) == Cell::Toxic)
    };
    if p.grounded {
        input.jump = wall || pit(ahead + 6.0);
    } else if p.vel.y < 0.0 && !wall && !pit(p.pos.x) && pit(p.pos.x + 40.0) {
        // Abajo hay una plataforma y después más pozo: aterriza en vez de seguir de largo.
        input.x = if p.vel.x > 10.0 { -1.0 } else { 0.0 };
    } else {
        input.jump = p.vel.y < 20.0 && (wall || pit(p.pos.x + 24.0));
    }
    input
}
