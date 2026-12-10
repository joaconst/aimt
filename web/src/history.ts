import { extraValue, hitsValue } from "./session-stats";
import { sessionKey } from "./storage";
import type { HudSnapshot } from "./types";

export const HISTORY_KEY = "aimt_history";

/** Sessions kept per mode; older entries are dropped. */
export const HISTORY_LIMIT = 40;

/** One finished round, stored to draw the progress chart. */
export interface HistoryEntry {
  /** Epoch milliseconds. */
  t: number;
  score: number;
  accuracy: number;
  /** Hits, or tracking-on-target percentage for the Tracking mode. */
  hits: number;
  /** Reaction ms / deadzone shots / best streak, depending on the mode. */
  extra: number | null;
}

type HistoryStore = Record<string, HistoryEntry[]>;

function isEntry(value: unknown): value is HistoryEntry {
  if (!value || typeof value !== "object") return false;
  const entry = value as Record<string, unknown>;
  return (
    typeof entry.t === "number" &&
    typeof entry.score === "number" &&
    typeof entry.accuracy === "number" &&
    typeof entry.hits === "number" &&
    (entry.extra === null || typeof entry.extra === "number")
  );
}

function readStore(): HistoryStore {
  try {
    const raw = JSON.parse(localStorage.getItem(HISTORY_KEY) || "{}");
    if (!raw || typeof raw !== "object") return {};
    const store: HistoryStore = {};
    for (const [mode, entries] of Object.entries(raw as Record<string, unknown>)) {
      if (!Array.isArray(entries)) continue;
      store[mode] = entries
        .filter(isEntry)
        .sort((a, b) => a.t - b.t)
        .slice(-HISTORY_LIMIT);
    }
    return store;
  } catch {
    return {};
  }
}

/** Finished sessions of a mode, oldest first. */
export function loadHistory(mode: string): HistoryEntry[] {
  return readStore()[mode] ?? [];
}

/** Drops every stored progress session. */
export function clearHistory(): void {
  try {
    localStorage.removeItem(HISTORY_KEY);
  } catch {
    // Private mode or quota: nothing to clear if storage is unavailable.
  }
}

/** Appends a session to the mode history and returns the updated list. */
export function recordHistory(mode: string, stats: Omit<HistoryEntry, "t">): HistoryEntry[] {
  const store = readStore();
  const entries = store[mode] ?? [];
  entries.push({ ...stats, t: Date.now() });
  store[mode] = entries.slice(-HISTORY_LIMIT);
  try {
    localStorage.setItem(HISTORY_KEY, JSON.stringify(store));
  } catch {
    // Private mode or quota: history is a nice-to-have, never block the round.
  }
  return store[mode];
}

/** Stores the finished round in the history and returns the updated list. */
export function recordHudSession(hud: HudSnapshot): HistoryEntry[] {
  return recordHistory(sessionKey(hud.mode, hud.duration), {
    score: hud.score,
    accuracy: hud.accuracy_pct,
    hits: hitsValue(hud),
    extra: extraValue(hud),
  });
}
