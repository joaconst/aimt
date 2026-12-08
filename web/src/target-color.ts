import { byId } from "./dom";
import { loadTargetColorIndex, saveTargetColorIndex } from "./storage";
import { PRESET_COLORS } from "./valorantCrosshair";
import type { AimEngine } from "./wasm/aim_engine";

function hexToRgb(hex: string): [number, number, number] {
  const value = Number.parseInt(hex.replace("#", ""), 16);
  return [
    ((value >> 16) & 0xff) / 255,
    ((value >> 8) & 0xff) / 255,
    (value & 0xff) / 255,
  ];
}

/**
 * Builds the target-colour swatches from Valorant's own preset list, so the
 * arena and the crosshair editor can never drift apart. The selection is
 * persisted and pushed straight into the engine.
 */
export function setupTargetColor(engine: AimEngine): void {
  const grid = byId<HTMLElement>("target-colors");
  const buttons: HTMLButtonElement[] = [];

  function apply(index: number): void {
    const preset = PRESET_COLORS[index] ?? PRESET_COLORS[0];
    const [r, g, b] = hexToRgb(preset.hex);
    engine.set_target_color(r, g, b);
    saveTargetColorIndex(index);
    for (const btn of buttons) {
      const active = Number(btn.dataset.colorIndex) === index;
      btn.classList.toggle("active", active);
      btn.setAttribute("aria-pressed", String(active));
    }
  }

  grid.textContent = "";
  PRESET_COLORS.forEach((preset, index) => {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "target-swatch";
    btn.dataset.colorIndex = String(index);
    btn.style.setProperty("--swatch", preset.hex);
    btn.title = preset.name;
    btn.setAttribute("aria-label", `Blancos ${preset.name}`);
    btn.setAttribute("aria-pressed", "false");
    btn.addEventListener("click", () => apply(index));
    grid.append(btn);
    buttons.push(btn);
  });

  apply(loadTargetColorIndex());
}
