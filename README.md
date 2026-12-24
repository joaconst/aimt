# AIMT // Valorant 1:1 Aim Trainer

Entrenador de aim web de baja latencia construido con **Rust + WebAssembly + WebGL2** y una interfaz mínima en **Vite + TypeScript**.

El motor corre íntegramente en Rust (`wasm32-unknown-unknown`): cámara, física, raycasting, lógica de ejercicios, telemetría y renderizado WebGL2. El frontend solo aporta UI, captura cruda de mouse y audio sintetizado.

## Características

- **Sensibilidad 1:1 Valorant**: `0.07°/count` por unidad de sensibilidad (5142.857 counts para un giro de 360°), con `cm/360 = 13062.86 / (DPI × sens)`.
- **FOV Valorant**: 103° horizontal en 16:9 → 70.5328° vertical, constante para cualquier aspect ratio (Hor+).
- **Raw input** con `requestPointerLock({ unadjustedMovement: true })`, `getCoalescedEvents()` y filtro del primer delta al bloquear.
- **21 modos de entrenamiento** agrupados por categoría: precisión estática (Gridshot, Gridshot 3×3, Headhunter, Headhunter Mini, Micro-Flick, Micro Cluster, Static Bots), clicking dinámico (Variety, Grow, Reflejos, Dynamic Click, Bounce, Switching, Priority Switch, Tempo), tracking (Tracking, Reactive Track, Strafe Track), movimiento/ángulos (A-D Strafe, Angle Hold) y ritmo (Ritmo con tu biblioteca local de canciones).
- **Duración configurable**: elegís 30 s o 60 s desde el header del menú. La preferencia queda guardada y cada duración mantiene sus propios récords, historial y gráfico de progreso. También se recuerda el último modo elegido.
- **Pestañas Ejercicios · Ritmo · Mira · Ajustes**: Ritmo vive en su propia pestaña y activa el modo Ritmo. Pasar a Mira o Ajustes conserva el modo activo (y una ronda de Ritmo pausada); volver a Ejercicios restaura el último ejercicio no-Ritmo. La app recuerda el último modo: si la última vez estabas en Ritmo, al recargar abre directo en esa pestaña. En Ritmo se ocultan el selector de duración y el rail de amigos.
- **Ritmo con tu música**: la biblioteca de canciones se guarda en tu navegador (IndexedDB, `aimt_beat_library`): podés agregar varias canciones (MP3, WAV, OGG, M4A o FLAC; hasta 40 MB, mínimo 8 s) de una vez o de a una, elegir cuál está activa y quitarlas. El archivo original, el análisis de beats y el BPM corregido quedan solo en tu equipo (el audio no se sube a ningún lado) y al recargar se vuelve a activar la última canción usada. La ronda dura toda la canción, con tope de 5 minutos. El motor detecta BPM y beats en los primeros 5 minutos; podés corregir el BPM (60–200) y el offset de sincronía (−200 a +200 ms, paso de 5 ms: positivo = beats más tarde, negativo = beats más temprano; 0 por defecto porque el navegador ya compensa la latencia de salida, con botón para volver a 0). Se genera un objetivo por beat con su fuerza; cada beat aparece 0.28 s antes y vence 0.22 s después. Juicio por timing: Perfect ±55 ms (150 pts), Good ±120 ms (100), OK ±200 ms (50), más bonus de racha (hasta 10 × 10 pts). Un clic fuera de tiempo o un beat vencido resta 25 pts (piso 0) y corta la racha. Los récords, el historial, el gráfico de progreso y los badges se guardan por canción; Ritmo no participa del ranking de amigos y oculta el selector de duración y el rail.
- **Inicio y pausa en Ritmo**: una ronda nueva, un reinicio con `R` o el reintento del resumen arrancan con la canción en silencio y el reloj en 0 hasta que derribás un objetivo centrado; el HUD te indica que apuntes al centro y, mientras espera, los clics en el vacío no cuentan como tiros ni fallos. Al reanudar tras una pausa la canción continúa desde el punto pausado, sin volver a pedir el objetivo de inicio. En pausa podés cambiar de canción, de BPM o de offset: cualquiera de esos cambios cancela la ronda pausada y el siguiente inicio vuelve a esperar el objetivo centrado (si la canción elegida no decodifica, se conserva la anterior y su ronda en pausa).
- **Tempo (ritmo fijo sin canción)**: en Ejercicios → Clicking dinámico, el mismo ritmo que Ritmo pero con un tempo interno fijo de 140 BPM y sin audio, biblioteca ni beatmap. Cada ronda arranca con un único objetivo al azar congelado; los clics al vacío antes de derribarlo se ignoran. Al derribarlo arranca el reloj (ese acierto cuenta como hit normal: 100 pts + 10 de racha) y se generan los beats para la duración elegida (30/60 s): el primer objetivo sale 0.12 s después y los siguientes cada 60/140 s, todos en posiciones aleatorias dentro de la zona visible (x ∈ [-4.2, 4.2], y ∈ [0.85, 3.25], z = -12, radio 0.40) y sin repetir a menos de 2.2 m del anterior. Mismas ventanas y puntaje que Ritmo (Perfect ±55 ms = 150, Good ±120 = 100, OK ±200 = 50, bonus de racha hasta +100; fallo −25 con piso 0 y racha a 0 por clic fuera de ventana, objetivo vencido o clic al vacío). Entra al ranking de amigos y guarda récords e historial por duración; el HUD muestra 140 BPM, juicio y error de timing.
- **Cronómetro desde el primer impacto**: tiempo, puntos y precisión quedan en cero hasta acertar el primer objetivo. Los fallos previos dan feedback pero no cuentan; el timer de la ronda tampoco arranca. En Ritmo la ronda espera el objetivo centrado de inicio; una vez derribado, el reloj pasa a ser el de la canción. En Tempo la ronda espera el objetivo inicial aleatorio y el primer acierto arranca el reloj y suma como hit (110 pts).
- **Counter-Strafe**: siempre activo; deadzone de precisión al 28% de la velocidad máxima, dispersión por movimiento y HUD de velocidad.
- **HUD en tiempo real** y **resumen por ronda con deltas** porcentuales contra la sesión anterior de ese modo y duración, badge de `NUEVO RÉCORD`, mejores marcas en `localStorage` (separadas por duración) y **editor de mira compatible con Valorant** (import/export de códigos, ajustes que existen en el juego y **biblioteca de miras guardadas** con nombre, preview, carga y borrado).
- **Gráfico de progreso por modo**: la tira de progreso queda siempre visible en el menú (debajo del modo activo) y en el resumen, con una línea fina de tinta, el último punto en el color de señal y el récord como línea punteada. Muestra puntos, precisión, aciertos y la stat propia del modo (reacción, deadzone, racha o tracking), con lectura al pasar el mouse. Guarda las últimas 40 sesiones de cada modo y duración. Desde **Ajustes → Progreso** se pueden borrar los récords, el historial y las comparaciones locales, con confirmación; no toca el grupo, la mira ni el resto de los ajustes.
- **Arena con acento del color de blancos**: cielo abierto sobre el muro trasero, fondo 100% procedural y sin texturas externas. El horizonte, la neblina, la grilla del piso, los zócalos y las tiras luminosas toman el matiz del preset elegido en Ajustes; el blanco cae en un neutro cálido y las paredes y el piso mantienen su base oscura para que los objetivos sigan legibles.
- **Audio procedural** (Web Audio API) con **cinco perfiles** elegibles en Ajustes: `Actual` (el de siempre), `Satisfactorio` (click seco; impacto con pop cristalino + ding + grave y pitch que sube con la racha), `Competitivo` (ding de headshot seco, sin cola ni melodía), `ASMR / Tacto` (clicks y tics suaves, sin tono) y `Grave` (sub-grave contundente). Incluye **volumen maestro** persistido. Los impactos son solo sonido: no hay punto azul de hit.
- **Color de los blancos**: los objetivos se pueden pintar con los 8 presets de Valorant (los mismos del color de la mira, rojo por defecto). El mismo preset tiñe el acento del menú y el de la arena (horizonte, neblina, grilla, zócalos y tiras). La urgencia de Reflejos/Dynamic Click/Angle Hold se lee por brillo y en Switching el bot activo se resalta sobre el mismo tono, así el color elegido no rompe ninguna lectura.
- **Ranking de amigos por grupo**: el rail de la derecha queda siempre visible sobre la arena y muestra la tabla de tu grupo para el modo y duración activos, con cuatro métricas ordenables —puntos, aciertos (o tracking), precisión y racha— y tu fila resaltada. Cada fila muestra los datos de la run que tiene el récord de puntos; el récord histórico de cada métrica aparece en el tooltip del número. La tabla se refresca por eventos (volver a la pestaña, cambiar de modo, terminar o pausar una ronda, cambios en otra pestaña) y con el botón **Actualizar**, sin polling. La gestión del grupo (crear, unirse, código, nombre y salir) vive en el mismo rail. Sin cuentas: un id anónimo por dispositivo + el nombre que elegís una vez, y un **código de grupo de 8 caracteres** que se comparte con un link `?g=CODE`. Redis guarda la mejor run y el récord de cada métrica por jugador.
- **Tema Grafito**: una sola superficie plana (grafito, tinta y reglas finas) para menú, rail y resumen de ronda. El acento es único y se deriva del color de blancos elegido en Ajustes: mismo matiz, apagado a un tono de planilla, así el menú acompaña al objetivo sin neón. El HUD conserva su shell oscuro.

## Requisitos

- **Node.js 18+** y npm.
- **Rust estable** con el target de WebAssembly:
  ```bash
  rustup target add wasm32-unknown-unknown
  ```
- `wasm-pack` (se instala como dependencia de desarrollo de `web/`, no hace falta instalarlo globalmente).

## Ejecutar en desarrollo

```bash
cd web
npm install
npm run dev
```

Abrí <http://localhost:5173> en **Chrome o Edge** (recomendado para raw input sin aceleración). `npm run dev` compila el WASM y luego levanta Vite.

## Compilar para producción

```bash
cd web
npm run build
```

Genera `web/dist/` con el HTML, el JS y el `.wasm` optimizado. Para probarlo:

```bash
npm run preview
```

Para regenerar únicamente el paquete WASM en `web/src/wasm/`:

```bash
npm run wasm
```

## Deploy (Vercel)

El paquete WASM de `web/src/wasm/` se commitea al repo, así Vercel no necesita
Rust. Hay dos configuraciones válidas:

**Opción actual (Root Directory = raíz del repo)**
- Dejá el Root Directory en `./`.
- Vercel usa el `vercel.json` raíz: instala `web/`, compila con `build:vercel`,
  publica `web/dist` y despliega `api/leaderboard.ts` como función serverless.
- Es la configuración que necesita el ranking de amigos.

**Opción con Root Directory = `web`**
- **Root Directory:** `web`
- **Build Command:** `npm run build:vercel` (solo `tsc + vite`, sin `wasm-pack`)
- **Output Directory:** `dist`
- Vercel usa `web/vercel.json`.
- Para que el ranking funcione hay que mover `api/leaderboard.ts` a
  `web/api/leaderboard.ts`.

Si cambiás el motor Rust, regenerá y commiteá el WASM antes de pushear:

```bash
cd web
npm run wasm
npm run build:vercel
git add src/wasm
```

### Ranking de amigos (Redis Cloud)

La tabla vive en una función serverless (`api/leaderboard.ts`) y una base Redis
(Redis Cloud Free, vía la integración de Vercel). El front estático nunca ve la
password: solo la función lee `REDIS_URL`.

1. En Vercel → **Marketplace** → **Redis Cloud** (plan Free, 30 MB) → conectalo
   al proyecto. La integración inyecta `REDIS_URL` (TCP + TLS). No hacen falta
   más variables; el endpoint sube `redis://` a `rediss://` automáticamente.
   El plan Free de Redis Cloud no se archiva ni se borra por inactividad.
2. Redeploy después de conectar la base: las variables nuevas no llegan a
   deployments viejos. Sin `REDIS_URL` la app funciona igual: la sección de
   amigos muestra el error y el resto del resumen no se toca. Para ver qué falta
   sin exponer valores: `GET /api/leaderboard?debug=1`.
3. Para probar la API en local hace falta `npx vercel dev` y un Redis local
   (`REDIS_URL=redis://127.0.0.1:6379`); `npm run dev` solo levanta Vite y
   `/api` no existe (la UI lo detecta y lo informa).

El código de grupo tiene 8 caracteres del alfabeto
`ABCDEFGHJKLMNPQRSTUVWXYZ23456789` (sin `0`, `O`, `1` ni `I`). El servidor
valida modo, duración, nombre y números con topes de sanidad, y aplica un rate
limit por IP.

> **Nota sobre trampas**: el puntaje lo calcula el motor WASM en el navegador,
> así que alguien con devtools puede enviar un número inventado. Los topes y el
> rate limit frenan el spam y los valores absurdos, pero no prueban que la ronda
> existió. Para un grupo de amigos es el trade-off asumido; validar de verdad
> requeriría replay o el motor corriendo en el servidor.

## Tests

Desde la raíz del proyecto:

```bash
cargo test
cargo check --target wasm32-unknown-unknown
```

Los tests cubren la cámara 1:1 (360°, clamp de pitch, FOV vertical), raycast rayo-esfera/rayo-AABB, oclusión de cobertura, física de counter-strafe, scoring de los modos, spawns aleatorios con separación mínima en Reflejos, altura de cabeza y no-repetición del Headhunter, layout, tamaño aparente y despeje del piso del 3×3, cap y respawn de Variety sin solapamiento en pantalla, rango vertical de Variety sin atravesar el piso, crecimiento/cap/puntos de Grow, ausencia de marcador visual en impactos, TTL de reflejos, y en Angle Hold: spawn oculto detrás del cover, disparo bloqueado por la pared, cruce visible de lado a lado, registro de reacción, penalización por completar el cruce sin disparo, respawn, lados de entrada aleatorios y aparición sin cue de audio. También cubre que Variety y Grow nunca spawnean detrás de la geometría del fondo y que mantienen la arena poblada bajo fuego sostenido, la independencia del score de tracking respecto del refresh rate, que Switching usa slots únicos a una sola profundidad y no respawnea en el slot recién limpiado, que en Switching su canal guía permanece visible hasta el próximo impacto: seguir el canal dentro de ±1,5° arma la stat de línea guía y salirse descuenta 120 pts/s sin tope (piso 0), mientras que Priority Switch conserva su trazo fino que se desvanece a los 0,25 s sin sanción, y que la duración configurable termina la ronda en el tiempo elegido y se clampa a un rango seguro. Suma además el color de los blancos: se clampa y sobrevive a los resets de ronda, junto con el tinte de los objetivos (brillo por urgencia, resaltado de Switching y trazo rojo fuera de la línea). La paleta de la arena se prueba con varios matices: el acento sigue el hue del objetivo, se mantiene oscuro para no competir con los blancos, el blanco usa el neutro cálido y los valores fuera de rango se clampean. El análisis de Ritmo se prueba con tracks de click sintéticos (120 y 90 BPM), silencio, FFT y detección de picos; la generación es determinista, espaciada, con blancos más grandes en beats suaves y con lead-in completo en cada nota (los beats demasiado cerca del inicio se descartan). El modo Ritmo se prueba de punta a punta: spawn sobre el lead, juicio Perfect/Good/OK, fallo por clic temprano o beat vencido, racha y score, y cierre sobre el reloj de la canción. También cubre el objetivo centrado de inicio (reloj congelado en 0, clics en vacío que no cuentan como tiros ni fallos, rearme tras pausa/reinicio y cancelación al cambiar el beatmap) y que borrar el beatmap con `clear_beatmap` cancela la ronda y elimina el nivel. El modo Tempo se prueba de punta a punta: objetivo inicial aleatorio congelado y clics en vacío ignorados, arranque del reloj con el primer acierto (110 pts, sin timing), grilla fija de 140 BPM con primer objetivo a los 0.12 s, ventanas Perfect/Good/OK con bonus de racha, fallos por clic fuera de ventana, objetivo vencido y clic al vacío (con piso 0), posiciones dentro de la zona con separación mínima y secuencia nueva en cada reintento, y duración 30/60 s con fin de ronda.

## Controles

| Acción | Control |
| --- | --- |
| Capturar el mouse | Click en la arena o botón **Iniciar entrenamiento** / **Reanudar** |
| Apuntar | Mouse |
| Disparar / trackear | Click izquierdo |
| Moverse lateralmente | `A` / `D` |
| Reiniciar ronda | `R` |
| Liberar mouse / menú | `Esc` |

## Modos

| Modo | Objetivo | Métricas |
| --- | --- | --- |
| **Aim // Gridshot** | 3 objetivos simultáneos en una cuadrícula 4×3, reaparecen sin repetir slot | Puntos, precisión, racha |
| **Aim // Gridshot 3×3** | 3 objetivos simultáneos en un bloque 3×3 cercano y grande (9 slots, respawn en slot libre) | Puntos, precisión, racha |
| **Aim // Headhunter** | 1 objetivo a la vez en horizontal, siempre a 1.65 m (altura de cabeza), sin repetir la misma posición | Puntos, precisión, racha |
| **Headhunter Mini** | Solo existe la cabeza (esfera chiquita de radio 0.17), sin cuerpo visible: apuntar debajo es un fallo común y el bot sigue vivo | Puntos, precisión, racha |
| **Aim // Micro-Flick** | Objetivos chicos a mayor distancia | Puntos, precisión, racha |
| **Micro Cluster** | Dos blancos diminutos en un cluster fijo; al derribar uno reaparece pegado al mismo punto para micro-ajustes | Puntos, precisión, racha |
| **Static Bots** | Pared de 24 bots pequeños a distintas profundidades; limpiá la pared entera y la sesión termina al instante | Puntos, precisión, racha |
| **Aim // Variety** | Hasta 12 objetivos a distintas distancias y tamaños, con un rango vertical amplio (desde cerca del piso hasta bien por encima de la línea de ojos); al romperlos reaparecen | Puntos, precisión, racha |
| **Aim // Grow** | Hasta 5 objetivos que aparecen chicos y crecen con el tiempo; al llegar al tope de tamaño (radio 0.32) se van sin penalizar. Más chicos = más puntos | Puntos, precisión, racha |
| **Reflejos** | Un objetivo a la vez en posición aleatoria; TTL 0.75 s y bonus por reacción rápida | Reacción promedio (ms), precisión |
| **Dynamic Click** | Un objetivo strafea, frena y se va; el click tiene que llegar dentro de la ventana activa. Si se va sin recibir el disparo, cuenta como fallo | Puntos, precisión, racha |
| **Bounce** | Bots que rebotan con gravedad dentro de la arena; derribalos en el aire y cada impacto respawnea uno nuevo | Puntos, precisión, racha |
| **Switching** | Cuatro bots en ocho slots fijos a una sola profundidad; solo el resaltado cuenta. El respawn evita el slot recién limpiado y el siguiente foco no cae en el bot nuevo. Al derribar el resaltado queda un canal visible desde el bot limpiado hasta el nuevo foco, con bordes de ±1,5° y línea central, que dura hasta el próximo impacto: seguirlo arma la línea guía % y salirse del canal cuesta 120 pts/s sin tope (piso 0), con el canal en rojo como aviso. El arranque del canal, pegado al bot recién limpiado, es zona neutra | Puntos, precisión, racha, línea guía % |
| **Priority Switch** | El layout de Switching con un reloj sobre el bot resaltado: ~1.10 s que bajan con cada foco resuelto. Si el tiempo expira, el bot escapa, cuenta como fallo, respawnea en otro slot y el foco pasa a otro bot. El reloj no corre hasta el primer acierto | Puntos, precisión, focos resueltos |
| **Tracking** | Objetivo móvil con cambios de dirección; mantener el clic sobre él | % de tiempo en objetivo, puntos |
| **Reactive Track** | Seguimiento suave con esquives, reversiones y teletransportes cortos que rompen la lectura; reaccioná al cambio, no lo anticipes | % de tiempo en objetivo, puntos |
| **A-D // Strafe** | Disparar en movimiento frenando con counter-strafe | % de tiros en deadzone, precisión |
| **Angle Hold // Hold** | Mantenés una rendija angosta (~70 px a 1080p): el enemigo espera oculto detrás de una de dos coberturas, entra desde un lado aleatorio sin aviso sonoro y cruza de lado a lado. Tenés 0.40 s (baja con cada acierto hasta 0.22 s) para dispararle antes de que llegue a la esquina opuesta; si completa el cruce, cuenta como fallo y resta puntos. Sin movimiento ni vidas; la duración la elegís en el menú | Reacción promedio (ms), apariciones, resueltas y fallos |
| **Strafe Track** | Trackeás un bot cercano y rápido (z = -8.5, radio 0.40) mientras strafeás con A/D. El score y el tiempo en objetivo solo cuentan mientras te movés: quedarte quieto con la mira encima no suma | % de tiempo en objetivo, puntos |
| **Ritmo** | Un objetivo por cada beat de la canción elegida de tu biblioteca local en IndexedDB (análisis en WASM; BPM y offset ajustables, también en pausa). Cada ronda nueva, reinicio o reintento arranca con la canción en silencio y un objetivo centrado que hay que derribar para empezar. Cada beat aparece 0.28 s antes y vence 0.22 s después; juicio por timing Perfect/Good/OK, fallo por clic fuera de tiempo o beat vencido. La ronda dura toda la canción (máx. 5 min) y el récord es por canción | Puntos, precisión, % perfectos, beats totales y errados |
| **Tempo** | Ritmo fijo silencioso de 140 BPM sin canción ni biblioteca. Cada ronda arranca con un objetivo al azar congelado que hay que derribar para empezar; ese acierto cuenta como hit normal y arranca el reloj. Los objetivos salen 0.12 s después y luego cada 60/140 s en posiciones totalmente aleatorias de la zona visible, separados al menos 2.2 m del anterior. Mismas ventanas y puntaje que Ritmo (Perfect/Good/OK, racha, fallo −25 con piso 0). Duración 30/60 s y entra al ranking de amigos | Puntos, precisión, timing promedio, % perfectos, objetivos totales y errados |

## Sensibilidad

La sensibilidad se aplica directo, sin escalado adicional: `grados_por_count = 0.07 × sens` (5142.857 counts para 360° con sens 1.0). El FOV vertical es fijo (70.5328°), así que el horizontal se mantiene en 103° a 16:9 y crece con el aspect ratio (Hor+).

Chrome/Edge entregan `movementX` en píxeles físicos sin escalar; Firefox/Safari lo entregan en CSS px escalados por `devicePixelRatio`, y la app lo normaliza automáticamente. Para raw input real (sin aceleración del sistema) usá Chrome/Edge.

## Mira (crosshair)

El editor usa el modelo de Valorant y solo permite valores que existen en el juego:

| Ajuste | Rango |
| --- | --- |
| Color | 8 presets + custom hex |
| Outlines | on/off · opacidad 0–1 · grosor 1–6 |
| Punto central | on/off · opacidad 0–1 · tamaño 1–6 |
| Inner lines | on/off · opacidad 0–1 · largo 0–20 · vertical 0–20 · grosor 0–10 · offset 0–20 · error de movimiento/disparo con multiplicador 0–3 |
| Outer lines | on/off · opacidad 0–1 · largo 0–10 · vertical 0–10 · grosor 0–10 · offset 0–40 · error de movimiento/disparo con multiplicador 0–3 |

- **Exportar** genera un código `0;P;...` canónico y lo copia al portapapeles.
- **Importar** acepta códigos de Valorant (secciones `P/A/S/NAME`): aplica la sección primaria, ignora ADS/sniper (no aplican al trainer) y clampea valores fuera de rango.
- **Mis miras** permite guardar la configuración actual con un nombre, ver una preview, cargarla o eliminarla. La biblioteca vive en `localStorage` (`aimt_crosshair_library`) y admite hasta 24 miras.
- El error de movimiento expande el gap según la velocidad; el de disparo usa un pulso breve al tirar. "Gap fijo con error" desactiva esa expansión.
- La mira activa se guarda en `localStorage` y migra automáticamente el formato viejo (`color/length/thickness/gap/dot`).

## Estructura

```
aimt/
├── api/leaderboard.ts          # Ranking de amigos (Redis sobre TCP/TLS)
├── crates/aim-engine/          # Motor Rust
│   └── src/
│       ├── camera.rs           # Cámara Valorant 1:1
│       ├── physics.rs          # Movimiento A-D, fricción, deadzone
│       ├── raycast.rs          # Rayo-esfera / rayo-AABB / LOS
│       ├── modes/              # Ejercicios, targets, scoring y HUD
│       │   ├── mod.rs          # Estado, constantes, step/snapshot
│       │   ├── spawn.rs        # Spawns y separación en pantalla
│       │   ├── targets.rs      # Vida, crecimiento y respawn
│       │   ├── shooting.rs     # Disparos, impactos y scoring
│       │   ├── tracking.rs     # Modo Tracking
│       │   ├── reactive.rs     # Modo Reactive Track
│       │   ├── beat_mode.rs    # Modo Ritmo: objetivo de inicio, spawn, juicio por timing y reloj de canción
│       │   ├── tempo_mode.rs   # Modo Tempo: 140 BPM fijo, objetivo inicial y posiciones aleatorias, juicio por timing
│       │   └── tests.rs        # Tests del motor (53)
│       ├── renderer/           # Renderer WebGL2 (glow)
│       │   ├── mod.rs          # Entrada y frame
│       │   ├── shaders.rs      # Shaders GLSL
│       │   ├── materials.rs    # Materiales y colores
│       │   ├── mesh.rs         # Geometría
│       │   └── uniforms.rs     # Uniforms por frame
│       ├── beat.rs             # Análisis de beats offline y generación determinista del nivel
│       ├── palette.rs          # Acento de la arena (horizonte, neblina, grilla, zócalos y tiras) derivado del color de blancos
│       ├── visuals.rs          # Tintes de objetivos (brillo/urgencia, highlight)
│       ├── wasm_api.rs         # API wasm-bindgen `AimEngine`
│       └── lib.rs              # Módulos públicos
├── docs/                       # Roadmap y planes de implementación
└── web/
    ├── index.html
    ├── public/                 # Logo: favicon.ico/svg, iconos PWA, manifest y robots
    ├── scripts/
    │   └── make-icons.mjs      # Regenera favicon.ico + PNG desde la geometría del logo
    ├── src/
    │   ├── main.ts             # Bootstrap, input, loop y handoff al resumen
    │   ├── input.ts            # Pointer Lock + input crudo
    │   ├── hud.ts              # HUD en vivo
    │   ├── menu.ts             # Tabs, planilla de modos y estado del menú
    │   ├── summary.ts          # Resumen, deltas y récord
    │   ├── history.ts          # Historial de sesiones por modo (localStorage)
    │   ├── progress.ts         # Tira SVG de progreso con tabs y hover
    │   ├── leaderboard.ts      # Identidad anónima, grupo y API del ranking
    │   ├── friends-panel.ts    # Tabla de amigos (rail del menú y resumen)
    │   ├── session-stats.ts    # Stats compartidas entre resumen e historial
    │   ├── storage.ts          # Bests, sesiones, sensibilidad, mira y ajustes
    │   ├── badges.ts           # Badges de mejores marcas
    │   ├── crosshair-panel.ts  # Editor de mira
    │   ├── music.ts            # Reproducción de la canción y reloj de canción
    │   ├── beat-analysis.ts    # Decodificación, downmix mono y llamada WASM de análisis
    │   ├── beat-context.ts     # Canción activa y clave de storage por canción
    │   ├── beat-library.ts     # Biblioteca local de canciones en IndexedDB (Blob, análisis y BPM)
    │   ├── beat-panel.ts       # Panel de Ritmo: biblioteca, BPM, offset editable y estado
    │   ├── audio.ts            # Motor de SFX: contexto, volumen y scheduling
    │   ├── audio-settings.ts   # Tarjetas de perfil, volumen y preview
    │   ├── sfx-profiles.ts     # Voces de cada perfil de sonido
    │   ├── sound-profiles.ts   # Lista de perfiles (fuente única)
    │   ├── target-color.ts     # Swatches de color de los blancos
    │   ├── crosshair.ts        # Renderer de la mira
    │   ├── valorantCrosshair.ts # Modelo, límites, parser y serializer de códigos
    │   ├── types.ts            # Tipos compartidos (HUD, tick)
    │   ├── labels.ts           # Nombres, categorías y descripciones de modos
    │   ├── dom.ts              # Helpers de DOM
    │   ├── style.css           # Entry con `@import`
    │   ├── styles/             # base, hud, menu, friends, progress y summary
    │   └── wasm/               # Generado por `npm run wasm`
    └── package.json
```

## Notas

- El cronómetro y las estadísticas arrancan con el primer impacto: antes de eso podés disparar sin penalización y el reloj sigue en la duración elegida. En Ritmo, antes de derribar el objetivo centrado de inicio la canción no suena, el reloj de la canción queda en 0 y los clics en el vacío se ignoran por completo (no son tiros ni fallos). En Tempo, antes de derribar el objetivo inicial aleatorio el reloj queda en 0 y los clics en el vacío también se ignoran; el primer acierto arranca la ronda y cuenta como hit (110 pts).
- Al terminar una ronda el pointer lock se retiene 320 ms y una guarda de 500 ms absorbe los clics residuales, así el spam de disparos no cae en “Reiniciar” ni reinicia sin querer. “Reiniciar” ya no está en el footer: sigue disponible con `R` y con el botón “Reiniciar” del resumen.
- El resumen compara cada métrica contra la última sesión guardada de ese modo y duración; la primera vez muestra `-` y el badge `NUEVO RÉCORD` aparece solo si superás tu mejor marca de esa duración.
- `docs/ROADMAP.md` concentra el backlog de polish; `docs/implementation_plan.md` y `docs/implementation_view_plan.md` son las notas de diseño originales.
- El ranking no usa cuentas: `aimt_player_id` es un UUID aleatorio del dispositivo, `aimt_player_name` el nombre elegido y `aimt_group` el código activo. El grupo se comparte con el link `?g=CODE` o dictando el código; salir del grupo y crear otro genera un código nuevo.
- El color de blancos se guarda como índice de la lista de presets en `aimt_target_color` (sin valor guardado se usa el rojo, último preset); el acento del menú se deriva de ese mismo preset en `target-color.ts` y el de la arena en `crates/aim-engine/src/palette.rs` (sin guardar un tono aparte). El motor recibe el color con `set_target_color` y el renderer deriva horizonte, neblina, grilla, zócalos y tiras en cada frame, así que el cambio se ve en vivo en el menú y en partida.
- El logo existe en dos formas: la marca inline del header (`web/index.html`, con el rombo en el acento activo) y el badge de `web/public/favicon.svg`. Si cambia la geometría, corré `npm run icons` para regenerar `favicon.ico` (16/32/48), `apple-touch-icon.png` y los iconos PWA: el script los dibuja desde la misma grilla de 32 unidades, sin dependencias.
- El gráfico de progreso guarda las últimas 40 sesiones de cada modo en `localStorage` (`aimt_history`); no sale del navegador. En Ritmo, los récords (`aimt_best_scores`), el historial (`aimt_history`) y las últimas sesiones (`aimt_last_sessions`) se indexan como `beat:<id de la canción>` (el id es un hash FNV del nombre, tamaño, último cambio y duración del archivo), así cada canción tiene su propio récord y comparación.
- La biblioteca de Ritmo vive en IndexedDB (`aimt_beat_library`, store `songs` con `keyPath: "id"`): cada registro guarda el `Blob` original del audio, nombre, tamaño, último cambio, duración de ronda (tope 300 s), BPM detectado, BPM usado (con posible corrección manual), los `Float32Array` de tiempos y fuerzas de los beats, y la fecha de guardado (ordena la lista). La canción activa se recuerda en `localStorage` (`aimt_beat_last_song`); al cargar la página se intenta reactivar esa canción y, si no está, la primera de la biblioteca. Volver a agregar el mismo archivo conserva el BPM corregido y reemplaza el registro; quitar la canción activa borra el beatmap del motor, cancela la ronda y activa la primera restante si hay alguna. Si una canción no se puede decodificar, se informa el error y no se pisa la canción ni la ronda anterior.
- El offset de sincronía de Ritmo se guarda global en `localStorage` (`aimt_beat_offset_ms`, paso de 5 ms, rango ±200 ms) y se aplica a cualquier canción activa; el BPM corregido se guarda por canción en IndexedDB. Ambos se aplican regenerando el beatmap del motor sin volver a analizar el audio (y si hay una ronda pausada, la cancelan). El audio se decodifica con `decodeAudioData`, se pasa a mono y se analizan los primeros 300 s. La reproducción usa el `AudioContext` compartido del motor de SFX (ganancia 0.8) y el reloj de canción descuenta la latencia de salida reportada por el dispositivo.
- La pestaña activa y el modo se recuerdan por separado: `aimt_last_mode` guarda el modo real (incluido `beat`) y `aimt_last_exercise_mode` el último ejercicio no-Ritmo (por defecto `aim_grid`), que se restaura al entrar a Ejercicios desde Ritmo. Si `aimt_last_mode` es `beat`, la app abre directamente en la pestaña Ritmo.
- Los tests de Rust son 74 (incluye 8 de `beat.rs`, 4 de `palette.rs`, 5 de integración del modo Ritmo y 5 de Tempo) y se corren con `cargo test`; después de tocar el motor hay que regenerar el WASM.
- `web/src/wasm/` es generado por `wasm-pack` y se versiona para que Vercel no necesite Rust; después de tocar el motor hay que regenerarlo con `npm run wasm` y commitearlo.
- Si editás Rust con `npm run dev` ya corriendo, Vite no recompila el WASM: reiniciá el dev server (o corré `npm run wasm`) para ver los cambios.
- Si la sensación no coincide con Valorant, revisá que la sens del input sea la misma, que no haya zoom de página y usá Chrome/Edge.
