// Valorant-compatible crosshair model, code parser and serializer.
//
// The code format is a semicolon-separated list of key/value pairs. Only the
// primary crosshair section is modeled here (the trainer has a single
// crosshair); ADS/sniper sections are ignored on import and never exported.

export type LineId = "inner" | "outer";

export interface ValorantLineSettings {
  show: boolean;
  opacity: number;
  /** Horizontal arm length (`0l` / `1l`). */
  length: number;
  /** Vertical arm length (`0v` / `1v`); equals `length` when linked. */
  vertical: number;
  linked: boolean;
  thickness: number;
  offset: number;
  movementError: boolean;
  movementMultiplier: number;
  firingError: boolean;
  firingMultiplier: number;
}

export interface ValorantCrosshair {
  version: 2;
  /** 0..7 preset, 8 = custom hex. */
  colorIndex: number;
  /** RRGGBB without `#`. */
  customColor: string;
  outlines: boolean;
  outlineOpacity: number;
  outlineThickness: number;
  dot: boolean;
  dotOpacity: number;
  dotThickness: number;
  overrideErrorOffset: boolean;
  inner: ValorantLineSettings;
  outer: ValorantLineSettings;
}

export const CUSTOM_COLOR_INDEX = 8;

/** Same order as Valorant's preset color list. */
export const PRESET_COLORS = [
  { name: "Blanco", hex: "#FFFFFF" },
  { name: "Verde", hex: "#00FF00" },
  { name: "Amarillo verdoso", hex: "#7FFF00" },
  { name: "Verde amarillento", hex: "#DFFF00" },
  { name: "Amarillo", hex: "#FFFF00" },
  { name: "Cian", hex: "#00FFFF" },
  { name: "Rosa", hex: "#FF00FF" },
  { name: "Rojo", hex: "#FF0000" },
] as const;

/** Slider/limits metadata shared by the UI and the codec. */
export const LIMITS = {
  outlineThickness: { min: 1, max: 6, step: 1 },
  dotThickness: { min: 1, max: 6, step: 1 },
  lineThickness: { min: 0, max: 10, step: 1 },
  innerLength: { min: 0, max: 20, step: 1 },
  outerLength: { min: 0, max: 10, step: 1 },
  innerOffset: { min: 0, max: 20, step: 1 },
  outerOffset: { min: 0, max: 40, step: 1 },
  opacity: { min: 0, max: 1, step: 0.001 },
  multiplier: { min: 0, max: 3, step: 0.01 },
} as const;

/** What a code without a given key means (Valorant's own defaults). */
const VALORANT_DEFAULT: ValorantCrosshair = {
  version: 2,
  colorIndex: 0,
  customColor: "FFFFFF",
  outlines: true,
  outlineOpacity: 0.5,
  outlineThickness: 1,
  dot: false,
  dotOpacity: 1,
  dotThickness: 2,
  overrideErrorOffset: false,
  inner: {
    show: true,
    opacity: 0.8,
    length: 6,
    vertical: 6,
    linked: true,
    thickness: 2,
    offset: 3,
    movementError: false,
    movementMultiplier: 1,
    firingError: true,
    firingMultiplier: 1,
  },
  outer: {
    show: true,
    opacity: 0.35,
    length: 2,
    vertical: 2,
    linked: true,
    thickness: 2,
    offset: 10,
    movementError: true,
    movementMultiplier: 1,
    firingError: true,
    firingMultiplier: 1,
  },
};

/** The app's default look (Valorant-legal teal cross). */
export const DEFAULT_CROSSHAIR: ValorantCrosshair = {
  version: 2,
  colorIndex: CUSTOM_COLOR_INDEX,
  customColor: "00F5D4",
  outlines: true,
  outlineOpacity: 0.5,
  outlineThickness: 1,
  dot: false,
  dotOpacity: 1,
  dotThickness: 2,
  overrideErrorOffset: false,
  inner: {
    show: true,
    opacity: 1,
    length: 6,
    vertical: 6,
    linked: true,
    thickness: 2,
    offset: 3,
    movementError: false,
    movementMultiplier: 1,
    firingError: false,
    firingMultiplier: 1,
  },
  outer: {
    show: false,
    opacity: 0.35,
    length: 2,
    vertical: 2,
    linked: true,
    thickness: 2,
    offset: 10,
    movementError: false,
    movementMultiplier: 1,
    firingError: false,
    firingMultiplier: 1,
  },
};

export interface ParseSuccess {
  ok: true;
  config: ValorantCrosshair;
  warnings: string[];
}

export interface ParseFailure {
  ok: false;
  error: string;
}

export type ParseResult = ParseSuccess | ParseFailure;

function clone<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

function clampNumber(value: unknown, min: number, max: number, fallback: number): number {
  const n = typeof value === "number" ? value : Number(value);
  if (!Number.isFinite(n)) return fallback;
  return Math.min(max, Math.max(min, n));
}

function clampInt(value: unknown, min: number, max: number, fallback: number): number {
  return Math.round(clampNumber(value, min, max, fallback));
}

function asBool(value: unknown, fallback: boolean): boolean {
  return typeof value === "boolean" ? value : fallback;
}

function sanitizeHex(value: unknown, fallback: string): string {
  if (typeof value !== "string") return fallback;
  const hex = value.replace(/^#/, "").trim().toUpperCase();
  if (/^[0-9A-F]{8}$/.test(hex)) return hex.slice(0, 6);
  if (/^[0-9A-F]{6}$/.test(hex)) return hex;
  return fallback;
}

export function formatNumber(value: number): string {
  return String(Math.round(value * 1000) / 1000);
}

export function colorHex(config: ValorantCrosshair): string {
  const preset = PRESET_COLORS[config.colorIndex];
  return preset ? preset.hex : `#${config.customColor}`;
}

function normalizeLine(
  raw: Partial<ValorantLineSettings> | undefined,
  fallback: ValorantLineSettings,
  isOuter: boolean
): ValorantLineSettings {
  const lengthMax = isOuter ? LIMITS.outerLength.max : LIMITS.innerLength.max;
  const offsetMax = isOuter ? LIMITS.outerOffset.max : LIMITS.innerOffset.max;
  const line: ValorantLineSettings = {
    show: asBool(raw?.show, fallback.show),
    opacity: clampNumber(raw?.opacity, 0, 1, fallback.opacity),
    length: clampInt(raw?.length, 0, lengthMax, fallback.length),
    vertical: clampInt(raw?.vertical, 0, lengthMax, fallback.vertical),
    linked: asBool(raw?.linked, fallback.linked),
    thickness: clampInt(raw?.thickness, 0, 10, fallback.thickness),
    offset: clampInt(raw?.offset, 0, offsetMax, fallback.offset),
    movementError: asBool(raw?.movementError, fallback.movementError),
    movementMultiplier: clampNumber(
      raw?.movementMultiplier,
      0,
      3,
      fallback.movementMultiplier
    ),
    firingError: asBool(raw?.firingError, fallback.firingError),
    firingMultiplier: clampNumber(raw?.firingMultiplier, 0, 3, fallback.firingMultiplier),
  };
  if (line.linked) line.vertical = line.length;
  return line;
}

function migrateLegacy(raw: Record<string, unknown>): ValorantCrosshair {
  const cfg = clone(DEFAULT_CROSSHAIR);
  const hex =
    typeof raw.color === "string" ? raw.color.replace(/^#/, "").trim().toUpperCase() : "";
  if (/^[0-9A-F]{6}$/.test(hex)) {
    const preset = PRESET_COLORS.findIndex((c) => c.hex === `#${hex}`);
    if (preset >= 0) {
      cfg.colorIndex = preset;
      cfg.customColor = hex;
    } else {
      cfg.colorIndex = CUSTOM_COLOR_INDEX;
      cfg.customColor = hex;
    }
  }

  const length = clampInt(raw.length, LIMITS.innerLength.min, LIMITS.innerLength.max, cfg.inner.length);
  const thickness = clampInt(
    raw.thickness,
    LIMITS.lineThickness.min,
    LIMITS.lineThickness.max,
    cfg.inner.thickness
  );
  const gap = clampInt(raw.gap, LIMITS.innerOffset.min, LIMITS.innerOffset.max, cfg.inner.offset);
  const dynamic = raw.dynamicError === true;

  cfg.inner.length = length;
  cfg.inner.vertical = length;
  cfg.inner.thickness = thickness;
  cfg.inner.offset = gap;
  cfg.inner.movementError = dynamic;
  cfg.inner.firingError = false;
  cfg.dot = raw.dot === true;
  return cfg;
}

/** Accepts storage data or legacy configs and returns a safe model. */
export function normalizeCrosshair(raw: unknown): ValorantCrosshair {
  if (!raw || typeof raw !== "object") return clone(DEFAULT_CROSSHAIR);
  const obj = raw as Record<string, unknown>;

  if (!obj.inner || !obj.outer) {
    return migrateLegacy(obj);
  }

  const colorIndex = clampInt(obj.colorIndex, 0, CUSTOM_COLOR_INDEX, DEFAULT_CROSSHAIR.colorIndex);
  const cfg: ValorantCrosshair = {
    version: 2,
    colorIndex,
    customColor: sanitizeHex(obj.customColor, DEFAULT_CROSSHAIR.customColor),
    outlines: asBool(obj.outlines, DEFAULT_CROSSHAIR.outlines),
    outlineOpacity: clampNumber(
      obj.outlineOpacity,
      LIMITS.opacity.min,
      LIMITS.opacity.max,
      DEFAULT_CROSSHAIR.outlineOpacity
    ),
    outlineThickness: clampInt(
      obj.outlineThickness,
      LIMITS.outlineThickness.min,
      LIMITS.outlineThickness.max,
      DEFAULT_CROSSHAIR.outlineThickness
    ),
    dot: asBool(obj.dot, DEFAULT_CROSSHAIR.dot),
    dotOpacity: clampNumber(
      obj.dotOpacity,
      LIMITS.opacity.min,
      LIMITS.opacity.max,
      DEFAULT_CROSSHAIR.dotOpacity
    ),
    dotThickness: clampInt(
      obj.dotThickness,
      LIMITS.dotThickness.min,
      LIMITS.dotThickness.max,
      DEFAULT_CROSSHAIR.dotThickness
    ),
    overrideErrorOffset: asBool(obj.overrideErrorOffset, DEFAULT_CROSSHAIR.overrideErrorOffset),
    inner: normalizeLine(
      obj.inner as Partial<ValorantLineSettings>,
      DEFAULT_CROSSHAIR.inner,
      false
    ),
    outer: normalizeLine(
      obj.outer as Partial<ValorantLineSettings>,
      DEFAULT_CROSSHAIR.outer,
      true
    ),
  };

  if (cfg.colorIndex < CUSTOM_COLOR_INDEX) {
    cfg.customColor = PRESET_COLORS[cfg.colorIndex].hex.slice(1);
  }
  return cfg;
}

function isFlag(value: string): boolean {
  return value === "1" || value.toLowerCase() === "true";
}

/** Applies one primary-section key; returns true when it is a known key. */
function applyPrimaryKey(cfg: ValorantCrosshair, key: string, rawValue: string): boolean {
  const value = rawValue.trim();
  const number = Number(value);
  const flag = isFlag(value);

  const lineMatch = /^([01])([a-z])$/.exec(key);
  if (lineMatch) {
    const line = lineMatch[1] === "0" ? cfg.inner : cfg.outer;
    switch (lineMatch[2]) {
      case "b":
        line.show = flag;
        return true;
      case "a":
        if (Number.isFinite(number)) line.opacity = number;
        return true;
      case "l":
        if (Number.isFinite(number)) line.length = Math.round(number);
        return true;
      case "v":
        if (Number.isFinite(number)) line.vertical = Math.round(number);
        return true;
      case "g":
        line.linked = !flag;
        return true;
      case "t":
        if (Number.isFinite(number)) line.thickness = Math.round(number);
        return true;
      case "o":
        if (Number.isFinite(number)) line.offset = Math.round(number);
        return true;
      case "m":
        line.movementError = flag;
        return true;
      case "s":
        if (Number.isFinite(number)) line.movementMultiplier = number;
        return true;
      case "f":
        line.firingError = flag;
        return true;
      case "e":
        if (Number.isFinite(number)) line.firingMultiplier = number;
        return true;
      default:
        return false;
    }
  }

  switch (key) {
    case "c": {
      if (Number.isFinite(number)) {
        cfg.colorIndex = clampInt(number, 0, CUSTOM_COLOR_INDEX, cfg.colorIndex);
        if (cfg.colorIndex < CUSTOM_COLOR_INDEX) {
          cfg.customColor = PRESET_COLORS[cfg.colorIndex].hex.slice(1);
        }
      }
      return true;
    }
    case "u": {
      if (/^[0-9A-F]{6,8}$/.test(value.toUpperCase())) {
        cfg.colorIndex = CUSTOM_COLOR_INDEX;
        cfg.customColor = value.toUpperCase().slice(0, 6);
      }
      return true;
    }
    case "h":
      cfg.outlines = flag;
      return true;
    case "o":
      if (Number.isFinite(number)) cfg.outlineOpacity = number;
      return true;
    case "t":
      if (Number.isFinite(number)) cfg.outlineThickness = Math.round(number);
      return true;
    case "d":
      cfg.dot = flag;
      return true;
    case "z":
      if (Number.isFinite(number)) cfg.dotThickness = Math.round(number);
      return true;
    case "a":
      if (Number.isFinite(number)) cfg.dotOpacity = number;
      return true;
    case "m":
      cfg.overrideErrorOffset = flag;
      return true;
    default:
      return false;
  }
}

export function parseValorantCode(input: string): ParseResult {
  const text = input.trim();
  if (!text) return { ok: false, error: "Pegá un código de Valorant." };

  const tokens = text.split(";").map((token) => token.trim());
  if (tokens.length < 3) return { ok: false, error: "El código es demasiado corto." };

  const cfg = clone(VALORANT_DEFAULT);
  const warnings: string[] = [];
  let section: "primary" | "other" | null = tokens.includes("P") ? null : "primary";
  let index = tokens[0] === "0" ? 1 : 0;
  let recognized = 0;

  while (index < tokens.length) {
    const key = tokens[index];
    if (!key) {
      index += 1;
      continue;
    }
    if (key === "P") {
      section = "primary";
      index += 1;
      continue;
    }
    if (key === "A" || key === "S") {
      section = "other";
      if (!warnings.some((w) => w.startsWith("Se ignoró"))) {
        warnings.push("Se ignoró la sección de ADS/sniper: no aplica en el trainer.");
      }
      index += 1;
      continue;
    }
    if (key === "NAME") break;

    const value = tokens[index + 1];
    if (value === undefined) {
      return { ok: false, error: `La clave "${key}" no tiene valor.` };
    }
    if (section === "primary" && applyPrimaryKey(cfg, key, value)) {
      recognized += 1;
    }
    index += 2;
  }

  if (recognized === 0) {
    return { ok: false, error: "No se encontraron ajustes de mira en el código." };
  }

  return { ok: true, config: normalizeCrosshair(cfg), warnings };
}

export function exportValorantCode(input: ValorantCrosshair): string {
  const cfg = normalizeCrosshair(input);
  const parts: string[] = ["0", "P"];
  const add = (key: string, value: string | number): void => {
    parts.push(key, String(value));
  };
  const flag = (value: boolean): number => (value ? 1 : 0);

  add("c", cfg.colorIndex);
  if (cfg.colorIndex === CUSTOM_COLOR_INDEX) {
    add("u", `${cfg.customColor.toUpperCase()}FF`);
  }
  add("h", flag(cfg.outlines));
  add("t", cfg.outlineThickness);
  add("o", formatNumber(cfg.outlineOpacity));
  add("d", flag(cfg.dot));
  add("z", cfg.dotThickness);
  add("a", formatNumber(cfg.dotOpacity));
  add("m", flag(cfg.overrideErrorOffset));

  const addLine = (prefix: "0" | "1", line: ValorantLineSettings): void => {
    add(`${prefix}b`, flag(line.show));
    add(`${prefix}a`, formatNumber(line.opacity));
    add(`${prefix}l`, line.length);
    add(`${prefix}v`, line.linked ? line.length : line.vertical);
    add(`${prefix}g`, flag(!line.linked));
    add(`${prefix}t`, line.thickness);
    add(`${prefix}o`, line.offset);
    add(`${prefix}m`, flag(line.movementError));
    add(`${prefix}s`, formatNumber(line.movementMultiplier));
    add(`${prefix}f`, flag(line.firingError));
    add(`${prefix}e`, formatNumber(line.firingMultiplier));
  };

  addLine("0", cfg.inner);
  addLine("1", cfg.outer);
  return parts.join(";");
}
