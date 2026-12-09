import { byId } from "./dom";
import { loadTargetColorIndex, saveTargetColorIndex } from "./storage";
import { PRESET_COLORS } from "./valorantCrosshair";
import type { AimEngine } from "./wasm/aim_engine";

/** Accent tone: same hue as the targets, muted down to a sheet-ink tone. */
const ACCENT_SATURATION = 0.55;
const ACCENT_LIGHTNESS = 0.62;
/** White has no hue, so it maps to a warm sand instead of pure ink. */
const WHITE_ACCENT = "#cfc7b8";

function hexToRgb(hex: string): [number, number, number] {
  const value = Number.parseInt(hex.replace("#", ""), 16);
  return [
    ((value >> 16) & 0xff) / 255,
    ((value >> 8) & 0xff) / 255,
    (value & 0xff) / 255,
  ];
}

function hslToHex(hue: number, saturation: number, lightness: number): string {
  const chroma = (1 - Math.abs(2 * lightness - 1)) * saturation;
  const sector = (((hue % 360) + 360) % 360) / 60;
  const second = chroma * (1 - Math.abs((sector % 2) - 1));
  let r = 0;
  let g = 0;
  let b = 0;
  if (sector < 1) {
    r = chroma;
    g = second;
  } else if (sector < 2) {
    r = second;
    g = chroma;
  } else if (sector < 3) {
    g = chroma;
    b = second;
  } else if (sector < 4) {
    g = second;
    b = chroma;
  } else if (sector < 5) {
    r = second;
    b = chroma;
  } else {
    r = chroma;
    b = second;
  }
  const match = lightness - chroma / 2;
  const channel = (value: number): string =>
    Math.round(Math.min(1, Math.max(0, value + match)) * 255)
      .toString(16)
      .padStart(2, "0");
  return `#${channel(r)}${channel(g)}${channel(b)}`;
}

/**
 * Derives the UI accent from a target preset: keeps the hue the player picked
 * and mutes it so it can live on small labels without glowing.
 */
export function accentForTarget(hex: string): string {
  const [r, g, b] = hexToRgb(hex);
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const delta = max - min;
  if (delta < 1e-6) return WHITE_ACCENT;

  let hue: number;
  if (max === r) hue = 60 * (((g - b) / delta) % 6);
  else if (max === g) hue = 60 * ((b - r) / delta + 2);
  else hue = 60 * ((r - g) / delta + 4);
  if (hue < 0) hue += 360;

  return hslToHex(hue, ACCENT_SATURATION, ACCENT_LIGHTNESS);
}

/** Pushes the derived tone into the shared sheet tokens (menu + summary). */
function applyAccent(hex: string): void {
  const root = document.documentElement;
  root.style.setProperty("--m-accent", accentForTarget(hex));
  root.style.setProperty("--m-on-accent", "#0b0b0b");
}

/**
 * Builds the target-colour swatches from Valorant's own preset list, so the
 * arena, the crosshair editor and the menu accent can never drift apart. The
 * selection is persisted and pushed straight into the engine.
 */
export function setupTargetColor(engine: AimEngine): void {
  const grid = byId<HTMLElement>("target-colors");
  const buttons: HTMLButtonElement[] = [];

  function apply(index: number): void {
    const preset = PRESET_COLORS[index] ?? PRESET_COLORS[0];
    const [r, g, b] = hexToRgb(preset.hex);
    engine.set_target_color(r, g, b);
    saveTargetColorIndex(index);
    applyAccent(preset.hex);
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
