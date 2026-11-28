import { refreshBestBadges } from "./badges";
import { byId } from "./dom";
import { MODE_LABELS } from "./labels";
import { loadBests, loadLastSessions, saveBest, saveLastSession } from "./storage";
import type { HudSnapshot } from "./types";

interface DeltaFormat {
  /** Renders a value in the stat's own unit (used by the tooltip). */
  format: (value: number) => string;
  /** Lower is better, e.g. reaction time. */
  invert?: boolean;
}

/**
 * Writes a percentage delta against the previous session into `el`.
 * Falls back to the absolute change when the previous value was zero, and to
 * an em dash when there is no baseline yet.
 */
function setDelta(
  el: HTMLElement,
  current: number | null,
  previous: number | null | undefined,
  fmt: DeltaFormat
): void {
  el.classList.remove("up", "down", "neutral", "muted");
  if (current === null || previous === null || previous === undefined) {
    el.textContent = "—";
    el.classList.add("muted");
    el.title = "Sin sesión anterior registrada en este modo.";
    return;
  }
  el.title = `Sesión anterior: ${fmt.format(previous)} · Ahora: ${fmt.format(current)}`;
  const diff = current - previous;
  if (Math.abs(diff) < 1e-6) {
    el.textContent = "sin cambios";
    el.classList.add("neutral");
    return;
  }
  const better = fmt.invert ? diff < 0 : diff > 0;
  el.classList.add(better ? "up" : "down");
  if (previous !== 0) {
    const pct = (diff / Math.abs(previous)) * 100;
    el.textContent = `${pct > 0 ? "+" : ""}${pct.toFixed(1)}%`;
  } else {
    el.textContent = `${diff > 0 ? "+" : ""}${fmt.format(diff)}`;
  }
}

/** Fills the post-round modal, records the score and stores the session baseline. */
export function renderSummary(hud: HudSnapshot): void {
  const menuOverlay = byId<HTMLElement>("menu-overlay");
  const summaryModal = byId<HTMLElement>("summary-modal");
  const sumTitle = byId<HTMLElement>("summary-title");
  const sumScore = byId<HTMLElement>("sum-score");
  const sumAcc = byId<HTMLElement>("sum-acc");
  const sumHits = byId<HTMLElement>("sum-hits");
  const sumExtraLabel = byId<HTMLElement>("sum-extra-label");
  const sumExtra = byId<HTMLElement>("sum-extra");
  const sumRecord = byId<HTMLElement>("sum-record");
  const sumScoreDelta = byId<HTMLElement>("sum-score-delta");
  const sumAccDelta = byId<HTMLElement>("sum-acc-delta");
  const sumHitsDelta = byId<HTMLElement>("sum-hits-delta");
  const sumExtraDelta = byId<HTMLElement>("sum-extra-delta");

  // Record must be read before saving the new score.
  const bests = loadBests();
  const previousBest = bests[hud.mode] ?? 0;
  const isRecord = hud.score > previousBest && hud.score > 0;
  saveBest(hud.mode, hud.score);
  refreshBestBadges();
  sumRecord.classList.toggle("hidden", !isRecord);

  const previous = loadLastSessions()[hud.mode];

  sumTitle.textContent = MODE_LABELS[hud.mode] || hud.mode;
  sumScore.textContent = String(hud.score);
  sumAcc.textContent = `${hud.accuracy_pct.toFixed(1)}%`;
  sumHits.textContent =
    hud.mode === "tracking" ? `${hud.tracking_pct.toFixed(1)}%` : `${hud.hits} / ${hud.shots}`;

  let extraCurrent: number | null = null;
  let extraFormat: (value: number) => string = (value) => String(Math.round(value));
  let extraInvert = false;

  if (hud.mode === "reflex" || hud.mode === "peeking") {
    sumExtraLabel.textContent =
      hud.mode === "peeking" ? "Peek-to-Hit prom." : "Reacción promedio";
    sumExtra.textContent =
      hud.avg_reaction_ms > 0 ? `${Math.round(hud.avg_reaction_ms)} ms` : "--";
    extraCurrent = hud.avg_reaction_ms > 0 ? hud.avg_reaction_ms : null;
    extraFormat = (value) => `${Math.round(value)} ms`;
    extraInvert = true;
  } else if (hud.mode === "ad_strafe") {
    sumExtraLabel.textContent = "Tiros en Deadzone";
    sumExtra.textContent = `${hud.counter_strafe_pct.toFixed(0)}%`;
    extraCurrent = hud.counter_strafe_pct;
    extraFormat = (value) => `${value.toFixed(1)}%`;
  } else {
    sumExtraLabel.textContent = "Mejor racha";
    sumExtra.textContent = String(hud.best_streak);
    extraCurrent = hud.best_streak;
    extraFormat = (value) => String(Math.round(value));
  }

  const hitsCurrent = hud.mode === "tracking" ? hud.tracking_pct : hud.hits;
  const hitsFormat =
    hud.mode === "tracking"
      ? (value: number) => `${value.toFixed(1)}%`
      : (value: number) => String(Math.round(value));

  setDelta(sumScoreDelta, hud.score, previous?.score, {
    format: (value) => String(Math.round(value)),
  });
  setDelta(sumAccDelta, hud.accuracy_pct, previous?.accuracy, {
    format: (value) => `${value.toFixed(1)}%`,
  });
  setDelta(sumHitsDelta, hitsCurrent, previous?.hits, { format: hitsFormat });
  setDelta(sumExtraDelta, extraCurrent, previous?.extra, {
    format: extraFormat,
    invert: extraInvert,
  });

  if (isRecord) {
    sumScoreDelta.title += ` · ¡Nuevo récord! (antes: ${previousBest})`;
  }

  saveLastSession(hud.mode, {
    score: hud.score,
    accuracy: hud.accuracy_pct,
    hits: hitsCurrent,
    extra: extraCurrent,
  });

  menuOverlay.classList.add("hidden");
  summaryModal.classList.remove("hidden");
}
