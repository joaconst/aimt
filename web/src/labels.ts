export const MODE_LABELS: Record<string, string> = {
  aim_grid: "Gridshot",
  aim_grid_3x3: "Gridshot 3×3",
  headhunter: "Headhunter",
  variety: "Variety",
  grow: "Grow",
  aim_micro: "Micro-Flick",
  tracking: "Tracking",
  reflex: "Reflejos",
  ad_strafe: "A-D Strafe",
  hold: "Angle Hold",
  dynamic: "Dynamic Click",
  switching: "Switching",
  reactive_track: "Reactive Track",
  bounce: "Bounce",
  micro_cluster: "Micro Cluster",
  range: "Static Bots",
};

/** Modes scored by holding the crosshair on a target instead of clicking it. */
export function isTrackingMode(mode: string): boolean {
  return mode === "tracking" || mode === "reactive_track";
}
