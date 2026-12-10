import type { HudSnapshot } from "./types";

/**
 * Friends leaderboard client: anonymous identity, group code and the tiny HTTP
 * wrapper around `/api/leaderboard`. No accounts: the device keeps a random
 * player id plus the display name the user typed once.
 */

const API_URL = "/api/leaderboard";
const STORAGE_PLAYER_ID = "aimt_player_id";
const STORAGE_PLAYER_NAME = "aimt_player_name";
const STORAGE_GROUP = "aimt_group";

/** Exported so other panels can react to identity changes across tabs. */
export const PLAYER_NAME_KEY = STORAGE_PLAYER_NAME;
export const GROUP_KEY = STORAGE_GROUP;

const CODE_PATTERN = /^[A-HJ-NP-Z2-9]{8}$/;
const NAME_MAX = 16;
/** A slow API must never hold the round summary hostage. */
const REQUEST_TIMEOUT_MS = 4500;

export interface BoardRow {
  name: string;
  /** All visible metrics come from the run that owns the score record. */
  score: number;
  /** Hits of the score-record run, or null without a snapshot yet. */
  hits: number | null;
  shots: number;
  accuracy: number | null;
  /** Streak of the score-record run, or null for legacy rows. */
  streak: number | null;
  /** Time-on-target percentage for tracking modes. */
  tracking: number | null;
  /** All-time best of each metric, possibly from other runs (tooltips). */
  bestHits: number | null;
  bestAccuracy: number | null;
  bestStreak: number | null;
  bestTracking: number | null;
  /** True for the requesting player, so the UI can highlight the row. */
  me: boolean;
}

export interface BoardMe {
  score: number;
  rank: number;
}

export interface Board {
  code: string;
  total: number;
  rows: BoardRow[];
  me: BoardMe | null;
}

export interface SubmitResult {
  improved: boolean;
  rank: number | null;
  total: number;
  best: number;
}

/* ------------------------------------------------------------- Identity */

function read(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function write(key: string, value: string | null): void {
  try {
    if (value === null) localStorage.removeItem(key);
    else localStorage.setItem(key, value);
  } catch {
    // Private mode or quota: keep playing, the leaderboard is optional.
  }
}

/** Stable anonymous id for this device, created on first use. */
export function getPlayerId(): string {
  const saved = read(STORAGE_PLAYER_ID);
  if (saved && /^[A-Za-z0-9_-]{8,64}$/.test(saved)) return saved;
  const id =
    typeof crypto !== "undefined" && "randomUUID" in crypto
      ? crypto.randomUUID()
      : `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 12)}`;
  write(STORAGE_PLAYER_ID, id);
  return id;
}

function clampName(value: string): string {
  return Array.from(value.trim()).slice(0, NAME_MAX).join("").trim();
}

export function getPlayerName(): string | null {
  const raw = read(STORAGE_PLAYER_NAME);
  if (!raw) return null;
  const name = clampName(raw);
  return name.length > 0 ? name : null;
}

export function setPlayerName(name: string): void {
  write(STORAGE_PLAYER_NAME, clampName(name) || null);
}

export function getGroupCode(): string | null {
  const raw = read(STORAGE_GROUP);
  if (!raw) return null;
  const code = normalizeCode(raw);
  return code;
}

export function setGroupCode(code: string | null): void {
  write(STORAGE_GROUP, code);
}

export function leaveGroup(): void {
  write(STORAGE_GROUP, null);
}

/** Uppercases and validates an 8-character group code. */
export function normalizeCode(value: string | null | undefined): string | null {
  if (!value) return null;
  const code = value.trim().toUpperCase();
  return CODE_PATTERN.test(code) ? code : null;
}

export function isValidName(value: string): boolean {
  const length = Array.from(value.trim()).length;
  return length > 0 && length <= NAME_MAX;
}

/**
 * Reads `?g=CODE` from an invite link, stores it and strips it from the URL so
 * a refresh does not re-join. Returns the code when one was present.
 */
export function consumeInviteFromUrl(): string | null {
  let params: URLSearchParams;
  try {
    params = new URLSearchParams(window.location.search);
  } catch {
    return null;
  }
  const code = normalizeCode(params.get("g"));
  if (!code) return null;
  setGroupCode(code);
  params.delete("g");
  const query = params.toString();
  const next = `${window.location.pathname}${query ? `?${query}` : ""}${window.location.hash}`;
  try {
    window.history.replaceState(null, "", next);
  } catch {
    // History API can be unavailable in exotic sandboxes; the code is saved.
  }
  return code;
}

export function inviteLink(code: string): string {
  const url = new URL(window.location.href);
  url.search = "";
  url.hash = "";
  url.searchParams.set("g", code);
  return url.toString();
}

/* ------------------------------------------------------------------ API */

interface ApiError {
  error?: string;
}

async function request<T>(
  url: string,
  init: RequestInit
): Promise<T> {
  const controller = new AbortController();
  const timer = window.setTimeout(() => controller.abort(), REQUEST_TIMEOUT_MS);
  try {
    const headers: Record<string, string> = { Accept: "application/json" };
    if (init.body) headers["Content-Type"] = "application/json";
    const response = await fetch(url, {
      ...init,
      headers,
      signal: controller.signal,
    });

    const contentType = response.headers.get("content-type") ?? "";
    if (!contentType.includes("application/json")) {
      // `npm run dev` does not serve /api: the SPA fallback answers with HTML.
      throw new Error("El ranking no está disponible en este servidor.");
    }

    const payload = (await response.json()) as T & ApiError;
    if (!response.ok) {
      throw new Error(
        typeof payload.error === "string" && payload.error
          ? payload.error
          : "No se pudo contactar al ranking."
      );
    }
    return payload;
  } catch (error) {
    if (error instanceof DOMException && error.name === "AbortError") {
      throw new Error("El ranking tardó demasiado en responder.");
    }
    if (error instanceof Error) throw error;
    throw new Error("No se pudo contactar al ranking.");
  } finally {
    window.clearTimeout(timer);
  }
}

function post<T>(body: Record<string, unknown>): Promise<T> {
  return request<T>(API_URL, { method: "POST", body: JSON.stringify(body) });
}

export async function createGroup(name: string): Promise<string> {
  const playerId = getPlayerId();
  const data = await post<{ code?: string; error?: string }>({
    action: "create",
    playerId,
    name: name.trim(),
  });
  const code = normalizeCode(data.code);
  if (!code) throw new Error("El servidor devolvió un código inválido.");
  setPlayerName(name);
  setGroupCode(code);
  return code;
}

export async function joinGroup(code: string, name: string): Promise<string> {
  const normalized = normalizeCode(code);
  if (!normalized) throw new Error("El código debe tener 8 caracteres.");
  await post({
    action: "join",
    code: normalized,
    playerId: getPlayerId(),
    name: name.trim(),
  });
  setPlayerName(name);
  setGroupCode(normalized);
  return normalized;
}

export async function renamePlayer(name: string): Promise<void> {
  const code = getGroupCode();
  if (!code) return;
  await post({
    action: "rename",
    code,
    playerId: getPlayerId(),
    name: name.trim(),
  });
  setPlayerName(name);
}

/** Sends a finished round. Returns null when the device has no group yet. */
export async function submitResult(
  hud: HudSnapshot
): Promise<SubmitResult | null> {
  const code = getGroupCode();
  const name = getPlayerName();
  if (!code || !name) return null;

  const data = await post<SubmitResult & ApiError>({
    action: "submit",
    code,
    playerId: getPlayerId(),
    name,
    mode: hud.mode,
    duration: Math.round(hud.duration),
    score: Math.round(hud.score),
    accuracy: hud.accuracy_pct,
    hits: Math.round(hud.hits),
    shots: Math.round(hud.shots),
    best_streak: Math.round(hud.best_streak),
    tracking_pct: hud.tracking_pct,
  });
  return data;
}

export async function fetchBoard(
  mode: string,
  duration: number
): Promise<Board> {
  const code = getGroupCode();
  if (!code) throw new Error("Todavía no estás en un grupo.");
  const params = new URLSearchParams({
    code,
    mode,
    duration: String(Math.round(duration)),
    player: getPlayerId(),
  });
  const data = await request<Board & ApiError>(
    `${API_URL}?${params.toString()}`,
    { method: "GET" }
  );
  return data;
}
