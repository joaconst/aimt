import { isTrackingMode } from "./labels";
import type { HudSnapshot } from "./types";

const int = (value: number): string => String(Math.round(value));
const pct = (value: number): string => `${value.toFixed(1)}%`;
const ms = (value: number): string => `${Math.round(value)} ms`;

/** Describes a mode-specific stat: label, formatter and whether lower is better. */
export interface StatDescriptor {
  /** Full label used in the summary and chart tooltips. */
  label: string;
  /** Short label used by chart tabs. */
  short: string;
  format: (value: number) => string;
  /** True when a smaller number is an improvement (e.g. reaction time). */
  lowerIsBetter: boolean;
}

/** The fourth stat shown for a mode: reaction, deadzone shots or best streak. */
export function extraStat(mode: string): StatDescriptor {
  if (mode === "reflex" || mode === "hold") {
    return {
      label: "Reacción promedio",
      short: "Reacción",
      format: ms,
      lowerIsBetter: true,
    };
  }
  if (mode === "ad_strafe") {
    return {
      label: "Tiros en Deadzone",
      short: "Deadzone",
      format: pct,
      lowerIsBetter: false,
    };
  }
  if (mode === "priority_switch") {
    return {
      label: "Focos resueltos",
      short: "Focos",
      format: int,
      lowerIsBetter: false,
    };
  }
  if (mode === "beat" || mode === "tempo") {
    return {
      label: "Timing promedio",
      short: "Timing",
      format: ms,
      lowerIsBetter: true,
    };
  }
  return {
    label: "Mejor racha",
    short: "Racha",
    format: int,
    lowerIsBetter: false,
  };
}

/** Current value of the mode's fourth stat, or null when it was not measured. */
export function extraValue(hud: HudSnapshot): number | null {
  if (hud.mode === "reflex" || hud.mode === "hold") {
    return hud.avg_reaction_ms > 0 ? hud.avg_reaction_ms : null;
  }
  if (hud.mode === "ad_strafe") {
    return hud.counter_strafe_pct;
  }
  if (hud.mode === "priority_switch") {
    return hud.peek_wins;
  }
  if (hud.mode === "beat" || hud.mode === "tempo") {
    return hud.beat_notes_hit > 0 ? hud.beat_avg_timing_ms : null;
  }
  return hud.best_streak;
}

/** Hits, or tracking-on-target percentage for the tracking modes. */
export function hitsValue(hud: HudSnapshot): number {
  return isTrackingMode(hud.mode) ? hud.tracking_pct : hud.hits;
}

export function hitsFormat(mode: string): (value: number) => string {
  return isTrackingMode(mode) ? pct : int;
}

export function hitsLabel(mode: string): string {
  return isTrackingMode(mode) ? "Tracking" : "Aciertos";
}
