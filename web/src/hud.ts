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

  return {
    update(hud: HudSnapshot, firingPulse: number, locked: boolean): void {
      hudTime.textContent = `${hud.time_remaining.toFixed(1)}s`;
      hudScore.textContent = String(hud.score);
      hudAcc.textContent = `${hud.accuracy_pct.toFixed(0)}%`;

      // Only Switching charges for leaving the flick corridor, so only it
      // paints the extra value red when the crosshair drifts off the line.
      hudExtra.classList.toggle("is-off-line", hud.mode === "switching" && hud.guide_off);

      if (
        hud.mode === "reflex" ||
        hud.mode === "hold" ||
        hud.mode === "peek_clear" ||
        hud.mode === "stop_tap" ||
        hud.mode === "jiggle_peek"
      ) {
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
      } else {
        hudExtraLabel.textContent = "RACHA";
        hudExtra.textContent = String(hud.streak);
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
      const hideVisible = hud.peek_state === "hide";

      peekHud.classList.toggle("hidden", !(duelVisible || hideVisible) || !locked);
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
      } else if (hideVisible) {
        peekHudLabel.textContent = "JIGGLE PEEK";
        peekBarFill.style.width = "100%";
        peekBarFill.style.backgroundColor = "var(--accent)";
        peekStatus.textContent = "OCULTATE";
        peekStatus.className = "strafe-badge warn";
      }

      crosshair.apply(hud.speed_ratio, firingPulse);
    },
  };
}
