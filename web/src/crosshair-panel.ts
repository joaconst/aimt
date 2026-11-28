import type { CrosshairOverlay } from "./crosshair";
import { byId } from "./dom";
import { saveCrosshair } from "./storage";
import {
  DEFAULT_CROSSHAIR,
  exportValorantCode,
  formatNumber,
  normalizeCrosshair,
  parseValorantCode,
  type ValorantCrosshair,
  type ValorantLineSettings,
} from "./valorantCrosshair";

/** Wires the Valorant-compatible crosshair editor tab. */
export function setupCrosshairEditor(
  crosshair: CrosshairOverlay,
  initial: ValorantCrosshair
): void {
  let chConfig = initial;

  const chCode = byId<HTMLInputElement>("ch-code");
  const chStatus = byId<HTMLSpanElement>("ch-status");
  const chColor = byId<HTMLSelectElement>("ch-color");
  const chCustom = byId<HTMLInputElement>("ch-custom");
  const chCustomRow = byId<HTMLElement>("ch-custom-row");
  const chOutlines = byId<HTMLInputElement>("ch-outlines");
  const chOutlineOpacity = byId<HTMLInputElement>("ch-outline-opacity");
  const chOutlineThickness = byId<HTMLInputElement>("ch-outline-thickness");
  const chDot = byId<HTMLInputElement>("ch-dot");
  const chDotOpacity = byId<HTMLInputElement>("ch-dot-opacity");
  const chDotThickness = byId<HTMLInputElement>("ch-dot-thickness");
  const chOverrideError = byId<HTMLInputElement>("ch-override-error");

  const chInnerShow = byId<HTMLInputElement>("ch-inner-show");
  const chInnerLinked = byId<HTMLInputElement>("ch-inner-linked");
  const chInnerOpacity = byId<HTMLInputElement>("ch-inner-opacity");
  const chInnerLength = byId<HTMLInputElement>("ch-inner-length");
  const chInnerVertical = byId<HTMLInputElement>("ch-inner-vertical");
  const chInnerThickness = byId<HTMLInputElement>("ch-inner-thickness");
  const chInnerOffset = byId<HTMLInputElement>("ch-inner-offset");
  const chInnerMove = byId<HTMLInputElement>("ch-inner-move");
  const chInnerMoveMult = byId<HTMLInputElement>("ch-inner-move-mult");
  const chInnerFire = byId<HTMLInputElement>("ch-inner-fire");
  const chInnerFireMult = byId<HTMLInputElement>("ch-inner-fire-mult");

  const chOuterShow = byId<HTMLInputElement>("ch-outer-show");
  const chOuterLinked = byId<HTMLInputElement>("ch-outer-linked");
  const chOuterOpacity = byId<HTMLInputElement>("ch-outer-opacity");
  const chOuterLength = byId<HTMLInputElement>("ch-outer-length");
  const chOuterVertical = byId<HTMLInputElement>("ch-outer-vertical");
  const chOuterThickness = byId<HTMLInputElement>("ch-outer-thickness");
  const chOuterOffset = byId<HTMLInputElement>("ch-outer-offset");
  const chOuterMove = byId<HTMLInputElement>("ch-outer-move");
  const chOuterMoveMult = byId<HTMLInputElement>("ch-outer-move-mult");
  const chOuterFire = byId<HTMLInputElement>("ch-outer-fire");
  const chOuterFireMult = byId<HTMLInputElement>("ch-outer-fire-mult");

  const chInputs: Array<HTMLInputElement | HTMLSelectElement> = [
    chColor,
    chCustom,
    chOutlines,
    chOutlineOpacity,
    chOutlineThickness,
    chDot,
    chDotOpacity,
    chDotThickness,
    chOverrideError,
    chInnerShow,
    chInnerLinked,
    chInnerOpacity,
    chInnerLength,
    chInnerVertical,
    chInnerThickness,
    chInnerOffset,
    chInnerMove,
    chInnerMoveMult,
    chInnerFire,
    chInnerFireMult,
    chOuterShow,
    chOuterLinked,
    chOuterOpacity,
    chOuterLength,
    chOuterVertical,
    chOuterThickness,
    chOuterOffset,
    chOuterMove,
    chOuterMoveMult,
    chOuterFire,
    chOuterFireMult,
  ];

  const outputPairs: Array<[HTMLInputElement, HTMLOutputElement]> = [
    [chOutlineOpacity, byId<HTMLOutputElement>("ch-outline-opacity-out")],
    [chOutlineThickness, byId<HTMLOutputElement>("ch-outline-thickness-out")],
    [chDotOpacity, byId<HTMLOutputElement>("ch-dot-opacity-out")],
    [chDotThickness, byId<HTMLOutputElement>("ch-dot-thickness-out")],
    [chInnerOpacity, byId<HTMLOutputElement>("ch-inner-opacity-out")],
    [chInnerLength, byId<HTMLOutputElement>("ch-inner-length-out")],
    [chInnerVertical, byId<HTMLOutputElement>("ch-inner-vertical-out")],
    [chInnerThickness, byId<HTMLOutputElement>("ch-inner-thickness-out")],
    [chInnerOffset, byId<HTMLOutputElement>("ch-inner-offset-out")],
    [chInnerMoveMult, byId<HTMLOutputElement>("ch-inner-move-mult-out")],
    [chInnerFireMult, byId<HTMLOutputElement>("ch-inner-fire-mult-out")],
    [chOuterOpacity, byId<HTMLOutputElement>("ch-outer-opacity-out")],
    [chOuterLength, byId<HTMLOutputElement>("ch-outer-length-out")],
    [chOuterVertical, byId<HTMLOutputElement>("ch-outer-vertical-out")],
    [chOuterThickness, byId<HTMLOutputElement>("ch-outer-thickness-out")],
    [chOuterOffset, byId<HTMLOutputElement>("ch-outer-offset-out")],
    [chOuterMoveMult, byId<HTMLOutputElement>("ch-outer-move-mult-out")],
    [chOuterFireMult, byId<HTMLOutputElement>("ch-outer-fire-mult-out")],
  ];

  const num = (el: HTMLInputElement | HTMLSelectElement): number => Number(el.value);

  function readLine(
    show: HTMLInputElement,
    linked: HTMLInputElement,
    opacity: HTMLInputElement,
    length: HTMLInputElement,
    vertical: HTMLInputElement,
    thickness: HTMLInputElement,
    offset: HTMLInputElement,
    movementError: HTMLInputElement,
    movementMultiplier: HTMLInputElement,
    firingError: HTMLInputElement,
    firingMultiplier: HTMLInputElement
  ): ValorantLineSettings {
    return {
      show: show.checked,
      linked: linked.checked,
      opacity: num(opacity),
      length: num(length),
      vertical: num(vertical),
      thickness: num(thickness),
      offset: num(offset),
      movementError: movementError.checked,
      movementMultiplier: num(movementMultiplier),
      firingError: firingError.checked,
      firingMultiplier: num(firingMultiplier),
    };
  }

  function readCrosshairUi(): ValorantCrosshair {
    return normalizeCrosshair({
      version: 2,
      colorIndex: num(chColor),
      customColor: chCustom.value.replace("#", "").toUpperCase(),
      outlines: chOutlines.checked,
      outlineOpacity: num(chOutlineOpacity),
      outlineThickness: num(chOutlineThickness),
      dot: chDot.checked,
      dotOpacity: num(chDotOpacity),
      dotThickness: num(chDotThickness),
      overrideErrorOffset: chOverrideError.checked,
      inner: readLine(
        chInnerShow,
        chInnerLinked,
        chInnerOpacity,
        chInnerLength,
        chInnerVertical,
        chInnerThickness,
        chInnerOffset,
        chInnerMove,
        chInnerMoveMult,
        chInnerFire,
        chInnerFireMult
      ),
      outer: readLine(
        chOuterShow,
        chOuterLinked,
        chOuterOpacity,
        chOuterLength,
        chOuterVertical,
        chOuterThickness,
        chOuterOffset,
        chOuterMove,
        chOuterMoveMult,
        chOuterFire,
        chOuterFireMult
      ),
    });
  }

  function writeLine(
    line: ValorantLineSettings,
    show: HTMLInputElement,
    linked: HTMLInputElement,
    opacity: HTMLInputElement,
    length: HTMLInputElement,
    vertical: HTMLInputElement,
    thickness: HTMLInputElement,
    offset: HTMLInputElement,
    movementError: HTMLInputElement,
    movementMultiplier: HTMLInputElement,
    firingError: HTMLInputElement,
    firingMultiplier: HTMLInputElement
  ): void {
    show.checked = line.show;
    linked.checked = line.linked;
    opacity.value = String(line.opacity);
    length.value = String(line.length);
    vertical.value = String(line.vertical);
    thickness.value = String(line.thickness);
    offset.value = String(line.offset);
    movementError.checked = line.movementError;
    movementMultiplier.value = String(line.movementMultiplier);
    firingError.checked = line.firingError;
    firingMultiplier.value = String(line.firingMultiplier);
  }

  function refreshCrosshairUi(): void {
    chCustomRow.classList.toggle("hidden", chConfig.colorIndex !== 8);
    chInnerVertical.disabled = chConfig.inner.linked;
    chOuterVertical.disabled = chConfig.outer.linked;
    for (const [input, output] of outputPairs) {
      output.value = formatNumber(Number(input.value));
    }
  }

  function writeCrosshairUi(cfg: ValorantCrosshair): void {
    chColor.value = String(cfg.colorIndex);
    chCustom.value = `#${cfg.customColor}`;
    chOutlines.checked = cfg.outlines;
    chOutlineOpacity.value = String(cfg.outlineOpacity);
    chOutlineThickness.value = String(cfg.outlineThickness);
    chDot.checked = cfg.dot;
    chDotOpacity.value = String(cfg.dotOpacity);
    chDotThickness.value = String(cfg.dotThickness);
    chOverrideError.checked = cfg.overrideErrorOffset;
    writeLine(
      cfg.inner,
      chInnerShow,
      chInnerLinked,
      chInnerOpacity,
      chInnerLength,
      chInnerVertical,
      chInnerThickness,
      chInnerOffset,
      chInnerMove,
      chInnerMoveMult,
      chInnerFire,
      chInnerFireMult
    );
    writeLine(
      cfg.outer,
      chOuterShow,
      chOuterLinked,
      chOuterOpacity,
      chOuterLength,
      chOuterVertical,
      chOuterThickness,
      chOuterOffset,
      chOuterMove,
      chOuterMoveMult,
      chOuterFire,
      chOuterFireMult
    );
    refreshCrosshairUi();
  }

  function syncCrosshair(): void {
    if (chInnerLinked.checked) chInnerVertical.value = chInnerLength.value;
    if (chOuterLinked.checked) chOuterVertical.value = chOuterLength.value;
    chConfig = readCrosshairUi();
    refreshCrosshairUi();
    crosshair.updateConfig(chConfig);
    saveCrosshair(chConfig);
  }

  function setChStatus(message: string, kind: "ok" | "err" | "" = ""): void {
    chStatus.textContent = message;
    chStatus.className = `ch-status ${kind}`.trim();
  }

  function setCodeText(code: string): void {
    chCode.value = code;
    chCode.scrollLeft = 0;
  }

  function importCrosshairCode(): void {
    const result = parseValorantCode(chCode.value);
    if (!result.ok) {
      setChStatus(result.error, "err");
      return;
    }
    chConfig = result.config;
    writeCrosshairUi(chConfig);
    crosshair.updateConfig(chConfig);
    saveCrosshair(chConfig);
    setCodeText(exportValorantCode(chConfig));
    setChStatus(
      result.warnings.length > 0 ? `Importado. ${result.warnings.join(" ")}` : "Código importado.",
      "ok"
    );
  }

  async function exportCrosshairCode(): Promise<void> {
    const code = exportValorantCode(chConfig);
    setCodeText(code);
    try {
      await navigator.clipboard.writeText(code);
      setChStatus("Código exportado y copiado.", "ok");
    } catch {
      chCode.focus();
      chCode.select();
      setChStatus("Código generado: copialo con Ctrl+C.", "ok");
    }
  }

  function resetCrosshair(): void {
    chConfig = normalizeCrosshair(DEFAULT_CROSSHAIR);
    writeCrosshairUi(chConfig);
    crosshair.updateConfig(chConfig);
    saveCrosshair(chConfig);
    setCodeText(exportValorantCode(chConfig));
    setChStatus("Mira restablecida.", "ok");
  }

  for (const el of chInputs) el.addEventListener("input", syncCrosshair);
  chCode.addEventListener("keydown", (event) => {
    if (event.key === "Enter") {
      event.preventDefault();
      importCrosshairCode();
    }
  });
  byId<HTMLButtonElement>("ch-import").addEventListener("click", importCrosshairCode);
  byId<HTMLButtonElement>("ch-export").addEventListener("click", () => {
    void exportCrosshairCode();
  });
  byId<HTMLButtonElement>("ch-reset").addEventListener("click", resetCrosshair);

  writeCrosshairUi(chConfig);
  setCodeText(exportValorantCode(chConfig));
  saveCrosshair(chConfig);
}
