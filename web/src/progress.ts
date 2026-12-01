import { loadHistory, type HistoryEntry } from "./history";
import { extraStat, hitsFormat, hitsLabel } from "./session-stats";
import { sessionKey } from "./storage";

const SVG_NS = "http://www.w3.org/2000/svg";

const int = (value: number): string => String(Math.round(value));
const pct = (value: number): string => `${value.toFixed(1)}%`;

const dateFmt = new Intl.DateTimeFormat("es-AR", { day: "2-digit", month: "2-digit" });
const timeFmt = new Intl.DateTimeFormat("es-AR", { hour: "2-digit", minute: "2-digit" });

/** One selectable series of the progress chart. */
interface ProgressMetric {
  id: string;
  label: string;
  short: string;
  pick: (entry: HistoryEntry) => number | null;
  format: (value: number) => string;
  lowerIsBetter: boolean;
}

interface ChartPoint {
  entry: HistoryEntry;
  value: number;
}

export interface ProgressPanelOptions {
  /** Chart height in CSS pixels. Defaults to 148. */
  height?: number;
  /** `summary` tweaks the panel to sit inside the post-round modal. */
  variant?: "menu" | "summary";
}

export interface ProgressPanel {
  /** Loads the mode history for a round length and paints the chart. */
  render(mode: string, duration?: number): void;
}

function metricsFor(mode: string): ProgressMetric[] {
  const extra = extraStat(mode);
  return [
    {
      id: "score",
      label: "Puntos",
      short: "Puntos",
      pick: (entry) => entry.score,
      format: int,
      lowerIsBetter: false,
    },
    {
      id: "accuracy",
      label: "Precisión",
      short: "Precisión",
      pick: (entry) => entry.accuracy,
      format: pct,
      lowerIsBetter: false,
    },
    {
      id: "hits",
      label: hitsLabel(mode),
      short: hitsLabel(mode),
      pick: (entry) => entry.hits,
      format: hitsFormat(mode),
      lowerIsBetter: false,
    },
    {
      id: "extra",
      label: extra.label,
      short: extra.short,
      pick: (entry) => entry.extra,
      format: extra.format,
      lowerIsBetter: extra.lowerIsBetter,
    },
  ];
}

function svgEl<K extends keyof SVGElementTagNameMap>(
  tag: K,
  attrs: Record<string, string | number> = {}
): SVGElementTagNameMap[K] {
  const node = document.createElementNS(SVG_NS, tag);
  for (const [key, value] of Object.entries(attrs)) node.setAttribute(key, String(value));
  return node;
}

let gradientSeq = 0;

/**
 * Builds the progress chart inside `host`: metric tabs on top and a responsive
 * SVG line chart with hover readout. The chart is redrawn when its width changes.
 */
export function createProgressPanel(
  host: HTMLElement,
  options: ProgressPanelOptions = {}
): ProgressPanel {
  const height = options.height ?? 148;

  host.classList.add("progress-panel");
  if (options.variant === "summary") host.classList.add("progress-panel--summary");
  host.innerHTML = `
    <div class="progress-head">
      <div class="progress-heading">
        <span class="progress-title">Progreso</span>
        <span class="progress-meta"></span>
      </div>
      <div class="progress-tabs" role="tablist" aria-label="Métrica del gráfico"></div>
    </div>
    <div class="progress-chart"></div>
  `;

  const metaEl = host.querySelector<HTMLElement>(".progress-meta")!;
  const tabsEl = host.querySelector<HTMLElement>(".progress-tabs")!;
  const chartEl = host.querySelector<HTMLElement>(".progress-chart")!;

  let mode = "aim_grid";
  let metricId = "score";
  let entries: HistoryEntry[] = [];
  let lastWidth = 0;

  function draw(): void {
    const metrics = metricsFor(mode);
    const metric = metrics.find((item) => item.id === metricId) ?? metrics[0];
    const points: ChartPoint[] = [];

    for (const entry of entries) {
      const value = metric.pick(entry);
      if (value !== null && Number.isFinite(value)) points.push({ entry, value });
    }

    if (points.length === 0) {
      metaEl.textContent = entries.length ? "Sin datos de esta métrica" : "Sin sesiones todavía";
      const empty = document.createElement("p");
      empty.className = "progress-empty";
      empty.textContent = entries.length
        ? "Esta métrica todavía no tiene valores registrados."
        : "Jugá una ronda para empezar a ver tu progreso.";
      chartEl.replaceChildren(empty);
      return;
    }

    const best = points.reduce(
      (acc, point) =>
        metric.lowerIsBetter ? Math.min(acc, point.value) : Math.max(acc, point.value),
      points[0].value
    );
    metaEl.textContent = `${entries.length} ${entries.length === 1 ? "sesión" : "sesiones"} · Mejor ${metric.format(best)}`;

    const width = Math.max(220, Math.round(chartEl.clientWidth || 320));
    lastWidth = chartEl.clientWidth;
    chartEl.replaceChildren(buildChart(points, metric, width, height, best));
  }

  function buildChart(
    points: ChartPoint[],
    metric: ProgressMetric,
    width: number,
    chartHeight: number,
    best: number
  ): DocumentFragment {
    const pad = { top: 14, right: 12, bottom: 20, left: 38 };
    const plotW = width - pad.left - pad.right;
    const plotH = chartHeight - pad.top - pad.bottom;

    const values = points.map((point) => point.value);
    const dataLo = Math.min(...values);
    const dataHi = Math.max(...values);
    let lo = dataLo;
    let hi = dataHi;
    if (hi - lo < 1e-9) {
      const span = Math.max(Math.abs(hi) * 0.1, 1);
      lo -= span;
      hi += span;
    } else {
      const span = (hi - lo) * 0.14;
      lo -= span;
      hi += span;
    }

    const x = (index: number): number =>
      points.length === 1
        ? pad.left + plotW / 2
        : pad.left + (index / (points.length - 1)) * plotW;
    const y = (value: number): number => pad.top + (1 - (value - lo) / (hi - lo)) * plotH;
    const baseY = pad.top + plotH;

    const svg = svgEl("svg", {
      viewBox: `0 0 ${width} ${chartHeight}`,
      class: "progress-svg",
      role: "img",
      "aria-label": `Progreso de ${metric.label}: ${points.length} sesiones. Mejor ${metric.format(best)}.`,
    });

    // Horizontal guides + value labels.
    const ticks =
      dataHi === dataLo ? [dataLo] : [dataHi, (dataHi + dataLo) / 2, dataLo];
    for (const tick of ticks) {
      const tickY = y(tick);
      svg.append(
        svgEl("line", {
          x1: pad.left,
          y1: tickY,
          x2: width - pad.right,
          y2: tickY,
          class: "progress-grid",
        })
      );
      const label = svgEl("text", {
        x: pad.left - 6,
        y: tickY + 3,
        "text-anchor": "end",
        class: "progress-axis",
      });
      label.textContent = metric.format(tick);
      svg.append(label);
    }

    // Area + line.
    const lineD = points
      .map((point, index) => `${index === 0 ? "M" : "L"}${x(index)},${y(point.value)}`)
      .join(" ");

    if (points.length > 1) {
      const gradientId = `progress-fill-${++gradientSeq}`;
      const defs = svgEl("defs");
      const gradient = svgEl("linearGradient", {
        id: gradientId,
        x1: 0,
        y1: 0,
        x2: 0,
        y2: 1,
      });
      gradient.append(
        svgEl("stop", { offset: "0%", "stop-color": "#2dd4bf", "stop-opacity": 0.26 }),
        svgEl("stop", { offset: "100%", "stop-color": "#2dd4bf", "stop-opacity": 0.01 })
      );
      defs.append(gradient);
      svg.append(defs);

      const areaD =
        `M${x(0)},${baseY} ` +
        points.map((point, index) => `L${x(index)},${y(point.value)}`).join(" ") +
        ` L${x(points.length - 1)},${baseY} Z`;
      svg.append(svgEl("path", { d: areaD, fill: `url(#${gradientId})`, class: "progress-area" }));
      svg.append(svgEl("path", { d: lineD, class: "progress-line" }));
    }

    // Session dots, with a halo on the latest one.
    points.forEach((point, index) => {
      if (index === points.length - 1) return;
      svg.append(
        svgEl("circle", { cx: x(index), cy: y(point.value), r: 2.3, class: "progress-dot" })
      );
    });
    const last = points[points.length - 1];
    const lastX = x(points.length - 1);
    const lastY = y(last.value);
    svg.append(svgEl("circle", { cx: lastX, cy: lastY, r: 8, class: "progress-halo" }));
    svg.append(
      svgEl("circle", { cx: lastX, cy: lastY, r: 3.6, class: "progress-dot progress-dot--last" })
    );

    // X axis dates: first and last session.
    const axisLabel = (text: string, xPos: number, anchor: "start" | "middle" | "end"): void => {
      const label = svgEl("text", {
        x: xPos,
        y: chartHeight - 5,
        "text-anchor": anchor,
        class: "progress-axis",
      });
      label.textContent = text;
      svg.append(label);
    };
    if (points.length === 1) {
      axisLabel(dateFmt.format(last.entry.t), lastX, "middle");
    } else {
      axisLabel(dateFmt.format(points[0].entry.t), pad.left, "start");
      axisLabel(dateFmt.format(last.entry.t), width - pad.right, "end");
    }

    // Hover guide + focus dot.
    const guide = svgEl("line", {
      x1: lastX,
      y1: pad.top,
      x2: lastX,
      y2: baseY,
      class: "progress-guide",
      visibility: "hidden",
    });
    const focus = svgEl("circle", {
      cx: lastX,
      cy: lastY,
      r: 4,
      class: "progress-focus",
      visibility: "hidden",
    });
    svg.append(guide, focus);

    const tip = document.createElement("div");
    tip.className = "progress-tip";
    tip.hidden = true;

    const hide = (): void => {
      tip.hidden = true;
      guide.setAttribute("visibility", "hidden");
      focus.setAttribute("visibility", "hidden");
    };

    svg.addEventListener("pointermove", (event) => {
      const rect = svg.getBoundingClientRect();
      const scale = rect.width > 0 ? width / rect.width : 1;
      const pointerX = (event.clientX - rect.left) * scale;
      const ratio = plotW > 0 ? (pointerX - pad.left) / plotW : 0;
      const index =
        points.length === 1
          ? 0
          : Math.min(points.length - 1, Math.max(0, Math.round(ratio * (points.length - 1))));
      const point = points[index];
      const pointX = x(index);
      const pointY = y(point.value);

      guide.setAttribute("x1", String(pointX));
      guide.setAttribute("x2", String(pointX));
      guide.setAttribute("visibility", "visible");
      focus.setAttribute("cx", String(pointX));
      focus.setAttribute("cy", String(pointY));
      focus.setAttribute("visibility", "visible");

      const strong = document.createElement("strong");
      strong.textContent = metric.format(point.value);
      const caption = document.createElement("span");
      caption.textContent = `Sesión ${index + 1} · ${dateFmt.format(point.entry.t)} ${timeFmt.format(point.entry.t)}`;
      tip.replaceChildren(strong, caption);
      tip.hidden = false;
      const cssScale = rect.width > 0 ? rect.width / width : 1;
      const cssX = pointX * cssScale;
      const cssY = pointY * cssScale;
      tip.style.left = `${Math.min(Math.max(cssX, 58), Math.max(58, rect.width - 58))}px`;
      tip.style.top = `${cssY}px`;
    });
    svg.addEventListener("pointerleave", hide);

    const fragment = document.createDocumentFragment();
    fragment.append(svg, tip);
    return fragment;
  }

  function buildTabs(metrics: ProgressMetric[]): void {
    tabsEl.replaceChildren();
    for (const metric of metrics) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "progress-tab";
      btn.dataset.metric = metric.id;
      btn.textContent = metric.short;
      btn.title = metric.label;
      btn.setAttribute("role", "tab");
      const selected = metric.id === metricId;
      btn.classList.toggle("active", selected);
      btn.setAttribute("aria-selected", String(selected));
      btn.addEventListener("click", () => {
        if (metricId === metric.id) return;
        metricId = metric.id;
        for (const other of tabsEl.querySelectorAll<HTMLButtonElement>(".progress-tab")) {
          const active = other.dataset.metric === metric.id;
          other.classList.toggle("active", active);
          other.setAttribute("aria-selected", String(active));
        }
        draw();
      });
      tabsEl.append(btn);
    }
  }

  const resizeObserver = new ResizeObserver(() => {
    if (chartEl.clientWidth !== lastWidth) draw();
  });
  resizeObserver.observe(chartEl);

  return {
    render(nextMode: string, duration = 60): void {
      mode = nextMode;
      entries = loadHistory(sessionKey(mode, duration));
      const metrics = metricsFor(mode);
      if (!metrics.some((metric) => metric.id === metricId)) metricId = "score";
      buildTabs(metrics);
      draw();
    },
  };
}
