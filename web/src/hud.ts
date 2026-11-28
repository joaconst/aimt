import type { CrosshairOverlay } from "./crosshair";
import { byId } from "./dom";
import type { HudSnapshot } from "./types";

export interface HudController {
  update(hud: HudSnapshot, firingPulse: number, locked: boolean): void;
}

/** Owns the in-game HUD, strafe meter and crosshair pulse. */
export function createHudController(crosshair: CrosshairOverlay): HudController {
  const hudTime = byId<HTMLElement>("hud-time");
  const hudScore = byId<HTMLElement>("hud-score");
  const hudAcc = byId<HTMLElement>("hud-acc");
  const hudExtraLabel = byId<HTMLElement>("hud-extra-label");
  const hudExtra = byId<HTMLElement>("hud-extra");
  const strafeHudEl = byId<HTMLElement>("strafe-hud");
  const strafeStatus = byId<HTMLElement>("strafe-status");
  const strafeBarFill = byId<HTMLElement>("strafe-bar-fill");

  return {
    update(hud: HudSnapshot, firingPulse: number, locked: boolean): void {
      hudTime.textContent = `${hud.time_remaining.toFixed(1)}s`;
      hudScore.textContent = String(hud.score);
      hudAcc.textContent = `${hud.accuracy_pct.toFixed(0)}%`;

      if (hud.mode === "reflex" || hud.mode === "peeking") {
        hudExtraLabel.textContent = hud.mode === "peeking" ? "PEEK MS" : "REACCIÓN";
        hudExtra.textContent =
          hud.avg_reaction_ms > 0 ? `${Math.round(hud.avg_reaction_ms)}ms` : "--";
      } else if (hud.mode === "tracking") {
        hudExtraLabel.textContent = "EN OBJETIVO";
        hudExtra.textContent = `${hud.tracking_pct.toFixed(0)}%`;
      } else {
        hudExtraLabel.textContent = "RACHA";
        hudExtra.textContent = String(hud.streak);
      }

      const movementMode = hud.mode === "ad_strafe" || hud.mode === "peeking";
      strafeHudEl.classList.toggle("hidden", !movementMode || !locked);
      if (movementMode) {
        const pct = Math.round(hud.speed_ratio * 100);
        strafeBarFill.style.width = `${pct}%`;
        strafeBarFill.style.backgroundColor = hud.counter_strafe_accurate
          ? "var(--ok)"
          : "var(--accent)";
        strafeStatus.textContent = hud.counter_strafe_accurate ? "PRECISO" : "MOVIMIENTO";
        strafeStatus.className = `strafe-badge ${hud.counter_strafe_accurate ? "ok" : "warn"}`;
      }

      crosshair.apply(hud.speed_ratio, firingPulse);
    },
  };
}
