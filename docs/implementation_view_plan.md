# Plan de Rediseño Visual — Menú Principal y Menú de Pausa (AIMT)

## Goal Description
Rediseñar únicamente la capa visual del **menú principal** y del **menú de pausa** (`#menu-overlay`) de **AIMT** en `web/index.html`, `web/src/style.css` y con soporte mínimo puramente visual en `web/src/main.ts`, aplicando los criterios de las skills de diseño (`design-taste-frontend`, `frontend-design`, `impeccable`, `ui-ux-pro-max`) sin modificar **ninguna** funcionalidad del motor en Rust/WASM/WebGL2, controles de entrada, sensibilidad, mira, audio, HUD in-game ni modal de resumen post-ronda.

### Problemas visuales del diseño actual
1. **Identidad y copy innecesario**: Presenta un eyebrow badge técnico (`RUST + WASM + WEBGL2`), título partido (`AIMT VALORANT 1:1`), subtítulo técnico con código inline (`Sensibilidad exacta (0.07°/count)...`) y etiquetas repetidas (`Valorant`, `103° FOV`, prefijos `//` en títulos).
2. **Modal centrado genérico con blur**: El panel flotante de `900px` con `backdrop-filter: blur(8px)` y sombra pesada tapa el centro de la pantalla, ocultando tanto la arena 3D en vivo (`#arena-canvas`) como la mira real (`#crosshair`) en el centro del viewport justo cuando el usuario intenta configurarla.
3. **Scroll largo y jerarquía plana**: Apila 10 tarjetas idénticas redondeadas sobre 31 controles de mira dentro de un contenedor scrolleable, empujando el botón principal de acción hacia abajo.
4. **Sin diferenciación visual entre Menú Principal y Menú de Pausa**: Al presionar `ESC` en medio de una ronda, aparece exactamente el mismo menú sin indicar que hay una ronda en pausa ni mostrar el estado actual.

---

## User Review Required

> [!IMPORTANT]
> **Cambios de copy solicitados**: Se eliminarán por completo de la interfaz visible y del `<title>`:
> - `RUST + WASM + WEBGL2` (y `Rust WASM` del `<title>`)
> - `VALORANT 1:1` (y referencias a `Valorant` en el título, sensibilidad y editor de mira)
> - `Sensibilidad exacta (0.07°/count), FOV horizontal 103° (16:9) y captura cruda de alta frecuencia.`
> - Badge `103° FOV` y nota `Valor directo 1:1 sin escalado adicional`

> [!NOTE]
> **Arquitectura espacial propuesta (Consola lateral + Arena viva)**:
> En desktop (`> 960px`), en lugar de un modal centrado que tapa toda la arena y la mira, `#menu-overlay` se anclará a la **izquierda** (`width: min(520px, 44vw)`, altura completa `100vh`) dejando la mitad derecha de la pantalla **completamente abierta y sin blur**.
> - Permite ver en tiempo real la **arena WebGL2** y la **mira real centrada (`50%, 50%`)** mientras ajustás cualquier slider o importás un código.
> - Como la arena derecha queda libre, hacer click directamente en la arena sigue bloqueando el mouse e iniciando/reanudando al instante (usando el listener ya existente en `input.ts`).
> - En pantallas medianas/chicas (`<= 960px`), la consola ocupa el ancho completo de forma responsive sin desbordes.

## Open Questions
1. **Diferenciación visual del Menú de Pausa**: Cuando presionás `ESC` en mitad de una ronda (`active === true && !finished`), propongo mostrar una franja superior compacta de **Pausa** (indicador `En pausa`, modo actual, tiempo restante, puntos, precisión y CTA primario `Reanudar`) manteniendo las pestañas de Ejercicios / Mira / Sensibilidad accesibles debajo. ¿Preferís esto o un menú de pausa más minimalista que oculte la lista de modos hasta tocar un botón de configuración?
2. **Modal de resultados (`#summary-modal`)**: Siguiendo tu pedido (*"solo lo visual del menu principal y el menu de pausa"*), `#summary-modal` ("Ronda completada"), `#hud`, `#strafe-hud` y `#lock-hint` se mantendrán intactos. ¿Confirmás dejar `#summary-modal` sin cambios?

---

## Proposed Changes

### Dirección Visual y Sistema de Tokens
Siguiendo `design-taste-frontend` (*Data Terminal* / *True-Black Flat*), `frontend-design` e `impeccable`:
- **Tipografía**: `Public Sans` (pesos `400`, `500`, `600`, `700`) con `font-variant-numeric: tabular-nums` en puntajes, sensibilidad, tiempos y valores de sliders. Sin monospace en etiquetas de UI (solo en `#ch-code` si aplica como código de mira), sin `ALL CAPS` decorativos con tracking exagerado, sin prefijos `//`.
- **Paleta armonizada con la arena WebGL2** (`renderer.rs` usa cielo `#04070c`–`#0c202b` y borde `#00a896`):
  - `--menu-bg`: `#0b0e14` (consola sólida, sin glass/blur)
  - `--menu-surface`: `#111620` (superficie de inputs y grupo activo)
  - `--menu-surface-active`: `#171d2a` (fila de modo seleccionada)
  - `--menu-border`: `#1e2634` (divisores de `1px` limpios, sin sombras en reposo)
  - `--menu-ink`: `#f1f5f9` (texto principal, contraste > 13:1)
  - `--menu-muted`: `#8e9bad` (texto secundario con contraste >= 4.5:1)
  - `--menu-accent`: `#ff4655` (único color de acento: CTA principal y línea izquierda/inferior de selección de `2px`)
  - `--menu-ok`: `#2dd4bf` (teal alineado al horizonte de la arena para estados de confirmación)
- **Geometría**: Bordes rectos arquitectónicos en la consola (`0px` en el panel anclado, `4px` uniforme en botones, inputs y filas), sin gradientes, sin brillos/glows y sin tarjetas SaaS repetitivas.

---

### Web UI Structure (`web/`)

#### [MODIFY] [index.html](file:///C:/Users/const/OneDrive/Documentos/ANTIGRAVITY/aimt/web/index.html)
- Actualizar `<title>` a `AIMT`.
- Cargar `Public Sans` desde Google Fonts en `<head>`.
- Reestructurar `#menu-overlay` en una consola lateral limpia (`.menu-shell`) manteniendo **todos los `id`, `data-mode`, `data-best`, `type`, `min`, `max`, `step` y atributos funcionales intactos**:
  - **Cabecera fija (`.menu-header`)**:
    - Título `AIMT` (un solo estilo y color, sin tag superior ni subtítulo técnico).
    - Control compacto de `Sensibilidad` (`#sens-input`) integrado en la cabecera.
  - **Franja contextual de Pausa (`.pause-banner`, visible solo cuando `data-menu-state="paused"`)**:
    - Muestra estado `En pausa`, nombre del modo activo y telemetría de la ronda actual (`Tiempo`, `Puntos`, `Precisión`).
  - **Navegación por pestañas (`.menu-tabs`)**:
    - Pestaña `Ejercicios` (activa por defecto) y pestaña `Mira`, con indicador inferior de `2px` en `--menu-accent` para evitar el scroll largo mezclando modos y 31 sliders.
  - **Panel `Ejercicios` (`#tab-modes`)**:
    - Toggle `#counter-strafe-toggle` con etiqueta clara (`Counter-Strafe en A-D y Peeking`).
    - `#mode-grid` rediseñado como lista/tabla estructurada de filas compactas de 2 columnas o 1 columna densa (título limpio sin `//`, descripción concisa en 1 línea y `[data-best]` alineado a la derecha en `tabular-nums`, sin look de tarjetas genéricas).
  - **Panel `Mira` (`#tab-crosshair`)**:
    - Mantiene todos los controles (`#ch-code`, `#ch-import`, `#ch-export`, `#ch-reset`, `#ch-status`, `Base`, `Inner lines`, `Outer lines`) organizados en filas limpias y colapsables, mientras la mira real permanece visible sobre la arena a la derecha.
  - **Pie fijo (`.menu-footer`)**:
    - Botón primario `#play-btn` (`Iniciar` en menú principal / `Reanudar` en pausa) y botón secundario `#reset-btn` (`Reiniciar ronda`), más referencia discreta de atajos (`R reiniciar · ESC menú`).
- Mantener `#hud`, `#strafe-hud`, `#lock-hint`, `#crosshair`, `#arena-canvas` y `#summary-modal` sin alteraciones funcionales.

#### [MODIFY] [style.css](file:///C:/Users/const/OneDrive/Documentos/ANTIGRAVITY/aimt/web/src/style.css)
- Aislar el layout del resumen post-ronda (`#summary-modal`) para que conserve su presentación centrada original sin verse afectado por el nuevo diseño anclado de `#menu-overlay`.
- Definir los tokens y estilos de `.menu-shell`, `.menu-header`, `.pause-banner`, `.menu-tabs`, `.mode-grid` / `.mode-card` (estilo ledger/selector táctico plano con barra de selección de `2px`), `.crosshair-bar` y `.menu-footer`.
- Configurar `#menu-overlay { pointer-events: none; }` y `.menu-shell { pointer-events: auto; }` para que la mitad derecha de la pantalla muestre la arena WebGL2 sin blur y responda al click directo en el canvas.
- Agregar soporte `prefers-reduced-motion: reduce` y layout responsive en `<= 960px` (consola a ancho completo, manteniendo visibilidad y accesibilidad táctil de >= 44px en botones principales).

#### [MODIFY] [main.ts](file:///C:/Users/const/OneDrive/Documentos/ANTIGRAVITY/aimt/web/src/main.ts)
- **Cero cambios de lógica de juego, física, input, audio o WASM**.
- Únicamente agregar soporte de presentación para el menú:
  - Limpiar `MODE_LABELS` (quitando los `//` decorativos para coincidir con el menú).
  - Manejo visual de las 2 pestañas (`Ejercicios` / `Mira`) mediante `hidden` / `aria-selected`.
  - Función `syncMenuState()` que consulta el método ya existente `engine.get_hud_state()` al desbloquear el puntero o reiniciar la ronda, actualizando `menuOverlay.dataset.menuState` (`"idle"` vs `"paused"`), las cifras de la franja de pausa (`Tiempo`, `Puntos`, `Precisión`) y el texto de `#play-btn` (`Iniciar entrenamiento` vs `Reanudar`).

---

## Verification Plan

### Automated Tests & Checks
1. **Type-check y build de producción** (sin recompilar Rust/WASM ya que no se modifica `crates/`):
   ```powershell
   Set-Location "C:\Users\const\OneDrive\Documentos\ANTIGRAVITY\aimt\web"
   npx tsc --noEmit && npx vite build
   ```
2. **Auditoría automatizada de UI (`design-taste-frontend` + `impeccable`) sobre `vite preview`**:
   - Levantar `npx vite preview --port 4173` y correr `lint.mjs`, `inspect.mjs --app` (resoluciones `1440`, `768`, `390`) e `impeccable detect --json web/index.html web/src/style.css`.
   - Inspeccionar visualmente todas las capturas generadas (pestaña `Ejercicios`, pestaña `Mira`, estado `Pausa`, desktop y móvil) para confirmar contraste, cero desbordes y visibilidad real de la arena y la mira.

### Manual Verification
1. Abrir la app en el navegador, verificar que **no aparecen** los textos eliminados (`RUST + WASM + WEBGL2`, `VALORANT 1:1`, `Sensibilidad exacta...`).
2. Cambiar sensibilidad, seleccionar distintos modos y editar parámetros / importar código de mira comprobando que la mira centrada se actualiza en vivo sobre la arena derecha.
3. Hacer click en la arena o en el botón primario para entrar a jugar, disparar y presionar `ESC` para verificar que el **Menú de Pausa** muestra correctamente el estado pausado, reanuda con el botón o click en la arena, y reinicia con `Reiniciar ronda`.
4. Completar o probar el flujo hasta `#summary-modal` y confirmar que el HUD y la funcionalidad del juego permanecen intactos.
