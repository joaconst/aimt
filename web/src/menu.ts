import { byId } from "./dom";
import { isTrackingMode, MODE_LABELS } from "./labels";
import type { HudSnapshot } from "./types";
import type { AimEngine } from "./wasm/aim_engine";

/** Wires the Ejercicios / Ritmo / Mira / Ajustes tabs and selects one panel. */
export function setupMenuTabs(
  initialTab = "modes",
  onSelect?: (target: string) => void
): void {
  const tabButtons = Array.from(
    document.querySelectorAll<HTMLButtonElement>(".menu-tab[data-tab-target]")
  );
  const tabPanels: Record<string, HTMLElement> = {
    modes: byId<HTMLElement>("tab-modes"),
    beat: byId<HTMLElement>("tab-beat"),
    crosshair: byId<HTMLElement>("tab-crosshair"),
    settings: byId<HTMLElement>("tab-settings"),
  };

  function selectTab(target: string): void {
    for (const btn of tabButtons) {
      const selected = btn.dataset.tabTarget === target;
      btn.classList.toggle("active", selected);
      btn.setAttribute("aria-selected", String(selected));
    }
    for (const [name, panel] of Object.entries(tabPanels)) {
      panel.classList.toggle("hidden", name !== target);
    }
    onSelect?.(target);
  }

  for (const btn of tabButtons) {
    btn.addEventListener("click", () => selectTab(btn.dataset.tabTarget || "modes"));
  }
  selectTab(tabPanels[initialTab] ? initialTab : "modes");
}

/** Reflects the live round into the menu: pause banner + primary CTA. */
export function createMenuSync(engine: AimEngine): () => void {
  const menuOverlay = byId<HTMLElement>("menu-overlay");
  const pauseBanner = byId<HTMLElement>("pause-banner");
  const pauseModeName = byId<HTMLElement>("pause-mode-name");
  const pauseTime = byId<HTMLElement>("pause-time");
  const pauseScore = byId<HTMLElement>("pause-score");
  const pauseAcc = byId<HTMLElement>("pause-acc");
  const pauseHitsLabel = byId<HTMLElement>("pause-hits-label");
  const pauseHits = byId<HTMLElement>("pause-hits");
  const pauseStreak = byId<HTMLElement>("pause-streak");
  const playBtn = byId<HTMLButtonElement>("play-btn");
  const stageActionHint = byId<HTMLElement>("stage-action-hint");

  return function syncMenuState(): void {
    const hud = engine.get_hud_state() as HudSnapshot;
    const paused = hud.active && !hud.finished;
    menuOverlay.dataset.menuState = paused ? "paused" : "idle";
    pauseBanner.classList.toggle("hidden", !paused);
    if (paused) {
      pauseModeName.textContent = MODE_LABELS[hud.mode] || hud.mode;
      pauseTime.textContent = `${hud.time_remaining.toFixed(1)}s`;
      pauseScore.textContent = String(hud.score);
      pauseAcc.textContent = `${hud.accuracy_pct.toFixed(0)}%`;
      if (isTrackingMode(hud.mode)) {
        pauseHitsLabel.textContent = "EN OBJETIVO";
        pauseHits.textContent = `${hud.tracking_pct.toFixed(0)}%`;
      } else {
        pauseHitsLabel.textContent = "ACIERTOS";
        pauseHits.textContent = `${hud.hits} / ${hud.shots}`;
      }
      pauseStreak.textContent = String(hud.streak);
    }
    if (paused) {
      playBtn.textContent = "Reanudar";
      stageActionHint.textContent = "Click en la arena para reanudar";
    } else if (hud.mode === "beat" && !engine.has_beatmap()) {
      // Rhythm needs a song before the round can start.
      playBtn.textContent = "Agregar canción para empezar";
      stageActionHint.textContent = "Agregá una canción para comenzar";
    } else {
      playBtn.textContent = "Iniciar entrenamiento";
      stageActionHint.textContent = "Click en la arena para comenzar";
    }
  };
}
