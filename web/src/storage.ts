import { beatStorageKey } from "./beat-context";
import { MODE_META } from "./labels";
import { isSoundProfile, type SoundProfile } from "./sound-profiles";
import {
  DEFAULT_CROSSHAIR,
  normalizeCrosshair,
  PRESET_COLORS,
  type ValorantCrosshair,
} from "./valorantCrosshair";

const STORAGE_SENS = "aimt_valorant_sens";
const STORAGE_BESTS = "aimt_best_scores";
const STORAGE_LAST = "aimt_last_sessions";
const STORAGE_CH = "aimt_crosshair";
const STORAGE_CH_LIBRARY = "aimt_crosshair_library";
const STORAGE_DURATION = "aimt_session_duration";
const STORAGE_MODE = "aimt_last_mode";
const STORAGE_EXERCISE_MODE = "aimt_last_exercise_mode";
const STORAGE_SOUND_PROFILE = "aimt_sound_profile";
const STORAGE_VOLUME = "aimt_volume";
const STORAGE_TARGET_COLOR = "aimt_target_color";

/** Hard cap for the named crosshair library. */
export const MAX_SAVED_CROSSHAIRS = 24;

export interface SavedCrosshair {
  id: string;
  name: string;
  config: ValorantCrosshair;
  savedAt: number;
}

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

/** Last exercise selected in the menu; falls back to Gridshot. */
export function loadLastMode(): string {
  try {
    const raw = localStorage.getItem(STORAGE_MODE);
    return raw && Object.hasOwn(MODE_META, raw) ? raw : "aim_grid";
  } catch {
    return "aim_grid";
  }
}

export function saveLastMode(mode: string): void {
  if (!Object.hasOwn(MODE_META, mode)) return;
  try {
    localStorage.setItem(STORAGE_MODE, mode);
  } catch {
    // Private mode or quota: the menu still works, it just won't remember.
  }
}

/**
 * Last non-rhythm exercise selected. The Ritmo tab restores this when the
 * player returns to Ejercicios, and boot keeps it behind the beat mode.
 */
export function loadLastExerciseMode(): string {
  try {
    const raw = localStorage.getItem(STORAGE_EXERCISE_MODE);
    return raw && raw !== "beat" && Object.hasOwn(MODE_META, raw) ? raw : "aim_grid";
  } catch {
    return "aim_grid";
  }
}

export function saveLastExerciseMode(mode: string): void {
  if (!Object.hasOwn(MODE_META, mode) || mode === "beat") return;
  try {
    localStorage.setItem(STORAGE_EXERCISE_MODE, mode);
  } catch {
    // Private mode or quota: the menu still works, it just won't remember.
  }
}

/** SFX personalities offered in the settings tab. */
export function loadSoundProfile(): SoundProfile {
  const raw = localStorage.getItem(STORAGE_SOUND_PROFILE);
  return isSoundProfile(raw) ? raw : "classic";
}

export function saveSoundProfile(value: SoundProfile): void {
  localStorage.setItem(STORAGE_SOUND_PROFILE, value);
}

export const DEFAULT_VOLUME = 100;

/** Master volume as a 0–100 integer. */
export function loadVolume(): number {
  const raw = localStorage.getItem(STORAGE_VOLUME);
  if (raw === null) return DEFAULT_VOLUME;
  const value = Math.round(Number(raw));
  if (!Number.isFinite(value)) return DEFAULT_VOLUME;
  return Math.min(100, Math.max(0, value));
}

export function saveVolume(value: number): void {
  localStorage.setItem(STORAGE_VOLUME, String(Math.min(100, Math.max(0, Math.round(value)))));
}

/** Index into `PRESET_COLORS`; the last entry is the classic red. */
export const DEFAULT_TARGET_COLOR_INDEX = PRESET_COLORS.length - 1;

export function loadTargetColorIndex(): number {
  // `Number(null)` is 0 (white): check for a missing value so an untouched
  // profile falls back to the classic red, as DEFAULT_TARGET_COLOR_INDEX says.
  const raw = localStorage.getItem(STORAGE_TARGET_COLOR);
  if (raw === null || raw.trim() === "") return DEFAULT_TARGET_COLOR_INDEX;
  const value = Number(raw);
  return Number.isInteger(value) && value >= 0 && value < PRESET_COLORS.length
    ? value
    : DEFAULT_TARGET_COLOR_INDEX;
}

export function saveTargetColorIndex(value: number): void {
  const index = Math.min(
    PRESET_COLORS.length - 1,
    Math.max(0, Math.round(value))
  );
  localStorage.setItem(STORAGE_TARGET_COLOR, String(index));
}

/**
 * Storage key for a mode at a given duration. 60 s keeps the original mode
 * key so records saved before the selector existed remain valid. Rhythm
 * records are keyed per loaded song instead (duration is the song itself).
 */
export function sessionKey(mode: string, duration: number): string {
  if (mode === "beat") return beatStorageKey();
  const seconds = Math.round(duration);
  return seconds === 60 ? mode : `${mode}@${seconds}`;
}

const STORAGE_BEAT_OFFSET = "aimt_beat_offset_ms";

/** Sync calibration in milliseconds (-200..200); positive shifts beats later. */
export function loadBeatOffsetMs(): number {
  const value = Number(localStorage.getItem(STORAGE_BEAT_OFFSET));
  if (!Number.isFinite(value)) return 0;
  return Math.min(200, Math.max(-200, Math.round(value / 5) * 5));
}

export function saveBeatOffsetMs(value: number): void {
  try {
    localStorage.setItem(
      STORAGE_BEAT_OFFSET,
      String(Math.min(200, Math.max(-200, Math.round(value / 5) * 5)))
    );
  } catch {
    // Private mode or quota: calibration still applies to this round.
  }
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

/** Wipes the local records and the session baseline used for deltas. */
export function clearProgress(): void {
  try {
    localStorage.removeItem(STORAGE_BESTS);
    localStorage.removeItem(STORAGE_LAST);
  } catch {
    // Private mode or quota: nothing to clear if storage is unavailable.
  }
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

function newCrosshairId(): string {
  if (typeof crypto !== "undefined" && "randomUUID" in crypto) {
    return crypto.randomUUID();
  }
  return `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`;
}

function persistCrosshairLibrary(library: SavedCrosshair[]): boolean {
  try {
    localStorage.setItem(STORAGE_CH_LIBRARY, JSON.stringify(library));
    return true;
  } catch {
    // Private mode or quota: keep the library untouched instead of crashing.
    return false;
  }
}

export function loadCrosshairLibrary(): SavedCrosshair[] {
  try {
    const raw: unknown = JSON.parse(localStorage.getItem(STORAGE_CH_LIBRARY) || "[]");
    if (!Array.isArray(raw)) return [];
    return raw.flatMap((entry): SavedCrosshair[] => {
      if (!entry || typeof entry !== "object") return [];
      const record = entry as Record<string, unknown>;
      const name = typeof record.name === "string" ? record.name.trim() : "";
      if (!name) return [];
      return [
        {
          id:
            typeof record.id === "string" && record.id
              ? record.id
              : newCrosshairId(),
          name: name.slice(0, 32),
          config: normalizeCrosshair(record.config),
          savedAt:
            typeof record.savedAt === "number" && Number.isFinite(record.savedAt)
              ? record.savedAt
              : Date.now(),
        },
      ];
    }).slice(0, MAX_SAVED_CROSSHAIRS);
  } catch {
    return [];
  }
}

/** Adds a named copy of `config`; returns null when the library is full. */
export function saveCrosshairToLibrary(
  name: string,
  config: ValorantCrosshair
): SavedCrosshair | null {
  const library = loadCrosshairLibrary();
  if (library.length >= MAX_SAVED_CROSSHAIRS) return null;
  const entry: SavedCrosshair = {
    id: newCrosshairId(),
    name: name.trim().slice(0, 32) || `Mira ${library.length + 1}`,
    config: normalizeCrosshair(config),
    savedAt: Date.now(),
  };
  library.unshift(entry);
  return persistCrosshairLibrary(library) ? entry : null;
}

/** Removes a saved crosshair and returns the updated library. */
export function deleteCrosshairFromLibrary(id: string): SavedCrosshair[] {
  const library = loadCrosshairLibrary().filter((entry) => entry.id !== id);
  persistCrosshairLibrary(library);
  return library;
}
