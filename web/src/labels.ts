export type ModeCategory = "static" | "dynamic" | "tracking" | "movement" | "rhythm";

export const CATEGORY_LABELS: Record<ModeCategory, string> = {
  static: "Precisión estática",
  dynamic: "Clicking dinámico",
  tracking: "Tracking",
  movement: "Movimiento y ángulos",
  rhythm: "Ritmo",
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
  headshot_only: {
    label: "Headhunter Mini",
    category: "static",
    description: "Solo la cabeza: un bot chiquito, sin cuerpo.",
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
    description: "Solo el resaltado cuenta. Seguí el canal hasta el próximo.",
  },
  priority_switch: {
    label: "Priority Switch",
    category: "dynamic",
    description: "El resaltado tiene reloj: limpialo antes de que escape.",
  },
  tempo: {
    label: "Tempo",
    category: "dynamic",
    description: "Ritmo fijo sin canción: objetivos rápidos y al azar al compás.",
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
  beat: {
    label: "Ritmo",
    category: "rhythm",
    description: "Elegí una canción y derribá objetivos al beat.",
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
  return mode === "ad_strafe" || mode === "strafe_track";
}
