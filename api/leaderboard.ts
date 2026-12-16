import Redis from "ioredis";

/**
 * Friends leaderboard: one serverless function backed by Redis over TCP.
 *
 * Groups are private. An 8-character code maps to a hash of members, one
 * sorted set per mode + duration for the best score, and one hash per
 * mode + duration with every player's best metric. The score itself is
 * computed in the browser, so this endpoint only enforces sanity caps and a
 * per-IP rate limit; it cannot prove a run happened.
 *
 * Connection: `REDIS_URL` (Vercel's Redis Cloud integration injects it). The
 * public endpoint requires TLS, so `redis://` is upgraded to `rediss://`
 * except for localhost. Redis Cloud's free plan has no REST API.
 *
 * `?debug=1` adds the missing variable names to a 503 response (names only).
 */

interface ApiRequest {
  method?: string;
  query?: Record<string, string | string[] | undefined>;
  body?: unknown;
  headers: Record<string, string | string[] | undefined>;
}

interface ApiResponse {
  status(code: number): ApiResponse;
  json(payload: unknown): void;
  setHeader(name: string, value: string): void;
  end(body?: string): void;
}

/**
 * Reads env vars through `globalThis` so the handler also runs when only a
 * minimal test harness provides `process`.
 */
function processEnv(): Record<string, string | undefined> {
  const scope = globalThis as unknown as {
    process?: { env?: Record<string, string | undefined> };
  };
  return scope.process?.env ?? {};
}

function env(name: string): string | undefined {
  return processEnv()[name];
}

const CODE_ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const CODE_PATTERN = /^[A-HJ-NP-Z2-9]{8}$/;
const NAME_MAX = 16;
const PLAYER_ID_PATTERN = /^[A-Za-z0-9_-]{8,64}$/;
const TOP_N = 100;
const MAX_BOARD_ROWS = 100;
/** Deliberately generous: real runs stay far below these caps. */
const SCORE_MAX = 200_000;
const COUNTER_MAX = 20_000;
/** An accuracy record needs a real sample, not one lucky shot. */
const MIN_ACCURACY_SHOTS = 15;

const MODES = new Set([
  "aim_grid",
  "aim_grid_3x3",
  "headhunter",
  "variety",
  "grow",
  "aim_micro",
  "tracking",
  "reflex",
  "ad_strafe",
  "hold",
  "dynamic",
  "switching",
  "reactive_track",
  "bounce",
  "micro_cluster",
  "range",
  "peek_clear",
  "stop_tap",
  "strafe_track",
  "priority_switch",
  "one_tap",
  "headshot_only",
  "jiggle_peek",
  "angle_clear",
]);

/** Tracking modes score time on target, so hits/shot counts do not line up. */
const TRACKING_MODES = new Set(["tracking", "reactive_track", "strafe_track"]);

const WRITES_PER_MINUTE = 30;
const READS_PER_MINUTE = 120;

class ApiError extends Error {
  readonly status: number;
  /** Extra, non-secret context (env var names) for config failures. */
  readonly details?: Record<string, unknown>;

  constructor(
    status: number,
    message: string,
    details?: Record<string, unknown>
  ) {
    super(message);
    this.status = status;
    this.details = details;
  }
}

/* ------------------------------------------------------------------ Redis */

const REDIS_VAR = "REDIS_URL";

/**
 * Redis Cloud's public endpoint rejects plain connections, so `redis://` is
 * upgraded to `rediss://`. Localhost stays plain so dev/tests can use a local
 * Redis without certificates.
 */
function redisUrl(): string | null {
  const raw = env(REDIS_VAR);
  if (!raw) return null;
  let host = "";
  try {
    host = new URL(raw).hostname;
  } catch {
    return null;
  }
  if (
    host === "localhost" ||
    host === "127.0.0.1" ||
    host === "::1" ||
    host === "[::1]"
  ) {
    return raw;
  }
  return raw.replace(/^redis:\/\//, "rediss://");
}

function configDetails(): Record<string, unknown> {
  return {
    missing: [REDIS_VAR],
    present: Object.keys(processEnv())
      .filter((name) => /REDIS/i.test(name))
      .sort(),
  };
}

/** Runs all commands in one pipeline over a short-lived TLS connection. */
async function redis(commands: unknown[][]): Promise<unknown[]> {
  const url = redisUrl();
  if (!url) {
    const details = configDetails();
    console.error("leaderboard: falta REDIS_URL", details);
    throw new ApiError(
      503,
      "El ranking no está configurado en el servidor.",
      details
    );
  }

  const client = new Redis(url, {
    lazyConnect: true,
    connectTimeout: 4000,
    maxRetriesPerRequest: 1,
    enableOfflineQueue: false,
    enableReadyCheck: false,
    // RESP2 keeps reply shapes stable and skips the HELLO handshake.
    protocol: 2,
    // One attempt per request: a fresh function invocation retries anyway.
    retryStrategy: () => null,
  });
  // Socket errors also reject connect()/exec(); this avoids an unhandled event.
  client.on("error", () => {});

  try {
    await client.connect();
    const pipeline = client.pipeline();
    for (const command of commands) {
      const [name, ...args] = command.map((part) => String(part));
      pipeline.call(name, ...args);
    }
    const results = await pipeline.exec();
    if (!results) {
      throw new ApiError(502, "La base del ranking no respondió.");
    }
    return results.map(([error, result]) => {
      if (error) {
        throw new ApiError(502, "La base del ranking rechazó la operación.");
      }
      return result ?? null;
    });
  } catch (error) {
    if (error instanceof ApiError) throw error;
    console.error("leaderboard: Redis no respondió", error);
    throw new ApiError(502, "La base del ranking no respondió.");
  } finally {
    client.disconnect();
  }
}

/* ------------------------------------------------------------- Validation */

function asString(value: unknown): string | null {
  return typeof value === "string" ? value : null;
}

function queryValue(value: string | string[] | undefined): string | null {
  if (Array.isArray(value)) return value[0] ?? null;
  return value ?? null;
}

function normalizeCode(value: unknown): string | null {
  if (typeof value !== "string") return null;
  const code = value.trim().toUpperCase();
  return CODE_PATTERN.test(code) ? code : null;
}

function cleanName(value: unknown): string | null {
  if (typeof value !== "string") return null;
  const collapsed = value
    .replace(/[\u0000-\u001f\u007f]/g, " ")
    .replace(/\s+/g, " ")
    .trim();
  // Count code points so an emoji in the name is never cut in half.
  const name = Array.from(collapsed).slice(0, NAME_MAX).join("").trim();
  return name.length > 0 ? name : null;
}

function cleanPlayerId(value: unknown): string | null {
  if (typeof value !== "string") return null;
  return PLAYER_ID_PATTERN.test(value) ? value : null;
}

function asInt(value: unknown, min: number, max: number): number {
  if (typeof value !== "number" || !Number.isFinite(value)) {
    throw new ApiError(400, "Valor numérico inválido.");
  }
  const rounded = Math.round(value);
  if (rounded < min || rounded > max) {
    throw new ApiError(400, "Valor fuera de rango.");
  }
  return rounded;
}

function asAccuracy(value: unknown): number {
  if (typeof value !== "number" || !Number.isFinite(value)) {
    throw new ApiError(400, "Precisión inválida.");
  }
  if (value < 0 || value > 100) {
    throw new ApiError(400, "Precisión fuera de rango.");
  }
  return Math.round(value * 100) / 100;
}

function readBody(req: ApiRequest): Record<string, unknown> {
  const raw = req.body;
  if (raw && typeof raw === "object" && !Array.isArray(raw)) {
    return raw as Record<string, unknown>;
  }
  if (typeof raw === "string" && raw.trim()) {
    try {
      const parsed: unknown = JSON.parse(raw);
      if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) {
        return parsed as Record<string, unknown>;
      }
    } catch {
      // fall through to the error below
    }
  }
  throw new ApiError(400, "Cuerpo de la solicitud inválido.");
}

function clientIp(req: ApiRequest): string {
  const forwarded = req.headers["x-forwarded-for"];
  const real = req.headers["x-real-ip"];
  const raw = (Array.isArray(forwarded) ? forwarded[0] : forwarded) || real || "unknown";
  const first = (Array.isArray(raw) ? raw[0] : raw).split(",")[0].trim();
  return first.replace(/[^0-9A-Za-z:._-]/g, "").slice(0, 64) || "unknown";
}

/* ------------------------------------------------------------------- Keys */

function groupKey(code: string): string {
  return `aimt:group:${code}`;
}

function membersKey(code: string): string {
  return `aimt:group:${code}:members`;
}

function bestKey(code: string, mode: string, duration: number): string {
  return `aimt:group:${code}:best:${mode}:${duration}`;
}

function statsKey(code: string, mode: string, duration: number): string {
  return `aimt:group:${code}:stats:${mode}:${duration}`;
}

function randomCode(): string {
  const bytes = new Uint8Array(8);
  if (typeof crypto !== "undefined" && typeof crypto.getRandomValues === "function") {
    crypto.getRandomValues(bytes);
  } else {
    // Vercel Node always has Web Crypto; this keeps older runtimes alive.
    for (let index = 0; index < bytes.length; index += 1) {
      bytes[index] = Math.floor(Math.random() * 256);
    }
  }
  let code = "";
  for (const byte of bytes) {
    // 256 is a multiple of the 32-char alphabet, so this stays uniform.
    code += CODE_ALPHABET[byte % CODE_ALPHABET.length];
  }
  return code;
}

async function enforceRateLimit(
  req: ApiRequest,
  kind: "read" | "write",
  limit: number
): Promise<void> {
  const bucket = Math.floor(Date.now() / 60_000);
  const key = `aimt:rl:${kind}:${clientIp(req)}:${bucket}`;
  const [count] = await redis([
    ["INCR", key],
    ["EXPIRE", key, "120"],
  ]);
  if (Number(count) > limit) {
    throw new ApiError(429, "Demasiadas solicitudes. Esperá un minuto.");
  }
}

async function requireGroup(code: string): Promise<void> {
  const [exists] = await redis([["EXISTS", groupKey(code)]]);
  if (!Number(exists)) {
    throw new ApiError(404, "Ese código de grupo no existe.");
  }
}

/* --------------------------------------------------------------- Metrics */

/**
 * One player's values for a mode + duration. `score`/`hits`/`accuracy`/...
 * are a snapshot of the run that owns the score record, so every column in the
 * board comes from the same round. `best*` keeps the all-time maximum of each
 * metric, which may come from other runs (shown as a tooltip). Tracking modes
 * use time-on-target instead of hits/accuracy.
 */
interface StoredStat {
  score: number;
  hits: number | null;
  shots: number;
  accuracy: number | null;
  streak: number;
  tracking: number | null;
  bestHits: number | null;
  bestAccuracy: number | null;
  bestStreak: number;
  bestTracking: number | null;
  runs: number;
  updated: number;
}

function finite(value: unknown): number | null {
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

function parseStat(raw: unknown): StoredStat | null {
  let value: unknown = raw;
  if (typeof value === "string") {
    try {
      value = JSON.parse(value);
    } catch {
      return null;
    }
  }
  if (!value || typeof value !== "object" || Array.isArray(value)) return null;
  const record = value as Record<string, unknown>;
  const score = finite(record.score);
  if (score === null) return null;
  const hits = finite(record.hits);
  const accuracy = finite(record.accuracy);
  const streak = finite(record.streak) ?? 0;
  const tracking = finite(record.tracking);
  return {
    score,
    hits,
    shots: finite(record.shots) ?? 0,
    accuracy,
    streak,
    tracking,
    // Rows written before snapshots merged every metric: reuse them as the
    // historical bests until the player sets a new score record.
    bestHits: finite(record.bestHits) ?? hits,
    bestAccuracy: finite(record.bestAccuracy) ?? accuracy,
    bestStreak: finite(record.bestStreak) ?? streak,
    bestTracking: finite(record.bestTracking) ?? tracking,
    runs: finite(record.runs) ?? 1,
    updated: finite(record.updated) ?? 0,
  };
}

interface MetricInput {
  score: number;
  hits: number;
  shots: number;
  accuracy: number;
  streak: number;
  tracking: number;
}

function mergeStat(
  previous: StoredStat | null,
  input: MetricInput,
  mode: string
): StoredStat {
  const trackingMode = TRACKING_MODES.has(mode);
  const current = previous ?? {
    score: 0,
    hits: null,
    shots: 0,
    accuracy: null,
    streak: 0,
    tracking: null,
    bestHits: null,
    bestAccuracy: null,
    bestStreak: 0,
    bestTracking: null,
    runs: 0,
    updated: 0,
  };

  // Historical maximum of each metric: still tracked separately for tooltips.
  let bestHits = current.bestHits;
  let bestAccuracy = current.bestAccuracy;
  let bestTracking = current.bestTracking;

  if (trackingMode) {
    bestHits = null;
    bestAccuracy = null;
    bestTracking = Math.max(bestTracking ?? 0, input.tracking);
  } else {
    bestHits = Math.max(bestHits ?? 0, input.hits);
    if (input.shots >= MIN_ACCURACY_SHOTS) {
      bestAccuracy = Math.max(bestAccuracy ?? 0, input.accuracy);
    }
    bestTracking = null;
  }

  // The visible row is the run that owns the score record, so every number
  // belongs to the same round. Only a better score replaces it; the first
  // finished round always seeds the snapshot, even when it scored zero.
  const snapshot =
    input.score > current.score || current.runs === 0
      ? {
          score: input.score,
          hits: trackingMode ? null : input.hits,
          shots: input.shots,
          accuracy: trackingMode ? null : input.accuracy,
          streak: input.streak,
          tracking: trackingMode ? input.tracking : null,
        }
      : {
          score: current.score,
          hits: current.hits,
          shots: current.shots,
          accuracy: current.accuracy,
          streak: current.streak,
          tracking: current.tracking,
        };

  return {
    ...snapshot,
    bestHits,
    bestAccuracy,
    bestStreak: Math.max(current.bestStreak, input.streak),
    bestTracking,
    runs: current.runs + 1,
    updated: Date.now(),
  };
}

/* ------------------------------------------------------------- Operations */

async function createGroup(playerId: string, name: string): Promise<string> {
  for (let attempt = 0; attempt < 8; attempt += 1) {
    const code = randomCode();
    const [created] = await redis([
      ["SET", groupKey(code), String(Date.now()), "NX"],
    ]);
    if (created === "OK") {
      await redis([["HSET", membersKey(code), playerId, name]]);
      return code;
    }
  }
  throw new ApiError(500, "No se pudo generar un código. Probá de nuevo.");
}

function parseHash(raw: unknown): Record<string, string> {
  const values: Record<string, string> = {};
  if (Array.isArray(raw)) {
    for (let i = 0; i + 1 < raw.length; i += 2) {
      values[String(raw[i])] = String(raw[i + 1]);
    }
    return values;
  }
  // ioredis can hand back HGETALL as an object depending on the call path.
  if (raw && typeof raw === "object") {
    for (const [key, value] of Object.entries(raw as Record<string, unknown>)) {
      values[key] = String(value);
    }
  }
  return values;
}

interface BoardRow {
  name: string;
  /** Snapshot of the run that owns the score record. */
  score: number;
  hits: number | null;
  shots: number;
  accuracy: number | null;
  streak: number | null;
  tracking: number | null;
  /** All-time best of each metric, possibly from different runs. */
  bestHits: number | null;
  bestAccuracy: number | null;
  bestStreak: number | null;
  bestTracking: number | null;
  me: boolean;
}

async function handleBoard(req: ApiRequest, res: ApiResponse): Promise<void> {
  const code = normalizeCode(queryValue(req.query?.code));
  if (!code) throw new ApiError(400, "Código de grupo inválido.");

  const mode = queryValue(req.query?.mode) ?? "";
  if (!MODES.has(mode)) throw new ApiError(400, "Modo desconocido.");

  const duration = Number(queryValue(req.query?.duration));
  if (duration !== 30 && duration !== 60) {
    throw new ApiError(400, "Duración inválida.");
  }

  const playerId = cleanPlayerId(queryValue(req.query?.player));

  await enforceRateLimit(req, "read", READS_PER_MINUTE);
  await requireGroup(code);

  const best = bestKey(code, mode, duration);
  const commands: unknown[][] = [
    ["ZREVRANGE", best, "0", String(TOP_N - 1), "WITHSCORES"],
    ["ZCARD", best],
    ["HGETALL", membersKey(code)],
    ["HGETALL", statsKey(code, mode, duration)],
  ];
  if (playerId) {
    commands.push(["ZREVRANK", best, playerId], ["ZSCORE", best, playerId]);
  }
  const replies = await redis(commands);

  const names = parseHash(replies[2]);
  const stats = parseHash(replies[3]);
  const rows = new Map<string, BoardRow>();

  for (const [id, raw] of Object.entries(stats).slice(0, MAX_BOARD_ROWS)) {
    const stat = parseStat(raw);
    if (!stat) continue;
    rows.set(id, {
      name: names[id] ?? "Jugador",
      score: stat.score,
      hits: stat.hits,
      shots: stat.shots,
      accuracy: stat.accuracy,
      streak: stat.streak,
      tracking: stat.tracking,
      bestHits: stat.bestHits,
      bestAccuracy: stat.bestAccuracy,
      bestStreak: stat.bestStreak,
      bestTracking: stat.bestTracking,
      me: playerId !== null && id === playerId,
    });
  }

  // Players who only have a legacy score remain visible, with the other
  // metrics empty until they finish a round with the new payload.
  const rawRange = replies[0];
  if (Array.isArray(rawRange)) {
    for (let i = 0; i + 1 < rawRange.length; i += 2) {
      const id = String(rawRange[i]);
      const score = Number(rawRange[i + 1]) || 0;
      const existing = rows.get(id);
      if (existing) {
        existing.score = Math.max(existing.score, score);
        continue;
      }
      rows.set(id, {
        name: names[id] ?? "Jugador",
        score,
        hits: null,
        shots: 0,
        accuracy: null,
        streak: null,
        tracking: null,
        bestHits: null,
        bestAccuracy: null,
        bestStreak: null,
        bestTracking: null,
        me: playerId !== null && id === playerId,
      });
    }
  }

  let me: { score: number; rank: number } | null = null;
  if (playerId) {
    const rankRaw = replies[4];
    if (rankRaw !== null && rankRaw !== undefined) {
      me = {
        rank: Number(rankRaw) + 1,
        score: Number(replies[5]) || 0,
      };
    }
  }

  res.status(200).json({
    code,
    total: Math.max(Number(replies[1]) || 0, rows.size),
    rows: Array.from(rows.values()),
    me,
  });
}

async function handleAction(req: ApiRequest, res: ApiResponse): Promise<void> {
  const body = readBody(req);
  const action = asString(body.action);
  const playerId = cleanPlayerId(body.playerId);
  if (!playerId) throw new ApiError(400, "Identidad de jugador inválida.");

  const name = cleanName(body.name);
  if (!name) throw new ApiError(400, "Elegí un nombre de 1 a 16 caracteres.");

  await enforceRateLimit(req, "write", WRITES_PER_MINUTE);

  if (action === "create") {
    const code = await createGroup(playerId, name);
    res.status(200).json({ code });
    return;
  }

  const code = normalizeCode(body.code);
  if (!code) throw new ApiError(400, "Código de grupo inválido.");

  if (action === "join" || action === "rename") {
    await requireGroup(code);
    await redis([["HSET", membersKey(code), playerId, name]]);
    res.status(200).json({ code });
    return;
  }

  if (action !== "submit") {
    throw new ApiError(400, "Acción desconocida.");
  }

  const mode = asString(body.mode) ?? "";
  if (!MODES.has(mode)) throw new ApiError(400, "Modo desconocido.");

  const duration = Number(body.duration);
  if (duration !== 30 && duration !== 60) {
    throw new ApiError(400, "Duración inválida.");
  }

  const score = asInt(body.score, 0, SCORE_MAX);
  const hits = asInt(body.hits, 0, COUNTER_MAX);
  const shots = asInt(body.shots, 0, COUNTER_MAX);
  const accuracy = asAccuracy(body.accuracy);
  const streak = asInt(body.best_streak ?? 0, 0, COUNTER_MAX);
  const tracking = TRACKING_MODES.has(mode)
    ? asAccuracy(body.tracking_pct ?? 0)
    : 0;
  if (!TRACKING_MODES.has(mode) && hits > shots) {
    throw new ApiError(400, "Aciertos mayores que los tiros.");
  }

  await requireGroup(code);

  const stats = statsKey(code, mode, duration);
  const [previousRaw] = await redis([["HGET", stats, playerId]]);
  const previous = parseStat(previousRaw);
  const next = mergeStat(
    previous,
    { score, hits, shots, accuracy, streak, tracking },
    mode
  );

  const best = bestKey(code, mode, duration);
  const replies = await redis([
    ["HSET", membersKey(code), playerId, name],
    ["ZADD", best, "GT", "CH", String(score), playerId],
    ["HSET", stats, playerId, JSON.stringify(next)],
    ["ZREVRANK", best, playerId],
    ["ZCARD", best],
    ["ZSCORE", best, playerId],
  ]);

  const rankRaw = replies[3];
  res.status(200).json({
    improved: Number(replies[1]) > 0,
    rank: rankRaw === null || rankRaw === undefined ? null : Number(rankRaw) + 1,
    total: Number(replies[4]) || 0,
    best: Number(replies[5]) || 0,
    accuracy,
    hits,
    shots,
  });
}

/* ---------------------------------------------------------------- Handler */

export default async function handler(
  req: ApiRequest,
  res: ApiResponse
): Promise<void> {
  res.setHeader("Cache-Control", "no-store");
  try {
    if (req.method === "GET") {
      await handleBoard(req, res);
      return;
    }
    if (req.method === "POST") {
      await handleAction(req, res);
      return;
    }
    if (req.method === "OPTIONS") {
      res.status(204).end();
      return;
    }
    throw new ApiError(405, "Método no permitido.");
  } catch (error) {
    if (error instanceof ApiError) {
      // Config details are useful but noisy: expose them only with ?debug=1.
      const debug = queryValue(req.query?.debug) === "1";
      res
        .status(error.status)
        .json(
          debug
            ? { error: error.message, ...error.details }
            : { error: error.message }
        );
      return;
    }
    console.error("leaderboard:", error);
    res.status(500).json({ error: "Error interno del ranking." });
  }
}
