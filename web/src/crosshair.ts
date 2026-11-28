import {
  colorHex,
  type ValorantCrosshair,
  type ValorantLineSettings,
} from "./valorantCrosshair";

interface SegmentSet {
  top: HTMLDivElement;
  bottom: HTMLDivElement;
  left: HTMLDivElement;
  right: HTMLDivElement;
}

/** DOM renderer for a Valorant-shaped crosshair. */
export class CrosshairOverlay {
  private root: HTMLElement;
  private dotEl: HTMLDivElement;
  private inner: SegmentSet;
  private outer: SegmentSet;

  constructor(private config: ValorantCrosshair) {
    this.root = document.getElementById("crosshair")!;
    this.root.textContent = "";
    this.inner = this.createSegments();
    this.outer = this.createSegments();
    this.dotEl = this.createSegment("ch-dot");
    this.apply(0, 0);
  }

  private createSegment(extraClass = ""): HTMLDivElement {
    const el = document.createElement("div");
    el.className = `ch-seg ${extraClass}`.trim();
    this.root.appendChild(el);
    return el;
  }

  private createSegments(): SegmentSet {
    return {
      top: this.createSegment(),
      bottom: this.createSegment(),
      left: this.createSegment(),
      right: this.createSegment(),
    };
  }

  updateConfig(next: ValorantCrosshair): void {
    this.config = next;
    this.apply(0, 0);
  }

  apply(movementRatio: number, firingPulse = 0): void {
    const cfg = this.config;
    const color = colorHex(cfg);
    const outline =
      cfg.outlines && cfg.outlineThickness > 0
        ? `0 0 0 ${cfg.outlineThickness}px rgba(0, 0, 0, ${cfg.outlineOpacity})`
        : "none";

    const extraFor = (line: ValorantLineSettings): number => {
      if (cfg.overrideErrorOffset) return 0;
      let extra = 0;
      if (line.movementError) {
        extra += line.movementMultiplier * Math.max(0, movementRatio) * 8;
      }
      if (line.firingError) {
        extra += line.firingMultiplier * Math.max(0, firingPulse) * 10;
      }
      return extra;
    };

    this.renderGroup(this.inner, cfg.inner, color, outline, extraFor(cfg.inner));
    this.renderGroup(this.outer, cfg.outer, color, outline, extraFor(cfg.outer));
    this.renderDot(cfg, color, outline);
  }

  private renderGroup(
    set: SegmentSet,
    line: ValorantLineSettings,
    color: string,
    outline: string,
    extraGap: number
  ): void {
    const visible = line.show && line.thickness > 0 && line.opacity > 0;
    for (const el of [set.top, set.bottom, set.left, set.right]) {
      el.style.display = visible ? "block" : "none";
    }
    if (!visible) return;

    const thickness = line.thickness;
    const horizontal = line.length;
    const vertical = line.linked ? line.length : line.vertical;
    const gap = line.offset + extraGap;

    this.place(
      set.left,
      -gap - horizontal,
      -thickness / 2,
      horizontal,
      thickness,
      color,
      outline,
      line.opacity
    );
    this.place(
      set.right,
      gap,
      -thickness / 2,
      horizontal,
      thickness,
      color,
      outline,
      line.opacity
    );
    this.place(
      set.top,
      -thickness / 2,
      -gap - vertical,
      thickness,
      vertical,
      color,
      outline,
      line.opacity
    );
    this.place(
      set.bottom,
      -thickness / 2,
      gap,
      thickness,
      vertical,
      color,
      outline,
      line.opacity
    );
  }

  private renderDot(cfg: ValorantCrosshair, color: string, outline: string): void {
    this.dotEl.style.display = cfg.dot && cfg.dotOpacity > 0 ? "block" : "none";
    if (!cfg.dot) return;
    const size = cfg.dotThickness;
    this.place(
      this.dotEl,
      -size / 2,
      -size / 2,
      size,
      size,
      color,
      outline,
      cfg.dotOpacity
    );
  }

  private place(
    el: HTMLDivElement,
    x: number,
    y: number,
    width: number,
    height: number,
    color: string,
    outline: string,
    opacity: number
  ): void {
    el.style.width = `${width}px`;
    el.style.height = `${height}px`;
    el.style.transform = `translate(${x}px, ${y}px)`;
    el.style.backgroundColor = color;
    el.style.boxShadow = outline;
    el.style.opacity = String(opacity);
  }
}
