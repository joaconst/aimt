import { loadBests } from "./storage";

/** Updates the "Mejor: N" labels of every mode card. */
export function refreshBestBadges(): void {
  const bests = loadBests();
  document.querySelectorAll<HTMLElement>("[data-best]").forEach((el) => {
    const mode = el.dataset.best!;
    el.textContent = bests[mode] !== undefined ? `Mejor: ${bests[mode]}` : "Mejor: --";
  });
}
