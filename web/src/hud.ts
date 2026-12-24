import type { CrosshairOverlay } from "./crosshair";
import { byId } from "./dom";
import { isTrackingMode, usesAdMovement } from "./labels";
import type { HudSnapshot } from "./types";

export interface HudController {
  update(hud: HudSnapshot, firingPulse: number, locked: boolean): void;
}

/** Owns the in-game HUD, strafe meter, reaction window and crosshair pulse. */
export function createHudController(crosshair: CrosshairOverlay): HudController {
  const hudTime = byId<HTMLElement>("hud-time");
  const hudScore = byId<HTMLElement>("hud-score");
  const hudAcc = byId<HTMLElement>("hud-acc");
  const hudExtraLabel = byId<HTMLElement>("hud-extra-label");
  const hudExtra = byId<HTMLElement>("hud-extra");
  const strafeHudEl = byId<HTMLElement>("strafe-hud");
  const strafeStatus = byId<HTMLElement>("strafe-status");
  const strafeBarFill = byId<HTMLElement>("strafe-bar-fill");
  const peekHud = byId<HTMLElement>("peek-hud");
  const peekHudLabel = byId<HTMLElement>("peek-hud-label");
  const peekBarFill = byId<HTMLElement>("peek-bar-fill");
  const peekStatus = byId<HTMLElement>("peek-status");
  const beatHudEl = byId<HTMLElement>("beat-hud");
  const beatStartHintEl = byId<HTMLElement>("beat-start-hint");
  const beatHudBpm = byId<HTMLElement>("beat-hud-bpm");
  const beatHudJudgement = byId<HTMLElement>("beat-hud-judgement");
  const beatHudTiming = byId<HTMLElement>("beat-hud-timing");

  return {
    update(hud: HudSnapshot, firingPulse: number, locked: boolean): void {
      hudTime.textContent = `${hud.time_remaining.toFixed(1)}s`;
      hudScore.textContent = String(hud.score);
      hudAcc.textContent = `${hud.accuracy_pct.toFixed(0)}%`;

      // Only Switching charges for leaving the flick corridor, so only it
      // paints the extra value red when the crosshair drifts off the line.
      hudExtra.classList.toggle("is-off-line", hud.mode === "switching" && hud.guide_off);

      if (hud.mode === "reflex" || hud.mode === "hold") {
        hudExtraLabel.textContent = "REACCIÓN";
        hudExtra.textContent =
          hud.avg_reaction_ms > 0 ? `${Math.round(hud.avg_reaction_ms)}ms` : "--";
      } else if (isTrackingMode(hud.mode)) {
        hudExtraLabel.textContent = "EN OBJETIVO";
        hudExtra.textContent = `${hud.tracking_pct.toFixed(0)}%`;
      } else if (hud.mode === "priority_switch") {
        hudExtraLabel.textContent = "FOCOS";
        hudExtra.textContent = String(hud.peek_wins);
      } else if (hud.mode === "switching") {
        hudExtraLabel.textContent = "LÍNEA";
        hudExtra.textContent = `${hud.guide_pct.toFixed(0)}%`;
      } else if (hud.mode === "beat" || hud.mode === "tempo") {
        hudExtraLabel.textContent = "TIMING";
        hudExtra.textContent =
          hud.beat_notes_hit > 0 ? `${Math.round(hud.beat_avg_timing_ms)}ms` : "--";
      } else {
        hudExtraLabel.textContent = "RACHA";
        hudExtra.textContent = String(hud.streak);
      }

      const beatVisible =
        locked && (hud.mode === "beat" || hud.mode === "tempo");
      beatHudEl.classList.toggle("hidden", !beatVisible);
      // While the starter target is up the song is silent at 0: point the
      // player to the centered target instead of leaving them guessing.
      // Tempo has its own random opener and no song, so no hint there.
      beatStartHintEl.classList.toggle(
        "hidden",
        !(beatVisible && hud.mode === "beat" && hud.beat_waiting)
      );
      if (beatVisible) {
        beatHudBpm.textContent =
          hud.beat_bpm > 0 ? `${hud.beat_bpm.toFixed(0)} BPM` : "-- BPM";
        const judgement = hud.beat_judgement;
        beatHudJudgement.textContent = judgement ? judgement.toUpperCase() : "—";
        beatHudJudgement.className = `beat-hud-judgement${
          judgement ? ` is-${judgement}` : ""
        }`;
        if (judgement) {
          const ms = Math.round(hud.beat_last_timing_ms);
          beatHudTiming.textContent = `${ms > 0 ? "+" : ""}${ms} ms`;
        } else {
          beatHudTiming.textContent = "-- ms";
        }
      }

      const movementMode = usesAdMovement(hud.mode);
      strafeHudEl.classList.toggle("hidden", !movementMode || !locked);
      if (movementMode) {
        const pct = Math.round(hud.speed_ratio * 100);
        strafeBarFill.style.width = `${pct}%`;
        if (hud.mode === "strafe_track") {
          // Points only count while moving, so the meter doubles as the drill
          // indicator instead of a deadzone check.
          const moving = hud.speed_ratio > 0.22;
          strafeBarFill.style.backgroundColor = moving ? "var(--ok)" : "var(--accent)";
          strafeStatus.textContent = moving ? "TRACKEANDO" : "QUIETO";
          strafeStatus.className = `strafe-badge ${moving ? "ok" : "warn"}`;
        } else {
          strafeBarFill.style.backgroundColor = hud.counter_strafe_accurate
            ? "var(--ok)"
            : "var(--accent)";
          strafeStatus.textContent = hud.counter_strafe_accurate ? "PRECISO" : "MOVIMIENTO";
          strafeStatus.className = `strafe-badge ${
            hud.counter_strafe_accurate ? "ok" : "warn"
          }`;
        }
      }

      const duelVisible = hud.peek_state === "duel";

      peekHud.classList.toggle("hidden", !duelVisible || !locked);
      if (duelVisible) {
        peekHudLabel.textContent = "VENTANA DE REACCIÓN";
        const ratio =
          hud.duel_window > 0
            ? Math.max(0, Math.min(1, hud.duel_remaining / hud.duel_window))
            : 0;
        peekBarFill.style.width = `${Math.round(ratio * 100)}%`;
        peekBarFill.style.backgroundColor =
          ratio > 0.5 ? "var(--ok)" : ratio > 0.25 ? "#f5b942" : "var(--accent)";
        peekStatus.textContent = `${Math.max(0, Math.round(hud.duel_remaining * 1000))} ms`;
        peekStatus.className = `strafe-badge ${ratio < 0.3 ? "warn" : "ok"}`;
      }

      crosshair.apply(hud.speed_ratio, firingPulse);
    },
  };
}
