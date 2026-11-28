# Aim Trainer Web en Rust (WASM + WebGL2) con Sensibilidad 1:1 Valorant

## Goal Description

Construir un entrenador de aim web minimalista y de ultra baja latencia (estilo **Aimflare / KovaaK's / Aim Lab**) en `C:\Users\const\OneDrive\Documentos\ANTIGRAVITY\aimt`, utilizando **Rust compilado a WebAssembly (`wasm32-unknown-unknown`) + WebGL2 (`glow` + `glam`)** para el motor 3D, física, raycasting y telemetría, junto con una capa mínima en **Vite + TypeScript + HTML/CSS** para la interfaz, configuración y captura cruda de mouse.

El motor implementará **sensibilidad, FOV y sensación de apuntado 1:1 idénticas a Valorant** e incluirá cinco modos de entrenamiento esenciales:
1. **Aim (Flicking / Gridshot y Micro-Flick)**
2. **Tracking (Smooth & Reactive)**
3. **Reflejos (Timed Reflex / Target Switching)**
4. **A-D (Strafe Aiming con modo Counter-Strafe estilo Valorant)**
5. **Picking (Peeking / Angle Clearing detrás de cobertura con oclusión real de paredes)**

---

## User Review Required

> [!IMPORTANT]
> **Prerrequisitos de compilación faltantes en el sistema:**
> Al inspeccionar el entorno, `node`, `npm` y `git` están instalados, pero **no se encontraron** `rustup`, `cargo`, `rustc`, `wasm-pack` ni herramientas de compilación C/C++ (`cl.exe` / `gcc`).
> Para compilar proc-macros de Rust (`wasm-bindgen-macro`) en Windows y generar el módulo `.wasm`, al aprobar este plan se requerirá instalar:
> 1. `Rustup` (`winget install Rustlang.Rustup`) + target `wasm32-unknown-unknown`.
> 2. Linker de host Windows para proc-macros (ya sea **Visual Studio C++ Build Tools** o el toolchain **`x86_64-pc-windows-gnu`** con MinGW/WinLibs).
> 3. `wasm-pack` (`cargo install wasm-pack` o binario oficial).

> [!NOTE]
> **Compatibilidad de Raw Input (`unadjustedMovement`):**
> `canvas.requestPointerLock({ unadjustedMovement: true })` desactiva la aceleración del sistema operativo en navegadores basados en Chromium (Chrome/Edge) sobre `localhost` o HTTPS. En navegadores que no soporten esta opción (p. ej. Firefox/Safari), el código hará *fallback* automático a `canvas.requestPointerLock()`.

---

## Arquitectura del Sistema

```mermaid
flowchart LR
    subgraph Browser["Frontend Web (Vite + TS + HTML/CSS)"]
        UI["UI / Config\nSensibilidad (Valorant)\nCrosshair + Selector"]
        Input["Input Manager\nPointerLock (unadjustedMovement)\ngetCoalescedEvents()"]
        Audio["Web Audio API\nSynth Hit/Shoot SFX"]
        Canvas["HTML5 Canvas\nWebGL2 Context"]
    end

    subgraph WASM["Motor Rust (wasm32-unknown-unknown)"]
        Cam["Camera1to1\n0.07 deg/count\n103° HFOV -> 70.53° VFOV"]
        Phys["Physics A-D\nAceleración, Fricción\nCounter-Strafe Deadzone"]
        Modes["Exercise Engine\nFlick / Tracking / Reflex\nA-D / Picking"]
        Ray["Raycast & Oclusión\nRay-Sphere + Ray-AABB"]
        GL["WebGL2 Renderer (glow)\nEscenario Procedural + Targets"]
    end

    Input -->|"dx, dy acumulados + keys"| Cam
    Input -->|"A/D/W/S + click"| Phys
    UI -->|"set_sensitivity(val)"| Cam
    Cam --> GL
    Phys --> Ray
    Modes --> Ray
    Modes --> GL
    GL --> Canvas
    Modes -->|"HUD snapshot & eventos"| UI
    Modes -->|"hit / headshot / miss"| Audio
```

---

## Proposed Changes

### 1. Configuración del Proyecto y Toolchain

#### [NEW] [Cargo.toml](file:///C:/Users/const/OneDrive/Documentos/ANTIGRAVITY/aimt/Cargo.toml)
Configuración del workspace y crate `aim-engine` con `crate-type = ["cdylib", "rlib"]` (permite compilar a WASM con `cdylib` y correr tests unitarios nativos con `rlib` vía `cargo test`), perfil `release` optimizado para velocidad y tamaño (`opt-level = 3`, `lto = true`).

Dependencias clave en Rust:
- `wasm-bindgen`, `js-sys`, `web-sys` (con features mínimos: `HtmlCanvasElement`, `WebGl2RenderingContext`, `Window`, `Performance`)
- `glow` (bindings livianos y directos a WebGL2)
- `glam` (matemática SIMD-friendly para `Vec3`, `Mat4`, proyección y raycasting)
- `serde` / `serde-wasm-bindgen` (para snapshots de estado/estadísticas hacia la UI)

#### [NEW] [package.json](file:///C:/Users/const/OneDrive/Documentos/ANTIGRAVITY/aimt/package.json) & [vite.config.ts](file:///C:/Users/const/OneDrive/Documentos/ANTIGRAVITY/aimt/vite.config.ts)
Frontend liviano con **Vite + TypeScript** (sin frameworks pesados), cargando el paquete WASM generado en `pkg/` mediante `vite-plugin-wasm` / importación ESM directa de `wasm-pack --target web`.

---

### 2. Motor 3D, Cámara 1:1 Valorant y Física en Rust (`crates/aim-engine/src/`)

#### [NEW] [camera.rs](file:///C:/Users/const/OneDrive/Documentos/ANTIGRAVITY/aimt/crates/aim-engine/src/camera.rs)
Implementación exacta del sistema de cámara en primera persona idéntico a Valorant:

```rust
use glam::{Mat4, Vec3};
use std::f32::consts::PI;

/// Valorant yaw/pitch multiplier: 0.07 degrees per sensor count at sensitivity 1.0
pub const VALORANT_DEG_PER_COUNT: f32 = 0.07;
/// Valorant horizontal FOV at 16:9 aspect ratio
pub const VALORANT_HFOV_DEG: f32 = 103.0;
/// Pitch clamp limit in degrees to prevent camera inversion
pub const PITCH_LIMIT_DEG: f32 = 89.0;

pub struct ValorantCamera {
    pub position: Vec3,
    pub yaw_rad: f32,
    pub pitch_rad: f32,
    pub sensitivity: f32,
}

impl ValorantCamera {
    pub fn new(position: Vec3) -> Self {
        Self {
            position,
            yaw_rad: 0.0,
            pitch_rad: 0.0,
            sensitivity: 1.0,
        }
    }

    /// Exact vertical FOV in radians equivalent to 103° horizontal at 16:9 (~70.5328°)
    pub fn vertical_fov_rad() -> f32 {
        2.0 * ((VALORANT_HFOV_DEG.to_radians() / 2.0).tan() * (9.0 / 16.0)).atan()
    }

    /// Consumes accumulated raw mouse deltas (dx, dy) for the current tick/frame
    pub fn apply_mouse_delta(&mut self, dx: f32, dy: f32) {
        let scale = self.sensitivity * VALORANT_DEG_PER_COUNT * (PI / 180.0);
        self.yaw_rad -= dx * scale;
        let max_pitch = PITCH_LIMIT_DEG.to_radians();
        self.pitch_rad = (self.pitch_rad - dy * scale).clamp(-max_pitch, max_pitch);
    }

    pub fn forward(&self) -> Vec3 {
        let cos_p = self.pitch_rad.cos();
        Vec3::new(
            -self.yaw_rad.sin() * cos_p,
            self.pitch_rad.sin(),
            -self.yaw_rad.cos() * cos_p,
        )
        .normalize()
    }

    pub fn right_xz(&self) -> Vec3 {
        Vec3::new(self.yaw_rad.cos(), 0.0, -self.yaw_rad.sin()).normalize()
    }

    pub fn view_matrix(&self) -> Mat4 {
        Mat4::look_to_rh(self.position, self.forward(), Vec3::Y)
    }

    pub fn projection_matrix(&self, aspect: f32) -> Mat4 {
        Mat4::perspective_rh_gl(Self::vertical_fov_rad(), aspect, 0.05, 200.0)
    }
}
```

#### [NEW] [physics.rs](file:///C:/Users/const/OneDrive/Documentos/ANTIGRAVITY/aimt/crates/aim-engine/src/physics.rs)
Física de movimiento lateral/frontal (`A`/`D` y opcional `W`/`S`) con respuesta tipo tactical shooter:
- Velocidad máxima de carrera (`~5.4 m/s`), aceleración rápida y desaceleración/fricción al soltar teclas o presionar la dirección opuesta (**Counter-Strafe**).
- Cálculo continuo de `speed_ratio = horizontal_speed / max_speed`.
- **Modo Counter-Strafe (configurable en UI para A-D y Picking):** cuando está activo y la velocidad horizontal supera el umbral *deadzone* (`~28%` de velocidad máxima, similar al umbral de precisión de Valorant), el disparo aplica dispersión (*movement inaccuracy*) y reporta un indicador visual/estadístico de **"Movimiento al disparar"**; al hacer counter-strafe correcto (`A` -> toque breve de `D` -> disparo en velocidad ~0), la precisión es 100% pura.
- Colisiones **AABB** en el plano XZ contra las paredes de la arena y los muros de cobertura del modo **Picking**.

#### [NEW] [raycast.rs](file:///C:/Users/const/OneDrive/Documentos/ANTIGRAVITY/aimt/crates/aim-engine/src/raycast.rs)
- Intersección analítica **Rayo-Esfera** (para objetivos estándar y cabezas) y **Rayo-AABB** (para muros de cobertura).
- En modo **Picking**, la verificación valida `t_sphere < t_wall`: si una pared bloquea la línea de visión desde la cámara hasta el objetivo, el disparo impacta el muro y **no atraviesa cobertura**.

#### [NEW] [modes.rs](file:///C:/Users/const/OneDrive/Documentos/ANTIGRAVITY/aimt/crates/aim-engine/src/modes.rs)
Implementación de los 5 ejercicios pedidos con duración configurable (por defecto `60s` o `30` objetivos):
1. **Aim / Flick (`aim_grid` y `aim_micro`)**:
   - *Gridshot*: 3 objetivos activos simultáneos en cuadrícula frontal; al eliminar uno reaparece otro al instante sin repetir posición. Mide KPS, precisión y racha.
   - *Micro-Flick*: objetivos más pequeños a mayor distancia para precisión fina de muñeca/dedos.
2. **Tracking (`tracking`)**:
   - Objetivo móvil con trayectoria suave y cambios aleatorios de dirección/velocidad horizontal y vertical leve.
   - Evalúa continuamente si la mira está sobre el objetivo mientras se mantiene pulsado el clic izquierdo (o modo *auto-track* opcional), midiendo `% Time on Target` y daño/ticks por segundo.
3. **Reflejos (`reflex`)**:
   - Aparece 1 objetivo a la vez con ventana de tiempo limitada (`TTL`, ej. `750ms`–`1100ms` ajustable por dificultad). Si no se elimina a tiempo desaparece y cuenta como *miss*. Mide tiempo de reacción promedio (ms) y mínimo.
4. **A-D (`ad_strafe`)**:
   - Entrenamiento dedicado a disparar mientras el jugador se mueve con `A` y `D` (con sub-modos: *Counter-Strafe Flick* donde conviene frenar al disparar, y *Strafe Tracking* para mantener la mira sobre el blanco mientras esquivás).
   - Reporta `% de disparos con velocidad en deadzone` junto a la precisión general.
5. **Picking (`peeking`)**:
   - Se coloca un muro de cobertura central o lateral frente al jugador y objetivos ocultos detrás de ángulos a izquierda/derecha.
   - El jugador usa `A`/`D` para hacer *jiggle peek* o *wide peek*, limpiar el ángulo apenas el objetivo entra en línea de visión (verificado por raycast contra el muro) y volver a cobertura.
   - Mide tiempo desde que el objetivo es visible hasta el impacto (*Peek-to-Hit ms*) y precisión de counter-strafe.

#### [NEW] [renderer.rs](file:///C:/Users/const/OneDrive/Documentos/ANTIGRAVITY/aimt/crates/aim-engine/src/renderer.rs)
Renderizador WebGL2 puro en Rust (`glow`):
- Geometrías generadas proceduralmente en memoria al iniciar (esfera UV de alta resolución, cubo/prisma para paredes y pisos, malla de cuadrícula para suelo/fondo estilo *The Range* / *Aimflare* oscuro con líneas de referencia espacial).
- Shaders GLSL 300 es minimalistas: iluminación direccional + luz hemisférica + borde Fresnel sutil en los objetivos para máximo contraste visual con la mira, además de marcadores visuales breves de impacto en paredes/objetivos.
- Renderizado a tasa nativa del monitor (`requestAnimationFrame` a 60/144/240+ Hz) sin asignaciones de memoria por frame.

#### [NEW] [lib.rs](file:///C:/Users/const/OneDrive/Documentos/ANTIGRAVITY/aimt/crates/aim-engine/src/lib.rs)
Interfaz pública `#[wasm_bindgen]` `AimEngine`:
- `new(canvas_id: &str) -> Result<AimEngine, JsValue>`
- `resize(width: u32, height: u32)`
- `set_sensitivity(sens: f32)` (actualiza directamente `camera.sensitivity` sin escalado arbitrario)
- `set_mode(mode_id: &str, counter_strafe_enabled: bool)`
- `start_session()` / `reset_session()`
- `tick(dt_sec: f32, dx: f32, dy: f32, keys_bitmask: u8, mouse_down: bool, mouse_just_pressed: bool) -> JsValue` (consume `dx`/`dy`, avanza física/cámara/modo, renderiza el frame y retorna eventos de audio + snapshot de HUD).

---

### 3. Frontend Web, Raw Mouse Input y UI (`web/`)

#### [NEW] [src/input.ts](file:///C:/Users/const/OneDrive/Documentos/ANTIGRAVITY/aimt/web/src/input.ts)
Captura cruda de mouse de alta frecuencia y teclado:

```ts
export class RawInputController {
  private dx = 0;
  private dy = 0;
  private keysMask = 0; // Bitmask: A=1, D=2, W=4, S=8
  private mouseDown = false;
  private mouseJustPressed = false;
  public isLocked = false;

  constructor(private canvas: HTMLCanvasElement, onLockChange: (locked: boolean) => void) {
    canvas.addEventListener("click", () => this.requestLock());

    document.addEventListener("pointerlockchange", () => {
      this.isLocked = document.pointerLockElement === this.canvas;
      this.dx = 0;
      this.dy = 0;
      onLockChange(this.isLocked);
    });

    document.addEventListener("pointermove", (event: PointerEvent) => {
      if (!this.isLocked) return;
      const events = typeof event.getCoalescedEvents === "function"
        ? event.getCoalescedEvents()
        : [event];

      if (events.length === 0) {
        this.dx += event.movementX;
        this.dy += event.movementY;
        return;
      }

      for (const e of events) {
        this.dx += e.movementX;
        this.dy += e.movementY;
      }
    });
    // ... listeners de mousedown/mouseup/keydown/keyup
  }

  async requestLock(): Promise<void> {
    if (document.pointerLockElement === this.canvas) return;
    try {
      await (this.canvas as any).requestPointerLock({ unadjustedMovement: true });
    } catch {
      // Fallback para navegadores sin soporte de unadjustedMovement
      this.canvas.requestPointerLock();
    }
  }

  consumeFrameInput() {
    const frame = {
      dx: this.dx,
      dy: this.dy,
      keysMask: this.keysMask,
      mouseDown: this.mouseDown,
      mouseJustPressed: this.mouseJustPressed,
    };
    this.dx = 0;
    this.dy = 0;
    this.mouseJustPressed = false;
    return frame;
  }
}
```

#### [NEW] [src/audio.ts](file:///C:/Users/const/OneDrive/Documentos/ANTIGRAVITY/aimt/web/src/audio.ts)
Síntesis procedural con **Web Audio API** (cero archivos externos, latencia < 5ms):
- Sonido de disparo seco y limpio.
- Tono de confirmación de impacto (*hit confirm*) con leve incremento de pitch en rachas.
- Sonido sutil de fallo / disparo en movimiento cuando falla el counter-strafe.

#### [NEW] [src/main.ts](file:///C:/Users/const/OneDrive/Documentos/ANTIGRAVITY/aimt/web/src/main.ts), [index.html](file:///C:/Users/const/OneDrive/Documentos/ANTIGRAVITY/aimt/web/index.html), [src/style.css](file:///C:/Users/const/OneDrive/Documentos/ANTIGRAVITY/aimt/web/src/style.css)
- **Campo numérico `Sensibilidad (Valorant)`** en la UI (valor por defecto `1.0`, `step="0.01"`, `min="0.01"`, `max="10.0"`) persistido en `localStorage` que llama directamente a `engine.set_sensitivity(value)` sin multiplicadores intermedios.
- **Selector de ejercicios**: tarjetas claras para **Aim (Flick / Micro)**, **Tracking**, **Reflejos**, **A-D Strafe** y **Picking** + toggle de **Modo Counter-Strafe**.
- **Personalización básica de Crosshair**: color, grosor, largo, espacio central, punto central y expansión dinámica opcional por error de movimiento.
- **HUD en tiempo real**: cronómetro, puntaje, precisión %, indicador de velocidad/deadzone para A-D y Picking, y pantalla de resumen al terminar cada ronda con historial local de mejores marcas.

---

## Verification Plan

### Automated Tests
1. **Pruebas unitarias en Rust (`cargo test`)**:
   - Verificar que a sensibilidad `1.0` y `5143` *counts* (`360.0 / 0.07 ≈ 5142.857`), `yaw_rad` rota exactamente `2 * PI` radianes.
   - Verificar que `pitch_rad` queda clamped exactamente entre `-89.0°` y `+89.0°`.
   - Verificar que `ValorantCamera::vertical_fov_rad()` equivale a `70.5328°` (`±0.001°`), correspondiente a `103°` horizontal en `16:9`.
   - Verificar intersección Ray-Sphere y oclusión Ray-AABB (disparos bloqueados por muros en modo Picking).
   - Verificar lógica de deadzone/counter-strafe y scoring de cada uno de los 5 ejercicios.
2. **Compilación WASM y Frontend**:
   - `wasm-pack build crates/aim-engine --target web --out-dir ../../web/src/wasm`
   - `npx tsc --noEmit` y `npm run build` dentro de `web/`.

### Manual Verification
1. Levantar servidor local (`npm run dev` en `web/`) y abrir en navegador Chromium (Chrome/Edge).
2. Confirmar que al hacer clic en el `<canvas>` se activa `Pointer Lock` (sin errores si `unadjustedMovement` no está disponible) y que mover el mouse rota la cámara suavemente sin *jitter*.
3. Verificar el campo **`Sensibilidad (Valorant)`** (`default: 1.0`, paso `0.01`): comprobar con desplazamiento conocido o cálculo `360 / (0.07 * sens)` que una vuelta de 360° coincide con la matemática de Valorant.
4. Probar los 5 modos (**Aim Flick / Micro**, **Tracking**, **Reflejos**, **A-D** con indicador de counter-strafe, y **Picking** detrás de cobertura verificando que las balas no atraviesan la pared) y revisar el resumen de métricas al finalizar la sesión.
