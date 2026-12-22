//! Pruebas de la simulación, sin ventana ni gráficos.

use std::time::Duration;

use bevy::{math::Vec2, prelude::*, time::TimeUpdateStrategy};

use crate::{
    bot,
    controls::{Controls, MenuInput},
    game::{GamePlugin, Shuriken},
    guard::{self, Guard},
    level::Level,
    objects::{Barrel, Crate, Goo},
    player::{Cut, Event, MAX_HP, Player},
    view::canvas_for,
};

const DT: f32 = 1.0 / 120.0;

/// Piso plano con una pasarela a 5 tiles, un techo a la derecha y un pozo tóxico.
fn room() -> Level {
    Level::parse(
        "#..............................#
#..............................#
#..............................#
#..............................#
#..............................#
#..............................#
#..............................#
#..............................#
#..............................#
#.......====...................#
#..............................#
#..............................#
#..............................#
#...P..........................#
####################~~~~~~~#####
####################~~~~~~~#####
################################",
    )
}

struct Sim {
    p: Player,
    level: Level,
    events: Vec<Event>,
}

impl Sim {
    fn new() -> Self {
        let level = room();
        let mut sim = Self {
            p: Player::new(level.start),
            level,
            events: vec![],
        };
        sim.run(0.1, Controls::default());
        sim
    }

    /// Las pulsaciones valen solo en el primer paso. Devuelve la altura máxima alcanzada.
    fn run(&mut self, seconds: f32, mut input: Controls) -> f32 {
        let mut top = f32::MIN;
        for _ in 0..(seconds / DT).round() as i32 {
            self.p.step(input.take(), &self.level, DT, &mut self.events);
            top = top.max(self.p.pos.y);
        }
        top
    }

    fn count(&self, e: Event) -> usize {
        self.events.iter().filter(|x| **x == e).count()
    }
}

fn jump(held: bool) -> Controls {
    Controls {
        jump: true,
        jump_held: held,
        ..Default::default()
    }
}

#[test]
fn full_jump_is_higher_than_a_tap() {
    let floor = room().start.y;
    let full = Sim::new().run(0.8, jump(true)) - floor;
    let tap = Sim::new().run(0.8, jump(false)) - floor;
    assert!((78.0..96.0).contains(&full), "salto completo: {full}");
    assert!(tap < full * 0.45, "toque corto: {tap}, completo: {full}");
}

#[test]
fn double_jump_reaches_higher_and_happens_once() {
    let mut sim = Sim::new();
    let floor = sim.p.pos.y;
    sim.run(0.35, jump(true));
    let top = sim.run(0.35, jump(true)) - floor;
    assert!(top > 140.0, "doble salto: {top}");
    sim.run(0.1, jump(true));
    assert_eq!(sim.count(Event::DoubleJump), 1);
    sim.run(1.5, Controls::default());
    assert!(sim.p.grounded);
    sim.run(0.2, jump(true));
    sim.run(0.2, jump(true));
    assert_eq!(sim.count(Event::DoubleJump), 2, "se recupera al pisar");
}

#[test]
fn jump_pressed_just_before_landing_is_remembered() {
    let mut sim = Sim::new();
    sim.run(0.35, jump(true));
    sim.run(0.02, jump(true)); // Gasta el doble salto.
    while sim.p.pos.y > sim.level.start.y + 14.0 || sim.p.vel.y > 0.0 {
        sim.run(DT, Controls::default());
    }
    sim.run(0.1, jump(true));
    assert_eq!(sim.count(Event::Jump), 2);
}

#[test]
fn catwalk_is_crossed_from_below_and_dropped_with_down() {
    let mut sim = Sim::new();
    sim.p.pos.x = 160.0;
    sim.run(0.1, Controls::default());
    let floor = sim.p.pos.y;
    sim.run(1.2, jump(true));
    assert!(sim.p.grounded && sim.p.pos.y > floor + 60.0, "quedó arriba de la pasarela");
    sim.run(0.8, Controls { down: true, ..jump(false) });
    assert!((sim.p.pos.y - floor).abs() < 0.1, "bajó");
}

#[test]
fn shurikens_run_out_and_recharge_with_time() {
    let mut sim = Sim::new();
    let throw = Controls {
        throw: true,
        ..Default::default()
    };
    for _ in 0..7 {
        sim.run(0.2, throw);
    }
    assert_eq!((sim.count(Event::Throw), sim.p.shurikens), (5, 0));
    assert!(sim.count(Event::NoShuriken) > 0);
    sim.run(sim.p.recharge_time * 5.0 + 0.1, Controls::default());
    assert_eq!(sim.p.shurikens, 5);
    sim.run(3.0, Controls::default());
    assert_eq!(sim.p.shurikens, 5, "no pasa del máximo");
}

#[test]
fn toxic_hurts_and_returns_to_firm_ground() {
    let mut sim = Sim::new();
    sim.run(
        2.5,
        Controls {
            x: 1.0,
            ..Default::default()
        },
    );
    assert!(sim.count(Event::Splash) >= 1);
    assert!(sim.p.hp < MAX_HP);
    assert!(sim.p.pos.x < 20.0 * 16.0);
}

#[test]
fn falling_from_a_catwalk_returns_to_the_catwalk() {
    let level = Level::parse(
        "#............#
#............#
#..P.........#
#======......#
#............#
####~~~~~~~~~#
##############",
    );
    let (start, mut p, mut events) = (level.start, Player::new(level.start), vec![]);
    for _ in 0..240 {
        p.step(
            Controls {
                x: 1.0,
                ..Default::default()
            },
            &level,
            DT,
            &mut events,
        );
        if events.contains(&Event::Splash) {
            break;
        }
    }
    assert!(events.contains(&Event::Splash));
    assert_eq!(p.pos.y, start.y);
}

#[test]
fn hits_grant_brief_invulnerability() {
    let mut sim = Sim::new();
    let mut e = vec![];
    assert!(sim.p.take_damage(20.0, 0.0, &mut e));
    assert!(!sim.p.take_damage(20.0, 0.0, &mut e));
    assert_eq!(sim.p.hp, 80.0);
    sim.run(1.1, Controls::default());
    assert!(sim.p.take_damage(20.0, 0.0, &mut e));
}

#[test]
fn guard_chases_and_warns_before_hitting() {
    let level = room();
    let mut g = Guard::new(Vec2::new(200.0, level.start.y));
    let target = Vec2::new(80.0, level.start.y);
    let (mut events, mut warned) = (vec![], 0.0);
    for _ in 0..600 {
        g.step(Some(target), &level, DT, &mut events);
        if g.mode == guard::Mode::Windup {
            warned += DT;
        }
        if g.strike_hitbox().is_some() {
            break;
        }
    }
    assert_eq!(events, [guard::Event::Alert, guard::Event::Swing]);
    assert!(warned > 0.3, "aviso de {warned} s");
}

#[test]
fn guards_do_not_walk_off_ledges() {
    let level = room();
    let mut g = Guard::new(Vec2::new(290.0, level.start.y));
    for _ in 0..3000 {
        g.step(None, &level, DT, &mut vec![]);
        assert!((g.pos.y - level.start.y).abs() < 1.0);
    }
}

#[test]
fn canvas_covers_the_screen_and_keeps_the_ninja_at_a_fifth() {
    for (w, h) in [(3024, 1890), (3024, 1964), (1920, 1080), (2560, 1440), (3840, 2160)] {
        let (size, scale) = canvas_for(bevy::math::UVec2::new(w, h));
        assert!(size.x * scale >= w as f32 && size.y * scale >= h as f32);
        let share = 54.0 * scale / h as f32;
        assert!((0.18..0.22).contains(&share), "{w}x{h}: {share}");
    }
}

/// El bot recorre el nivel completo: si esto falla, algo quedó inalcanzable.
#[test]
fn the_factory_can_be_finished() {
    let level = Level::factory();
    let mut p = Player::new(level.start);
    let mut guards: Vec<Guard> = level.guards.iter().map(|g| Guard::new(*g)).collect();
    let (mut events, mut far) = (vec![], 0.0_f32);
    for tick in 0..120 * 90 {
        p.hp = MAX_HP; // Acá se prueba el recorrido, no la habilidad.
        p.step(bot::play(&p, guards.iter(), &level), &level, DT, &mut events);
        let target = p.pos;
        for g in &mut guards {
            g.step(Some(target), &level, DT, &mut vec![]);
            if let Some((id, area)) = p.slash_hitbox()
                && !g.is_dead()
                && g.last_slash != id
                && !g.hitbox().intersect(area).is_empty()
            {
                g.last_slash = id;
                g.take_hit(2, p.facing);
            }
        }
        far = far.max(p.pos.x);
        if p.grounded && p.pos.distance(level.exit) < 16.0 {
            println!("nivel terminado en {:.1} s", tick as f32 * DT);
            return;
        }
    }
    panic!("el bot llegó solo hasta la columna {} de {}", far / 16.0, level.width);
}

#[test]
fn crouching_lowers_the_body_and_stops_running() {
    let mut sim = Sim::new();
    let tall = sim.p.hitbox().height();
    let start = sim.p.pos.x;
    sim.run(
        0.5,
        Controls {
            down: true,
            x: 1.0,
            ..Default::default()
        },
    );
    assert!(sim.p.crouching && sim.p.hitbox().height() < tall * 0.7);
    assert!((sim.p.pos.x - start).abs() < 1.0);
    sim.run(
        0.02,
        Controls {
            down: true,
            attack: true,
            ..Default::default()
        },
    );
    assert_eq!(sim.p.slash.map(|s| s.kind), Some(Cut::Low));
    sim.run(0.5, Controls::default());
    assert!(!sim.p.crouching);
}

#[test]
fn standing_combo_only_cuts_downwards() {
    let mut sim = Sim::new();
    let mut cuts = vec![];
    for _ in 0..3 {
        sim.run(
            0.02,
            Controls {
                attack: true,
                ..Default::default()
            },
        );
        cuts.push(sim.p.slash.unwrap().kind);
        sim.run(0.3, Controls::default());
    }
    assert_eq!(cuts, [Cut::Down, Cut::Cross, Cut::Down]);
}

/// El juego completo sin ventana, sobre un nivel de prueba.
struct World(App);

impl World {
    fn new(rows: &str) -> Self {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, GamePlugin))
            .init_resource::<Controls>()
            .init_resource::<MenuInput>()
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 120.0)))
            .insert_resource(Level::parse(rows));
        app.update();
        Self(app)
    }

    fn run(&mut self, seconds: f32, input: Controls) {
        *self.0.world_mut().resource_mut::<Controls>() = input;
        for _ in 0..(seconds / DT) as i32 {
            self.0.update();
        }
    }

    fn count<T: Component>(&mut self) -> usize {
        self.0.world_mut().query::<&T>().iter(self.0.world()).count()
    }

    fn one<T: Component + Clone>(&mut self) -> T {
        self.0.world_mut().query::<&T>().single(self.0.world()).unwrap().clone()
    }
}

const ATTACK: Controls = Controls {
    attack: true,
    x: 0.0,
    down: false,
    jump_held: false,
    jump: false,
    throw: false,
};
const THROW: Controls = Controls {
    attack: false,
    throw: true,
    ..ATTACK
};

#[test]
fn katana_and_shuriken_break_crates() {
    let row = "#..........#
#..........#
#..........#
#..........#
#....XX....#
#..P.XX....#
############";
    for input in [ATTACK, THROW, Controls { down: true, ..THROW }] {
        let mut w = World::new(row);
        assert_eq!(w.count::<Crate>(), 1);
        w.run(0.4, input);
        assert_eq!((w.count::<Crate>(), w.count::<Shuriken>()), (0, 0), "{input:?}");
        let level = w.0.world().resource::<Level>();
        assert!(!level.solid(5, 1) && !level.solid(6, 2), "deja el paso libre");
    }
}

#[test]
fn stacked_crate_falls_when_the_lower_one_breaks() {
    let mut w = World::new(
        "#..........#
#..........#
#......XX..#
#......XX..#
#......XX..#
#..P...XX..#
############",
    );
    w.run(1.2, THROW);
    assert_eq!(w.count::<Crate>(), 1);
    let level = w.0.world().resource::<Level>();
    assert!(level.solid(7, 1) && level.solid(8, 2) && !level.solid(7, 3));
}

#[test]
fn toxic_barrels_explode_chain_and_burn_guards_but_not_from_afar() {
    let mut w = World::new(
        "#..............................#
#..............................#
#..............................#
#..............................#
#..P..............B.BE.........#
################################",
    );
    w.run(1.0, THROW);
    let hp = w.one::<Guard>().hp;
    assert!(hp < 4, "guardia herido: {hp}");
    w.run(0.3, Controls::default());
    assert_eq!(w.count::<Barrel>(), 0, "explotan los dos");
    assert!(w.count::<Goo>() > 0);
    w.run(3.5, Controls::default());
    assert_eq!(w.count::<Goo>(), 0, "el líquido se seca");
}

#[test]
fn toxic_barrels_hurt_a_careless_ninja() {
    let mut w = World::new(
        "#..............#
#..............#
#..............#
#..............#
#..P.B.........#
################",
    );
    w.run(0.2, ATTACK);
    assert_eq!(w.one::<Player>().hp, MAX_HP, "la mecha da un respiro");
    w.run(0.5, Controls::default());
    assert!(w.one::<Player>().hp < MAX_HP);
}
