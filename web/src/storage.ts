import {
  DEFAULT_CROSSHAIR,
  normalizeCrosshair,
  type ValorantCrosshair,
} from "./valorantCrosshair";

const STORAGE_SENS = "aimt_valorant_sens";
const STORAGE_BESTS = "aimt_best_scores";
const STORAGE_LAST = "aimt_last_sessions";
const STORAGE_CH = "aimt_crosshair";
const STORAGE_DURATION = "aimt_session_duration";

/** Round lengths offered by the menu. */
export const SESSION_DURATIONS = [30, 60] as const;
export type SessionDuration = (typeof SESSION_DURATIONS)[number];

export function loadDuration(): SessionDuration {
  const value = Number(localStorage.getItem(STORAGE_DURATION));
  return value === 30 ? 30 : 60;
}

export function saveDuration(value: SessionDuration): void {
  localStorage.setItem(STORAGE_DURATION, String(value));
}

/**
 * Storage key for a mode at a given duration. 60 s keeps the original mode
 * key so records saved before the selector existed remain valid.
 */
export function sessionKey(mode: string, duration: number): string {
  const seconds = Math.round(duration);
  return seconds === 60 ? mode : `${mode}@${seconds}`;
}

export function loadSensitivity(): number | null {
  const value = Number(localStorage.getItem(STORAGE_SENS));
  return Number.isFinite(value) && value >= 0.01 ? value : null;
}

export function saveSensitivity(value: number): void {
  localStorage.setItem(STORAGE_SENS, String(value));
}

export function loadBests(): Record<string, number> {
  try {
    return JSON.parse(localStorage.getItem(STORAGE_BESTS) || "{}");
  } catch {
    return {};
  }
}

export function saveBest(mode: string, score: number, duration = 60): void {
  const bests = loadBests();
  const key = sessionKey(mode, duration);
  if (score > (bests[key] ?? 0)) {
    bests[key] = score;
    localStorage.setItem(STORAGE_BESTS, JSON.stringify(bests));
  }
}

/** Snapshot of the numbers shown in the round summary, per mode. */
export interface SessionStats {
  score: number;
  accuracy: number;
  /** Hits, or tracking-on-target percentage for the Tracking mode. */
  hits: number;
  /** Reaction ms / deadzone shots / best streak, depending on the mode. */
  extra: number | null;
}

export function loadLastSessions(): Record<string, SessionStats> {
  try {
    const raw = JSON.parse(localStorage.getItem(STORAGE_LAST) || "{}");
    return raw && typeof raw === "object" ? (raw as Record<string, SessionStats>) : {};
  } catch {
    return {};
  }
}

export function saveLastSession(mode: string, stats: SessionStats, duration = 60): void {
  const all = loadLastSessions();
  all[sessionKey(mode, duration)] = stats;
  try {
    localStorage.setItem(STORAGE_LAST, JSON.stringify(all));
  } catch {
    // Private mode or quota: deltas are a nice-to-have, never block the round.
  }
}

export function loadCrosshair(): ValorantCrosshair {
  try {
    const raw = localStorage.getItem(STORAGE_CH);
    if (raw) return normalizeCrosshair(JSON.parse(raw));
  } catch {
    // ignore malformed storage
  }
  return normalizeCrosshair(DEFAULT_CROSSHAIR);
}

export function saveCrosshair(config: ValorantCrosshair): void {
  localStorage.setItem(STORAGE_CH, JSON.stringify(config));
}
