/**
 * Friends leaderboard: one serverless function backed by Upstash Redis (REST).
 *
 * Groups are private. An 8-character code maps to a hash of members and one
 * sorted set per mode + duration, so a player's best score is just `ZADD ... GT`.
 * The score itself is computed in the browser, so this endpoint only enforces
 * sanity caps and a per-IP rate limit; it cannot prove a run happened.
 *
 * Env vars (either pair works, plus prefixed Marketplace variants):
 *   UPSTASH_REDIS_REST_URL / UPSTASH_REDIS_REST_TOKEN
 *   KV_REST_API_URL / KV_REST_API_TOKEN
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
 * Reads an env var without requiring @types/node. Vercel always provides
 * `process`, but this keeps the file typecheckable with only the DOM lib.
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

interface RedisReply {
  result?: unknown;
  error?: string;
}

const CODE_ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const CODE_PATTERN = /^[A-HJ-NP-Z2-9]{8}$/;
const NAME_MAX = 16;
const PLAYER_ID_PATTERN = /^[A-Za-z0-9_-]{8,64}$/;
const TOP_N = 10;
/** Deliberately generous: real runs stay far below these caps. */
const SCORE_MAX = 200_000;
const COUNTER_MAX = 20_000;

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
]);

/** Tracking modes score time on target, so hits/shot counts do not line up. */
const TRACKING_MODES = new Set(["tracking", "reactive_track"]);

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

const REST_URL_VARS = ["UPSTASH_REDIS_REST_URL", "KV_REST_API_URL"];
const REST_TOKEN_VARS = ["UPSTASH_REDIS_REST_TOKEN", "KV_REST_API_TOKEN"];
/** A Marketplace prefix may be custom; never mistake Vector/Search/QStash. */
const NON_REDIS_REST = /VECTOR|SEARCH|QSTASH/i;

interface RedisTarget {
  url: string;
  token: string;
}

function firstEnv(names: string[]): string | undefined {
  for (const name of names) {
    const value = env(name);
    if (value) return value;
  }
  return undefined;
}

/**
 * Accepts prefixed variants such as `STORAGE_UPSTASH_REDIS_REST_URL`, which
 * Marketplace integrations add when a custom prefix is configured.
 */
function prefixedRedisTarget(): RedisTarget | null {
  for (const [name, value] of Object.entries(processEnv())) {
    if (NON_REDIS_REST.test(name)) continue;
    const match = /^(.+)_REST(?:_API)?_URL$/.exec(name);
    if (!match || !value || !/^https?:\/\//.test(value)) continue;
    const token =
      env(`${match[1]}_REST_TOKEN`) || env(`${match[1]}_REST_API_TOKEN`);
    if (token) return { url: value.replace(/\/+$/, ""), token };
  }
  return null;
}

function redisTarget(): RedisTarget | null {
  const url = firstEnv(REST_URL_VARS);
  const token = firstEnv(REST_TOKEN_VARS);
  if (url && token) return { url: url.replace(/\/+$/, ""), token };
  return prefixedRedisTarget();
}

/** Names (never values) of the REST vars that are not configured yet. */
function missingRestVars(): string[] {
  const missing: string[] = [];
  if (!firstEnv(REST_URL_VARS)) missing.push(REST_URL_VARS.join(" o "));
  if (!firstEnv(REST_TOKEN_VARS)) missing.push(REST_TOKEN_VARS.join(" o "));
  return missing;
}

/** Redis-ish env var names, so the 503 says whether REDIS_URL was injected. */
function redisEnvNames(): string[] {
  return Object.keys(processEnv())
    .filter((name) => /UPSTASH|KV_|REDIS/i.test(name))
    .sort();
}

function configDetails(): Record<string, unknown> {
  const details: Record<string, unknown> = {
    missing: missingRestVars(),
    present: redisEnvNames(),
  };
  if (env("REDIS_URL") || env("KV_URL")) {
    details.note =
      "REDIS_URL/KV_URL son TCP; este endpoint usa la API REST de Upstash.";
  }
  return details;
}

/** Runs a pipeline and returns the `result` of every command in order. */
async function redis(commands: unknown[][]): Promise<unknown[]> {
  const target = redisTarget();
  if (!target) {
    const details = configDetails();
    console.error("leaderboard: Redis REST sin configurar", details);
    throw new ApiError(
      503,
      "El ranking no está configurado en el servidor.",
      details
    );
  }
  const response = await fetch(`${target.url}/pipeline`, {
    method: "POST",
    headers: {
      Authorization: `Bearer ${target.token}`,
      "Content-Type": "application/json",
    },
    body: JSON.stringify(commands),
  });
  if (!response.ok) {
    throw new ApiError(502, "La base del ranking no respondió.");
  }
  const replies = (await response.json()) as RedisReply[];
  if (!Array.isArray(replies)) {
    throw new ApiError(502, "Respuesta inválida de la base del ranking.");
  }
  return replies.map((reply) => {
    if (reply && typeof reply.error === "string") {
      throw new ApiError(502, "La base del ranking rechazó la operación.");
    }
    return reply ? reply.result ?? null : null;
  });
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

function randomCode(): string {
  const bytes = new Uint8Array(8);
  if (typeof crypto !== "undefined" && typeof crypto.getRandomValues === "function") {
    crypto.getRandomValues(bytes);
  } else {
    // Upstash/Vercel Node always has Web Crypto; this keeps older runtimes alive.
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

function parseMembers(raw: unknown): Record<string, string> {
  const names: Record<string, string> = {};
  if (!Array.isArray(raw)) return names;
  for (let i = 0; i + 1 < raw.length; i += 2) {
    names[String(raw[i])] = String(raw[i + 1]);
  }
  return names;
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
  ];
  if (playerId) {
    commands.push(["ZREVRANK", best, playerId], ["ZSCORE", best, playerId]);
  }
  const replies = await redis(commands);

  const names = parseMembers(replies[2]);
  const rows: { name: string; score: number; me: boolean }[] = [];
  const rawRange = replies[0];
  if (Array.isArray(rawRange)) {
    for (let i = 0; i + 1 < rawRange.length; i += 2) {
      const id = String(rawRange[i]);
      rows.push({
        name: names[id] ?? "Jugador",
        score: Number(rawRange[i + 1]) || 0,
        // The internal id never leaves the server: the client only needs to
        // know which visible row is its own.
        me: playerId !== null && id === playerId,
      });
    }
  }

  let me: { score: number; rank: number } | null = null;
  if (playerId) {
    const rankRaw = replies[3];
    if (rankRaw !== null && rankRaw !== undefined) {
      me = {
        rank: Number(rankRaw) + 1,
        score: Number(replies[4]) || 0,
      };
    }
  }

  res.status(200).json({
    code,
    total: Number(replies[1]) || 0,
    rows,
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
  if (!TRACKING_MODES.has(mode) && hits > shots) {
    throw new ApiError(400, "Aciertos mayores que los tiros.");
  }

  await requireGroup(code);

  const best = bestKey(code, mode, duration);
  const replies = await redis([
    ["HSET", membersKey(code), playerId, name],
    ["ZADD", best, "GT", "CH", String(score), playerId],
    ["ZREVRANK", best, playerId],
    ["ZCARD", best],
    ["ZSCORE", best, playerId],
  ]);

  const rankRaw = replies[2];
  res.status(200).json({
    improved: Number(replies[1]) > 0,
    rank: rankRaw === null || rankRaw === undefined ? null : Number(rankRaw) + 1,
    total: Number(replies[3]) || 0,
    best: Number(replies[4]) || 0,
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
