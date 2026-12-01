import { loadBests, sessionKey } from "./storage";

/** Updates the "Mejor Ns" labels of every mode card for the active duration. */
export function refreshBestBadges(duration = 60): void {
  const bests = loadBests();
  document.querySelectorAll<HTMLElement>("[data-best]").forEach((el) => {
    const mode = el.dataset.best!;
    const best = bests[sessionKey(mode, duration)];
    el.textContent = best !== undefined ? `Mejor ${duration}s: ${best}` : `Mejor ${duration}s: --`;
  });
}
