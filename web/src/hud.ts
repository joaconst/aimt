import type { CrosshairOverlay } from "./crosshair";
import { byId } from "./dom";
import type { HudSnapshot } from "./types";

export interface HudController {
  update(hud: HudSnapshot, firingPulse: number, locked: boolean): void;
}

/** Owns the in-game HUD, strafe meter, peek duel meter and crosshair pulse. */
export function createHudController(crosshair: CrosshairOverlay): HudController {
  const hudTime = byId<HTMLElement>("hud-time");
  const hudScore = byId<HTMLElement>("hud-score");
  const hudAcc = byId<HTMLElement>("hud-acc");
  const hudExtraLabel = byId<HTMLElement>("hud-extra-label");
  const hudExtra = byId<HTMLElement>("hud-extra");
  const livesPill = byId<HTMLElement>("hud-lives-pill");
  const livesEl = byId<HTMLElement>("hud-lives");
  const strafeHudEl = byId<HTMLElement>("strafe-hud");
  const strafeStatus = byId<HTMLElement>("strafe-status");
  const strafeBarFill = byId<HTMLElement>("strafe-bar-fill");
  const peekHud = byId<HTMLElement>("peek-hud");
  const peekHudLabel = byId<HTMLElement>("peek-hud-label");
  const peekBarFill = byId<HTMLElement>("peek-bar-fill");
  const peekStatus = byId<HTMLElement>("peek-status");
  const peekReturn = byId<HTMLElement>("peek-return");

  return {
    update(hud: HudSnapshot, firingPulse: number, locked: boolean): void {
      hudTime.textContent = `${hud.time_remaining.toFixed(1)}s`;
      hudScore.textContent = String(hud.score);
      hudAcc.textContent = `${hud.accuracy_pct.toFixed(0)}%`;

      if (hud.mode === "reflex" || hud.mode === "peeking" || hud.mode === "hold") {
        hudExtraLabel.textContent = hud.mode === "peeking" ? "EXPOSICIÓN" : "REACCIÓN";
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

      const isPeeking = hud.mode === "peeking";
      const isHold = hud.mode === "hold";
      const duelVisible =
        (isPeeking && (hud.peek_state === "duel" || hud.peek_state === "armed")) ||
        (isHold && hud.peek_state === "duel");

      livesPill.classList.toggle("hidden", !isPeeking);
      if (isPeeking) {
        const filled = Math.max(0, Math.min(3, hud.lives));
        livesEl.textContent = "●".repeat(filled) + "○".repeat(3 - filled);
        livesEl.classList.toggle("danger", filled <= 1);
      }

      peekHud.classList.toggle("hidden", !duelVisible || !locked);
      if (duelVisible) {
        peekHudLabel.textContent = isHold ? "VENTANA DE REACCIÓN" : "VENTANA DE DUELO";
        const ratio =
          hud.duel_window > 0
            ? Math.max(0, Math.min(1, hud.duel_remaining / hud.duel_window))
            : 0;
        peekBarFill.style.width = `${Math.round(ratio * 100)}%`;
        peekBarFill.style.backgroundColor =
          ratio > 0.5 ? "var(--ok)" : ratio > 0.25 ? "#f5b942" : "var(--accent)";
        peekStatus.textContent = isHold
          ? `${Math.max(0, Math.round(hud.duel_remaining * 1000))} ms`
          : hud.peek_state === "armed"
            ? "ASÓMATE"
            : `${Math.max(0, Math.round(hud.duel_remaining * 1000))} ms`;
        peekStatus.className = `strafe-badge ${
          hud.peek_state === "duel" && ratio < 0.3 ? "warn" : "ok"
        }`;
      }

      peekReturn.classList.toggle(
        "hidden",
        !(isPeeking && hud.peek_state === "return") || !locked
      );

      crosshair.apply(hud.speed_ratio, firingPulse);
    },
  };
}
