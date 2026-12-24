import { refreshBestBadges } from "./badges";
import { getBeatSong } from "./beat-context";
import { byId } from "./dom";
import { mountFriendsPanel } from "./friends-panel";
import { recordHudSession } from "./history";
import { isTrackingMode, MODE_LABELS } from "./labels";
import { createProgressPanel, type ProgressPanel } from "./progress";
import { extraStat, extraValue, hitsFormat, hitsValue } from "./session-stats";
import {
  loadBests,
  loadLastSessions,
  saveBest,
  saveLastSession,
  sessionKey,
} from "./storage";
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

let summaryProgress: ProgressPanel | null = null;

/** Fills the post-round modal, records the score and stores the session baseline. */
export function renderSummary(hud: HudSnapshot, menuDuration = hud.duration): void {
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
  const sumPeekLine = byId<HTMLElement>("sum-peek-line");
  const sumFriends = byId<HTMLElement>("sum-friends");
  const sumCompareNote = byId<HTMLElement>("sum-compare-note");

  const duration = Math.round(hud.duration);
  const key = sessionKey(hud.mode, duration);
  const isBeat = hud.mode === "beat";
  const isTempo = hud.mode === "tempo";

  // Record must be read before saving the new score.
  const bests = loadBests();
  const previousBest = bests[key] ?? 0;
  const isRecord = hud.score > previousBest && hud.score > 0;
  saveBest(hud.mode, hud.score, duration);
  refreshBestBadges(menuDuration);
  sumRecord.classList.toggle("hidden", !isRecord);

  const previous = loadLastSessions()[key];

  const beatSong = isBeat ? getBeatSong() : null;
  sumTitle.textContent = isBeat
    ? `${MODE_LABELS.beat} · ${beatSong?.name ?? "Canción"}`
    : `${MODE_LABELS[hud.mode] || hud.mode} · ${duration}s`;
  sumCompareNote.textContent = isBeat
    ? "Deltas comparados con tu última sesión de esta canción."
    : "Deltas comparados con tu última sesión de este modo y duración.";
  sumScore.textContent = String(hud.score);
  sumAcc.textContent = `${hud.accuracy_pct.toFixed(1)}%`;
  sumHits.textContent = isTrackingMode(hud.mode)
    ? `${hud.tracking_pct.toFixed(1)}%`
    : `${hud.hits} / ${hud.shots}`;

  const isHold = hud.mode === "hold" || hud.mode === "priority_switch";
  const isSwitching = hud.mode === "switching";
  sumPeekLine.classList.toggle(
    "hidden",
    !isHold && !isSwitching && !isBeat && !isTempo
  );
  if (isSwitching) {
    sumPeekLine.textContent = `Línea guía: ${hud.guide_pct.toFixed(1)}%`;
  } else if (isHold) {
    sumPeekLine.textContent = `Apariciones: ${hud.peeks} · Resueltas: ${hud.peek_wins} · Fallos: ${hud.peek_failures}`;
  } else if (isBeat) {
    sumPeekLine.textContent = `Perfectos: ${hud.beat_perfect_pct.toFixed(0)}% · Beats: ${hud.beat_notes_total} · Errados: ${hud.beat_notes_missed}`;
  } else if (isTempo) {
    sumPeekLine.textContent = `Perfectos: ${hud.beat_perfect_pct.toFixed(0)}% · Objetivos: ${hud.beat_notes_total} · Errados: ${hud.beat_notes_missed}`;
  }

  const extra = extraStat(hud.mode);
  const extraCurrent = extraValue(hud);

  sumExtraLabel.textContent = extra.label;
  sumExtra.textContent = extraCurrent === null ? "--" : extra.format(extraCurrent);

  const hitsCurrent = hitsValue(hud);
  const formatHits = hitsFormat(hud.mode);

  setDelta(sumScoreDelta, hud.score, previous?.score, {
    format: (value) => String(Math.round(value)),
  });
  setDelta(sumAccDelta, hud.accuracy_pct, previous?.accuracy, {
    format: (value) => `${value.toFixed(1)}%`,
  });
  setDelta(sumHitsDelta, hitsCurrent, previous?.hits, { format: formatHits });
  setDelta(sumExtraDelta, extraCurrent, previous?.extra, {
    format: extra.format,
    invert: extra.lowerIsBetter,
  });

  if (isRecord) {
    sumScoreDelta.title += ` · ¡Nuevo récord! (antes: ${previousBest})`;
  }

  saveLastSession(
    hud.mode,
    {
      score: hud.score,
      accuracy: hud.accuracy_pct,
      hits: hitsCurrent,
      extra: extraCurrent,
    },
    duration
  );

  recordHudSession(hud);

  if (!summaryProgress) {
    summaryProgress = createProgressPanel(byId("sum-progress"), {
      height: 96,
      variant: "summary",
    });
  }
  summaryProgress.render(hud.mode, duration);

  // Uploads the round (best score only) and reads the friends board for this
  // exact mode + duration. Failures stay local to this section. Rhythm rounds
  // stay out of the friends ranking (per-song records are local only).
  sumFriends.classList.toggle("hidden", isBeat);
  if (!isBeat) {
    mountFriendsPanel(sumFriends, hud.mode, duration, {
      submit: hud,
      limit: 5,
      variant: "summary",
    });
  }

  menuOverlay.classList.add("hidden");
  summaryModal.classList.remove("hidden");

  // Do not let a keyboard activation of the old button (or Enter/Space) fire
  // anything: focus moves to the dialog itself.
  if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
  const panel = summaryModal.querySelector<HTMLElement>(".summary-panel");
  panel?.focus({ preventScroll: true });
}
