//! Pruebas de la simulación, sin ventana ni gráficos.

use std::time::Duration;

use bevy::{math::Vec2, prelude::*, time::TimeUpdateStrategy};

use crate::{
    bot,
    controls::{Controls, MenuInput},
    game::{Bullet, GamePlugin, Shuriken},
    guard::{self, Guard, Kind},
    level::Level,
    objects::{Barrel, Crate, Goo},
    player::{Cut, Event, MAX_HP, Player},
    view::{canvas_for, peek},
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
    let mut g = Guard::new(Kind::Guard, Vec2::new(200.0, level.start.y));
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
    let mut g = Guard::new(Kind::Guard, Vec2::new(290.0, level.start.y));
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
    let mut guards: Vec<Guard> = level.guards.iter().map(|g| Guard::new(g.0, g.1)).collect();
    let (mut events, mut far) = (vec![], 0.0_f32);
    for tick in 0..120 * 90 {
        p.hp = MAX_HP; // Acá se prueba el recorrido, no la habilidad.
        p.step(bot::play(&p, guards.iter(), &level), &level, DT, &mut events);
        let target = p.pos;
        for g in &mut guards {
            g.step(Some(target), &level, DT, &mut vec![]);
            if let Some((slash, area)) = p.slash_hitbox()
                && !g.is_dead()
                && g.last_slash != slash.id
                && !g.hitbox().intersect(area).is_empty()
            {
                g.last_slash = slash.id;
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
    up: false,
    down: false,
    jump_held: false,
    jump: false,
    throw: false,
    look: Vec2::ZERO,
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

#[test]
fn crouched_ninja_drops_through_a_catwalk() {
    let mut sim = Sim::new();
    sim.p.pos = Vec2::new(160.0, sim.level.start.y + 96.0);
    let down = Controls {
        down: true,
        ..Default::default()
    };
    sim.run(0.5, down);
    assert!(sim.p.crouching && sim.p.pos.y > sim.level.start.y + 40.0, "agachado en la pasarela");
    sim.run(
        0.8,
        Controls {
            jump: true,
            jump_held: true,
            ..down
        },
    );
    assert!((sim.p.pos.y - sim.level.start.y).abs() < 0.1);
    assert_eq!(sim.count(Event::Jump), 0, "baja en vez de saltar");
}

const UPWARD: Controls = Controls { up: true, ..ATTACK };

#[test]
fn upward_cut_reaches_a_catwalk_but_not_through_solid_floor() {
    for (floor, hurt) in [("=======", true), ("#######", false)] {
        let rows = format!(
            "#..........#\n#..........#\n#..........#\n#..E.......#\n#.{floor}..#\n#..........#\n#..........#\n#..........#\n#..P.......#\n############"
        );
        let mut w = World::new(&rows);
        w.run(0.3, UPWARD);
        assert_eq!(w.one::<Guard>().hp < 4, hurt, "piso {floor}");
    }
}

/// Breaking Bad a la derecha, a distancia de tiro, mirando al Ninja.
fn shootout() -> World {
    World::new(
        "#....................#
#....................#
#....................#
#....................#
#....................#
#..P.....B.....H.....#
######################",
    )
}

/// Corre hasta que la bala esté a `gap` píxeles del Ninja.
fn wait_for_bullet(w: &mut World, gap: f32) {
    for _ in 0..600 {
        w.run(DT * 1.5, Controls::default());
        let x = w.one::<Player>().pos.x;
        let mut q = w.0.world_mut().query::<&Bullet>();
        if q.iter(w.0.world()).any(|b| b.pos.x - x < gap) {
            return;
        }
    }
    panic!("no llegó ninguna bala");
}

#[test]
fn breaking_bad_shoots_and_a_still_ninja_gets_hit() {
    let mut w = shootout();
    assert!(w.one::<Guard>().hp * 3 >= 4 * 4, "al menos un tercio más duro que el guardia");
    wait_for_bullet(&mut w, 40.0);
    assert_eq!(w.one::<Player>().hp, MAX_HP);
    w.run(0.5, Controls::default());
    assert!(w.one::<Player>().hp < MAX_HP);
    assert_eq!(w.count::<Barrel>(), 1, "la bala pasa por encima del balde");
}

#[test]
fn bullets_are_dodged_by_crouching_jumping_or_cutting_them() {
    let duck = Controls {
        down: true,
        ..Default::default()
    };
    for (gap, input) in [(40.0, duck), (62.0, jump(true)), (52.0, ATTACK)] {
        let mut w = shootout();
        wait_for_bullet(&mut w, gap);
        w.run(0.55, input);
        assert_eq!(w.one::<Player>().hp, MAX_HP, "{input:?}");
        if input.attack {
            assert_eq!(w.count::<Bullet>(), 0, "la bala se rompe contra la katana");
        }
    }
}

#[test]
fn a_bullet_that_hits_a_barrel_blows_it_up() {
    let mut w = World::new(
        "#....................#
#....................#
#....................#
#....................#
#........B...........#
#........##..........#
#..P...........H.....#
######################",
    );
    w.run(3.0, Controls::default());
    assert_eq!(w.count::<Barrel>(), 0);
}

#[test]
fn posture_answers_at_once_in_every_moment_of_a_cut() {
    let down = Controls {
        down: true,
        ..Default::default()
    };
    for step in 1..30 {
        // Agacharse en medio de un corte de pie.
        let mut sim = Sim::new();
        sim.run(step as f32 * DT, ATTACK);
        sim.run(DT, down);
        assert!(sim.p.crouching, "se agacha a los {step} pasos");
        assert!(sim.p.slash.is_none_or(|s| s.kind == Cut::Low));
        // Y pararse en medio de un corte agachado.
        let mut sim = Sim::new();
        sim.run(0.1, down);
        sim.run(step as f32 * DT, Controls { attack: true, ..down });
        sim.run(DT, Controls::default());
        assert!(!sim.p.crouching, "se para a los {step} pasos");
        assert!(sim.p.slash.is_none_or(|s| s.kind != Cut::Low));
    }
}

#[test]
fn crouching_mid_cut_keeps_the_hit_and_does_not_repeat_it() {
    let mut w = World::new(
        "#..........#
#..........#
#..........#
#..........#
#..P..E....#
############",
    );
    let down = Controls {
        down: true,
        ..Default::default()
    };
    w.run(0.02, ATTACK);
    w.run(0.25, down);
    assert_eq!(w.one::<Guard>().hp, 2, "un solo golpe");
}

#[test]
fn attacks_pressed_during_a_cut_are_not_lost() {
    let mut sim = Sim::new();
    sim.run(0.05, ATTACK);
    sim.run(0.16, ATTACK);
    assert_eq!(sim.count(Event::Slash), 2);
    assert_eq!(sim.p.slash.map(|s| s.kind), Some(Cut::Cross));
    let mut sim = Sim::new();
    sim.run(0.05, ATTACK);
    sim.run(0.12, THROW);
    assert_eq!(sim.count(Event::Throw), 1);
}

#[test]
fn the_yellow_suit_shrugs_off_toxic_barrels() {
    let mut w = World::new(
        "#..............................#
#..............................#
#..............................#
#..............................#
#..P..............B.BH.........#
################################",
    );
    let hp = w.one::<Guard>().hp;
    w.run(1.0, THROW);
    w.run(2.0, Controls::default());
    assert_eq!(w.count::<Barrel>(), 0, "explotan los dos");
    assert_eq!(w.one::<Guard>().hp, hp);
}

#[test]
fn looking_around_shows_more_and_never_loses_the_ninja() {
    let (half, feet) = (Vec2::new(226.0, 142.0), Vec2::new(1000.0, 400.0));
    for lead in [-40.0, 40.0] {
        for height in [-6.0, 58.0, 98.0] {
            let camera = feet + Vec2::new(lead, height);
            for x in [-1.0, 0.0, 1.0] {
                for y in [-1.0, 0.0, 1.0] {
                    let at = peek(camera, Vec2::new(x, y), feet, half);
                    let body = Rect::from_corners(feet - Vec2::X * 8.0, feet + Vec2::new(8.0, 54.0));
                    let seen = Rect::from_center_half_size(at, half);
                    assert!(seen.contains(body.min) && seen.contains(body.max), "{camera} {x} {y}");
                }
            }
        }
    }
    // Desde la plataforma más alta se llega a ver el piso, 12 tiles más abajo.
    let down = peek(feet + Vec2::Y * 58.0, Vec2::NEG_Y, feet, half);
    assert!(feet.y - (down.y - half.y) > 12.0 * 16.0);
}
