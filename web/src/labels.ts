export type ModeCategory = "static" | "dynamic" | "tracking" | "movement";

export const CATEGORY_LABELS: Record<ModeCategory, string> = {
  static: "Precisión estática",
  dynamic: "Clicking dinámico",
  tracking: "Tracking",
  movement: "Movimiento y ángulos",
};

export interface ModeMeta {
  label: string;
  category: ModeCategory;
  description: string;
  /** Marks a fresh mode with a "+" in the menu and the hero. */
  isNew?: boolean;
}

/** Single source for the menu sheet, the hero and the labels used elsewhere. */
export const MODE_META: Record<string, ModeMeta> = {
  aim_grid: {
    label: "Gridshot",
    category: "static",
    description: "3 objetivos en cuadrícula. Velocidad y flicks.",
  },
  aim_grid_3x3: {
    label: "Gridshot 3×3",
    category: "static",
    description: "Bloque compacto con respawn en slot libre.",
  },
  headhunter: {
    label: "Headhunter",
    category: "static",
    description: "Un objetivo por vez a altura de cabeza.",
  },
  one_tap: {
    label: "One Tap",
    category: "static",
    description: "Un tiro por objetivo: esperá el cadence y tocá una vez.",
    isNew: true,
  },
  headshot_only: {
    label: "Headshot Only",
    category: "static",
    description: "Solo la cabeza cuenta: el cuerpo come bala y no mata.",
    isNew: true,
  },
  aim_micro: {
    label: "Micro-Flick",
    category: "static",
    description: "Objetivos chicos a media y larga distancia.",
  },
  micro_cluster: {
    label: "Micro Cluster",
    category: "static",
    description: "Dos blancos diminutos en un cluster fijo.",
  },
  range: {
    label: "Static Bots",
    category: "static",
    description: "Pared de 24 bots. Limpiá todo para terminar.",
  },
  variety: {
    label: "Variety",
    category: "dynamic",
    description: "Tamaños y distancias mezclados en pantalla.",
  },
  grow: {
    label: "Grow",
    category: "dynamic",
    description: "Aparecen chicos y crecen; más chicos, más puntos.",
  },
  reflex: {
    label: "Reflejos",
    category: "dynamic",
    description: "Un objetivo aleatorio durante 0,75 s.",
  },
  dynamic: {
    label: "Dynamic Click",
    category: "dynamic",
    description: "Strafea, frena y desaparece. Click en ventana.",
  },
  bounce: {
    label: "Bounce",
    category: "dynamic",
    description: "Bots con gravedad. Derribalos en el aire.",
  },
  switching: {
    label: "Switching",
    category: "dynamic",
    description: "Solo el resaltado cuenta. Cambiá de objetivo.",
  },
  priority_switch: {
    label: "Priority Switch",
    category: "dynamic",
    description: "El resaltado tiene reloj: limpialo antes de que escape.",
    isNew: true,
  },
  tracking: {
    label: "Tracking",
    category: "tracking",
    description: "Seguimiento continuo con cambios de dirección.",
  },
  strafe_track: {
    label: "Strafe Track",
    category: "tracking",
    description: "Trackeá mientras te movés; quieto no suma.",
    isNew: true,
  },
  reactive_track: {
    label: "Reactive Track",
    category: "tracking",
    description: "Esquives, reversiones y teletransportes cortos.",
  },
  ad_strafe: {
    label: "A-D Strafe",
    category: "movement",
    description: "Movimiento lateral con counter-strafe.",
  },
  hold: {
    label: "Angle Hold",
    category: "movement",
    description: "Rendija angosta: dispará antes de que cruce.",
  },
  peek_clear: {
    label: "Peek & Clear",
    category: "movement",
    description: "Cobertura central: asomá, limpiá el ángulo y cruzá al otro lado.",
    isNew: true,
  },
  stop_tap: {
    label: "Stop & Tap",
    category: "movement",
    description: "Strafiá, frená con counter-strafe y dispará en deadzone.",
    isNew: true,
  },
  jiggle_peek: {
    label: "Jiggle Peek",
    category: "movement",
    description: "Asomate, dispará y volvé a cubierto antes del próximo bot.",
    isNew: true,
  },
  angle_clear: {
    label: "Angle Clear",
    category: "movement",
    description: "Cobertura ancha: limpiá los ángulos escondidos de cada lado.",
    isNew: true,
  },
};

/** Kept for the summary, HUD and older call sites. */
export const MODE_LABELS: Record<string, string> = Object.fromEntries(
  Object.entries(MODE_META).map(([mode, meta]) => [mode, meta.label])
);

/** Modes scored by holding the crosshair on a target instead of clicking it. */
export function isTrackingMode(mode: string): boolean {
  return mode === "tracking" || mode === "reactive_track" || mode === "strafe_track";
}

/** Modes played with A/D strafing and the counter-strafe meter. */
export function usesAdMovement(mode: string): boolean {
  return (
    mode === "ad_strafe" ||
    mode === "peek_clear" ||
    mode === "stop_tap" ||
    mode === "strafe_track" ||
    mode === "jiggle_peek" ||
    mode === "angle_clear"
  );
}
