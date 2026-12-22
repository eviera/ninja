# Ninja

Juego de plataformas 2D con scroll lateral, estilo metroidvania (referencia: Hollow Knight), con
estética retro de 8/16 bits. Se desarrolla y se juega en una Mac con Apple Silicon.

## Decidido por Emiliano

- **Lenguaje:** Rust.
- **Protagonista:** se llama "Ninja". Arranca con dos armas: katana (cuerpo a cuerpo) y shurikens
  (a distancia). Más adelante puede haber otras.
- **Pantalla:** pantalla completa. El Ninja mide **1/5 del alto de la pantalla**.
- **Gráficos:** pixel art retro de 8/16 bits, con píxeles grandes y bien visibles.
- **Input:** control de Xbox One por Bluetooth.
- **Prioridad inicial:** tener rápido una demo jugable.
- **Motor:** Bevy 0.20.x, con la versión fijada en `Cargo.toml`. No actualizar de versión sin
  consultarlo: cada versión nueva suele romper la API.
- **Movimiento:** rápido y acrobático. El salto es lo más importante del juego: cuidar mucho cómo se
  siente.
- **Ambientación:** moderna, año 2026. Primer nivel: el Ninja entra a una fábrica a matar a los malos;
  todo el mapa es fabril.
- **Arte y sonido:** los genera Claude por completo (sprites, tiles, fondos, efectos). Emiliano no dibuja.
- **Shurikens:** máximo 5, se recargan solos con el tiempo. A futuro, power-ups que aceleren la recarga
  o suban el máximo.
- **Habilidades:** doble salto desde el inicio. Dash y trepar paredes se desbloquean más adelante.
- **Vida:** barra que se va achicando.
- **Demo:** un nivel corto con plataformas, un tipo de enemigo, vida, katana, shurikens y sonidos básicos.

## Ideas a futuro (sin decidir)

- Barra de estamina, por ejemplo para correr.

## Costos: regla importante

Solo se usa el cupo incluido en la suscripción de Claude. Nunca gastar tokens de la API.

- No configurar `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN` ni `apiKeyHelper`: si existen, Claude Code
  puede facturar por API en lugar de usar la suscripción.
- El juego y sus herramientas no llaman a la API de Claude ni a ningún otro servicio pago.
- Cuidar el cupo: no lanzar subagentes ni workflows salvo que Emiliano lo pida.

## Comandos

- Jugar: `cargo run --release` (o `cargo run --features dev`, que compila más rápido al desarrollar).
- Tests: `cargo test --features dev`. Incluyen un bot que recorre el nivel entero.
- Regenerar gráficos y sonidos: `python3 tools/generate.py` (sin dependencias).
- `NINJA_WINDOW=1`: en ventana. `NINJA_INPUT=1`: muestra en la terminal lo que manda el control.
- `NINJA_SHOTS=carpeta`: juega el bot y guarda capturas. Usarlo para revisar cambios visuales.

## Cómo está armado

- `src/player.rs`: el Ninja. Las constantes de arriba definen cómo se siente el movimiento.
- `src/guard.rs`: el enemigo. `src/level.rs`: lectura del nivel y colisiones.
- `src/game.rs`: reglas y estados. `src/view.rs`: dibujo y cámara. `src/hud.rs`, `src/audio.rs`,
  `src/controls.rs`: interfaz, sonido y entrada.
- `src/bot.rs`, `src/dev.rs`, `src/tests.rs`: bot, capturas y pruebas.
- `assets/levels/fabrica.txt`: el nivel, editable a mano (la leyenda está en el archivo).
- `tools/`: generadores. No editar a mano `assets/sprites`, `assets/sounds` ni `src/clips.rs`.
- `Player::step` y `Guard::step` no dependen del motor: la simulación corre a 120 pasos por segundo y
  avisa lo que pasó con eventos; dibujo y sonido solo reaccionan a esos eventos.

## Decisiones técnicas

- **Resolución interna:** unos 270 px de alto, escalados por un factor entero. El Ninja mide 54 px.
  En la MacBook de Emiliano la ventana es de 2704x1698: lienzo de 452x284 a 6x, Ninja al 19% del alto.
- **Física propia**, sin motor de física, para controlar la sensación del salto.
- **Teclado siempre soportado**, además del control.
- Bevy lee el control con `gilrs`. Hay reportes en macOS de eje Y invertido y botones cruzados (issues
  193, 165 y 204 de gilrs). **Falta probarlo con el control real.** Plan B: el framework GameController
  de Apple, con el crate `objc2-game-controller`.
