import { loadBests, sessionKey } from "./storage";

const scoreFmt = new Intl.NumberFormat("es-AR");

/** Fills the best-mark cells of the mode sheet for the active duration. */
export function refreshBestBadges(duration = 60): void {
  const bests = loadBests();
  document.querySelectorAll<HTMLElement>("[data-best]").forEach((el) => {
    const mode = el.dataset.best!;
    const best = bests[sessionKey(mode, duration)];
    el.textContent = best !== undefined ? scoreFmt.format(best) : "—";
    el.classList.toggle("has-score", best !== undefined);
  });
}
