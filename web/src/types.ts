/** HUD numbers returned by the WASM engine every tick. */
export interface HudSnapshot {
  mode: string;
  active: boolean;
  finished: boolean;
  duration: number;
  time_remaining: number;
  score: number;
  hits: number;
  shots: number;
  misses: number;
  streak: number;
  best_streak: number;
  accuracy_pct: number;
  avg_reaction_ms: number;
  tracking_pct: number;
  speed_ratio: number;
  counter_strafe_accurate: boolean;
  counter_strafe_pct: number;
  counter_strafe_enabled: boolean;
  duel_remaining: number;
  duel_window: number;
  peek_state: "duel" | "";
  peeks: number;
  peek_wins: number;
  peek_failures: number;
  guide_pct: number;
  guide_off: boolean;
  beat_bpm: number;
  beat_avg_timing_ms: number;
  beat_last_timing_ms: number;
  beat_judgement: "perfect" | "good" | "ok" | "miss" | "";
  beat_perfect_pct: number;
  beat_notes_total: number;
  beat_notes_hit: number;
  beat_notes_missed: number;
  /** Round is live but the song waits for the centered start target. */
  beat_waiting: boolean;
}

export interface TickResult {
  hud: HudSnapshot;
  events: {
    shot_fired: boolean;
    hit: boolean;
    miss: boolean;
    move_penalty: boolean;
    tracking_tick: boolean;
    session_finished: boolean;
    /** Centered start target hit: song playback may begin at 0. */
    beat_start: boolean;
  };
}
