import { HISTORY_KEY } from "./history";
import {
  createGroup,
  fetchBoard,
  getGroupCode,
  getPlayerName,
  GROUP_KEY,
  inviteLink,
  isValidName,
  joinGroup,
  leaveGroup,
  normalizeCode,
  PLAYER_NAME_KEY,
  renamePlayer,
  submitResult,
  type Board,
  type BoardRow,
} from "./leaderboard";
import { isTrackingMode, MODE_LABELS } from "./labels";
import type { HudSnapshot } from "./types";

export interface FriendsPanelOptions {
  /** Finished round to upload before reading the board (summary only). */
  submit?: HudSnapshot;
  /** Rows shown; the rail has room for more than the summary. */
  limit?: number;
  /** `rail` is the always-on right dock; `summary` is the compact card. */
  variant?: "rail" | "summary";
}

export interface FriendsPanelHandle {
  /** Switches the board to another mode + duration. */
  update(mode: string, duration: number, submit?: HudSnapshot): void;
}

type SortKey = "score" | "hits" | "accuracy" | "streak";

const NAME_MAX = 16;
const scoreFmt = new Intl.NumberFormat("es-AR");
/** Minimum gap between automatic refreshes (no polling, only on events). */
const AUTO_REFRESH_MIN_MS = 10_000;
/** Coalesces the focus + visibilitychange pair fired when a tab returns. */
const AUTO_REFRESH_DEBOUNCE_MS = 400;

function pct(value: number | null): string {
  return value === null || !Number.isFinite(value) ? "—" : `${value.toFixed(1)}%`;
}

function int(value: number | null): string {
  return value === null || !Number.isFinite(value) ? "—" : scoreFmt.format(value);
}

function messageOf(error: unknown): string {
  if (error instanceof Error && error.message) {
    if (/failed to fetch|networkerror|load failed/i.test(error.message)) {
      return "No se pudo contactar al ranking.";
    }
    return error.message;
  }
  return "No se pudo contactar al ranking.";
}

function element<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className?: string
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  if (className) node.className = className;
  return node;
}

function paragraph(className: string, text: string): HTMLParagraphElement {
  const node = element("p", className);
  node.textContent = text;
  return node;
}

function button(
  label: string,
  variant: "primary" | "ghost" | "danger" | "link",
  onClick?: () => void
): HTMLButtonElement {
  const node = element("button", `friends-btn friends-btn--${variant}`);
  node.type = "button";
  node.textContent = label;
  if (onClick) node.addEventListener("click", onClick);
  return node;
}

interface FieldOptions {
  maxLength: number;
  placeholder?: string;
  code?: boolean;
  value: string;
  onInput: (value: string) => void;
  onEnter?: () => void;
}

function textField(label: string, options: FieldOptions): HTMLLabelElement {
  const wrap = element("label", "friends-field");
  const caption = element("span");
  caption.textContent = label;
  const input = element(
    "input",
    options.code ? "friends-input friends-code-input" : "friends-input"
  );
  input.type = "text";
  input.autocomplete = "off";
  input.spellcheck = false;
  input.maxLength = options.maxLength;
  input.value = options.value;
  if (options.placeholder) input.placeholder = options.placeholder;
  input.addEventListener("input", () => options.onInput(input.value));
  input.addEventListener("keydown", (event) => {
    if (event.key === "Enter") {
      event.preventDefault();
      options.onEnter?.();
    }
  });
  wrap.append(caption, input);
  return wrap;
}

/**
 * Renders the friends leaderboard into `host` and wires its small state
 * machine: onboarding → name gate → loading → board / error. All names go
 * through `textContent`, never `innerHTML`.
 */
export function mountFriendsPanel(
  host: HTMLElement,
  initialMode: string,
  initialDuration: number,
  options: FriendsPanelOptions = {}
): FriendsPanelHandle {
  const variant = options.variant ?? "summary";
  const limit = options.limit ?? (variant === "rail" ? 14 : 5);
  const panel = element(
    "div",
    variant === "rail" ? "friends-panel friends-panel--rail" : "friends-panel friends-panel--summary"
  );
  host.replaceChildren(panel);

  let mode = initialMode;
  let duration = initialDuration;

  /** Last board per `mode:duration`, so switching back is instant. */
  const cache = new Map<string, Board>();

  let board: Board | null = null;
  let error: string | null = null;
  let notice: string | null = null;
  let loading = false;
  let busy = false;
  let editingName = false;
  let sortKey: SortKey = "score";
  /** -1 = descending, the default for every metric. */
  let sortDir: -1 | 1 = -1;
  /** Discards the result of a request that a newer one replaced. */
  let requestId = 0;
  /** Fetches in flight, so automatic refreshes never stack. */
  let pending = 0;
  /** Last successful board load; throttles focus-driven refreshes. */
  let lastLoadedAt = 0;
  let autoTimer: number | null = null;

  let draftName = getPlayerName() ?? "";
  let draftCode = "";
  /** Round waiting for a group: created/joined from the summary still counts. */
  let pendingSubmit = options.submit;

  const keyOf = (nextMode: string, nextDuration: number): string =>
    `${nextMode}:${Math.round(nextDuration)}`;

  const trackingMode = (): boolean => isTrackingMode(mode);

  /* ----------------------------------------------------------- data flow */

  function refresh(submit?: HudSnapshot): void {
    const code = getGroupCode();
    const name = getPlayerName();
    if (!code || !name) {
      board = null;
      error = null;
      loading = false;
      render();
      return;
    }

    const fetchMode = mode;
    const fetchDuration = duration;
    const key = keyOf(fetchMode, fetchDuration);
    const cached = cache.get(key) ?? null;

    if (submit) {
      pendingSubmit = undefined;
      cache.delete(key);
    }

    board = cached;
    error = null;
    notice = null;
    loading = cached === null;
    const current = (requestId += 1);
    pending += 1;
    render();

    void (async () => {
      try {
        if (submit) {
          try {
            await submitResult(submit);
          } catch (failure) {
            if (current === requestId) {
              notice = `No se pudo enviar tu marca. ${messageOf(failure)}`;
            }
          }
        }
        try {
          const next = await fetchBoard(fetchMode, Math.round(fetchDuration));
          cache.set(key, next);
          if (current !== requestId) return;
          board = next;
          loading = false;
          error = null;
          lastLoadedAt = Date.now();
          render();
        } catch (failure) {
          if (current !== requestId) return;
          loading = false;
          if (board) {
            notice = `No se pudo actualizar. ${messageOf(failure)}`;
          } else {
            error = messageOf(failure);
          }
          render();
        }
      } finally {
        pending = Math.max(0, pending - 1);
      }
    })();
  }

  /* -------------------------------------------------------- auto refresh */

  /**
   * The board updates by events, never by polling: returning to the tab,
   * switching modes, uploading a round or changing the group in another tab.
   * A 10 s throttle keeps rapid alt-tabs from turning into request bursts.
   */
  function mayAutoRefresh(): boolean {
    if (document.visibilityState !== "visible") return false;
    // `getClientRects` also works for the fixed-position rail, unlike offsetParent.
    if (panel.getClientRects().length === 0) return false;
    if (!getGroupCode() || !getPlayerName()) return false;
    return !busy && pending === 0;
  }

  function autoRefresh(): void {
    if (!mayAutoRefresh()) return;
    if (Date.now() - lastLoadedAt < AUTO_REFRESH_MIN_MS) return;
    refresh();
  }

  function scheduleAutoRefresh(): void {
    if (autoTimer !== null) window.clearTimeout(autoTimer);
    autoTimer = window.setTimeout(() => {
      autoTimer = null;
      autoRefresh();
    }, AUTO_REFRESH_DEBOUNCE_MS);
  }

  /** Other tabs changed the group, the name or uploaded a round. */
  function handleStorage(event: StorageEvent): void {
    const key = event.key;
    if (key !== GROUP_KEY && key !== PLAYER_NAME_KEY && key !== HISTORY_KEY) {
      return;
    }
    if (key === GROUP_KEY || key === PLAYER_NAME_KEY) {
      requestId += 1;
      cache.clear();
      board = null;
      error = null;
      loading = false;
      notice = null;
      editingName = false;
      draftName = getPlayerName() ?? "";
      draftCode = "";
    }
    lastLoadedAt = 0;
    if (getGroupCode() && getPlayerName()) refresh();
    else render();
  }

  /* ------------------------------------------------------------- actions */

  /** After create/join, upload the round that was waiting for a group. */
  function refreshAfterGroup(): void {
    const queued = pendingSubmit;
    pendingSubmit = undefined;
    cache.clear();
    refresh(queued);
  }

  async function handleCreate(): Promise<void> {
    if (busy) return;
    const name = draftName.trim();
    if (!isValidName(name)) {
      notice = `Elegí un nombre de 1 a ${NAME_MAX} caracteres.`;
      render();
      return;
    }
    busy = true;
    notice = null;
    render();
    try {
      await createGroup(name);
      busy = false;
      draftCode = "";
      refreshAfterGroup();
    } catch (failure) {
      busy = false;
      notice = messageOf(failure);
      render();
    }
  }

  async function handleJoin(): Promise<void> {
    if (busy) return;
    const name = draftName.trim();
    if (!isValidName(name)) {
      notice = `Elegí un nombre de 1 a ${NAME_MAX} caracteres.`;
      render();
      return;
    }
    const code = normalizeCode(draftCode);
    if (!code) {
      notice = "El código tiene 8 caracteres (sin 0, O, 1 ni I).";
      render();
      return;
    }
    busy = true;
    notice = null;
    render();
    try {
      await joinGroup(code, name);
      busy = false;
      draftCode = "";
      refreshAfterGroup();
    } catch (failure) {
      busy = false;
      notice = messageOf(failure);
      render();
    }
  }

  async function handleJoinPending(code: string): Promise<void> {
    if (busy) return;
    const name = draftName.trim();
    if (!isValidName(name)) {
      notice = `Elegí un nombre de 1 a ${NAME_MAX} caracteres.`;
      render();
      return;
    }
    busy = true;
    notice = null;
    render();
    try {
      await joinGroup(code, name);
      busy = false;
      refreshAfterGroup();
    } catch (failure) {
      busy = false;
      notice = messageOf(failure);
      render();
    }
  }

  async function handleRename(): Promise<void> {
    if (busy) return;
    const name = draftName.trim();
    if (!isValidName(name)) {
      notice = `Elegí un nombre de 1 a ${NAME_MAX} caracteres.`;
      render();
      return;
    }
    busy = true;
    notice = null;
    render();
    try {
      await renamePlayer(name);
      busy = false;
      editingName = false;
      refresh();
    } catch (failure) {
      busy = false;
      notice = messageOf(failure);
      render();
    }
  }

  function handleLeave(): void {
    if (!window.confirm("¿Salir del grupo? Podés volver con el código.")) return;
    requestId += 1;
    leaveGroup();
    cache.clear();
    board = null;
    error = null;
    loading = false;
    notice = null;
    editingName = false;
    draftCode = "";
    render();
  }

  async function copyInvite(): Promise<void> {
    const code = getGroupCode();
    if (!code) return;
    const link = inviteLink(code);
    const copyBtn = panel.querySelector<HTMLElement>('[data-role="copy"]');
    try {
      await navigator.clipboard.writeText(link);
      if (copyBtn) {
        const previous = copyBtn.textContent;
        copyBtn.textContent = "¡Copiado!";
        window.setTimeout(() => {
          if (copyBtn.isConnected) copyBtn.textContent = previous;
        }, 1600);
      }
    } catch {
      window.prompt("Copiá el link de invitación:", link);
    }
  }

  /* -------------------------------------------------------------- views */

  function headerButton(label: string, key: SortKey): HTMLButtonElement {
    const btn = element("button", "friends-th friends-th--num");
    btn.type = "button";
    btn.dataset.sort = key;
    const arrow = sortKey === key ? (sortDir === -1 ? " ↓" : " ↑") : "";
    btn.textContent = `${label}${arrow}`;
    btn.classList.toggle("active", sortKey === key);
    btn.setAttribute(
      "aria-sort",
      sortKey === key ? (sortDir === -1 ? "descending" : "ascending") : "none"
    );
    btn.addEventListener("click", () => {
      if (sortKey === key) sortDir = sortDir === -1 ? 1 : -1;
      else {
        sortKey = key;
        sortDir = -1;
      }
      render();
    });
    return btn;
  }

  function valueOf(row: BoardRow, key: SortKey): number | null {
    if (key === "score") return row.score;
    if (key === "hits") return trackingMode() ? row.tracking : row.hits;
    if (key === "accuracy") return trackingMode() ? null : row.accuracy;
    return row.streak;
  }

  function sortedRows(data: Board): BoardRow[] {
    return [...data.rows].sort((a, b) => {
      const va = valueOf(a, sortKey);
      const vb = valueOf(b, sortKey);
      if (va === null && vb === null) return a.name.localeCompare(b.name);
      if (va === null) return 1;
      if (vb === null) return -1;
      return sortDir * (va - vb);
    });
  }

  function rowView(row: BoardRow, rank: number): HTMLElement {
    const item = element("div", row.me ? "friends-row is-me" : "friends-row");
    item.setAttribute("role", "row");

    const place = element("span", "friends-rank");
    place.setAttribute("role", "cell");
    place.textContent = String(rank);

    const name = element("span", "friends-name");
    name.setAttribute("role", "cell");
    name.textContent = row.name;
    name.title = row.name;

    const cell = (
      key: SortKey,
      text: string,
      title?: string
    ): HTMLSpanElement => {
      const node = element("span", "friends-cell");
      node.setAttribute("role", "cell");
      node.textContent = text;
      node.classList.toggle("is-sort", sortKey === key);
      if (title) node.title = title;
      return node;
    };

    /** Cells show the record run; tooltips keep the all-time per-metric best. */
    const record = (label: string, value: string): string | undefined =>
      value === "—" ? undefined : `Récord histórico de ${label}: ${value}`;

    const tracking = trackingMode();
    item.append(
      place,
      name,
      cell("score", scoreFmt.format(row.score), "Puntos de la run récord"),
      cell(
        "hits",
        tracking ? pct(row.tracking) : int(row.hits),
        record(
          tracking ? "tracking" : "aciertos",
          tracking ? pct(row.bestTracking) : int(row.bestHits)
        )
      ),
      cell(
        "accuracy",
        tracking ? "—" : pct(row.accuracy),
        tracking ? undefined : record("precisión", pct(row.bestAccuracy))
      ),
      cell("streak", int(row.streak), record("racha", int(row.bestStreak)))
    );
    return item;
  }

  function headView(): HTMLElement {
    const head = element("div", "friends-head");
    const row = element("div", "friends-head-row");

    const title = element("h3", "friends-title");
    title.textContent = "Amigos";
    row.append(title);

    const code = getGroupCode();
    if (code) {
      const chip = element("button", "friends-code");
      chip.type = "button";
      chip.textContent = code;
      chip.title = "Copiar invitación";
      chip.addEventListener("click", () => void copyInvite());
      row.append(chip);
    }
    head.append(row);

    const sub = element("div", "friends-sub");
    const modeChip = element("span", "friends-mode");
    modeChip.textContent = `${MODE_LABELS[mode] || mode} · ${Math.round(duration)}s`;
    sub.append(modeChip);

    if (code && getPlayerName() && board && !loading && !error) {
      const count = element("span", "friends-count");
      count.textContent = `${board.total} en la tabla`;
      sub.append(count);
      const refreshBtn = button("Actualizar", "link", () => refresh());
      refreshBtn.classList.add("friends-refresh");
      sub.append(refreshBtn);
    }
    head.append(sub);
    return head;
  }

  function render(): void {
    panel.replaceChildren();
    const code = getGroupCode();
    const name = getPlayerName();

    panel.append(headView());

    if (!code) {
      panel.append(variant === "summary" ? summaryNoGroupView() : onboardingView());
    } else if (!name) {
      panel.append(nameGateView(code));
    } else if (editingName) {
      panel.append(nameEditorView(name));
    } else if (loading) {
      panel.append(loadingView());
    } else if (error) {
      panel.append(errorView(error));
    } else if (board) {
      panel.append(boardView(board));
    } else {
      panel.append(loadingView());
    }

    if (notice) panel.append(paragraph("friends-note friends-note--warn", notice));

    if (editingName) {
      window.requestAnimationFrame(() => {
        panel.querySelector<HTMLInputElement>(".friends-input")?.focus();
      });
    }
  }

  function summaryNoGroupView(): HTMLElement {
    const wrap = element("div", "friends-onboard");
    wrap.append(
      paragraph(
        "friends-hint",
        "Creá un grupo desde el menú y compartí el código para comparar marcas con tus amigos."
      )
    );
    return wrap;
  }

  function onboardingView(): HTMLElement {    const wrap = element("div", "friends-onboard");
    wrap.append(
      paragraph(
        "friends-hint",
        "Creá un grupo y compartí el código. Sin cuenta: tu identidad queda en este dispositivo."
      )
    );

    const name = textField("Tu nombre", {
      maxLength: NAME_MAX,
      value: draftName,
      onInput: (value) => {
        draftName = value;
      },
      onEnter: () => void handleCreate(),
    });

    const createBtn = button("Crear grupo", "primary", () => void handleCreate());
    createBtn.disabled = busy;

    const joinRow = element("div", "friends-join-row");
    const code = textField("Código de 8 caracteres", {
      maxLength: 8,
      placeholder: "ABC123XY",
      code: true,
      value: draftCode,
      onInput: (value) => {
        draftCode = value.toUpperCase();
      },
      onEnter: () => void handleJoin(),
    });
    const joinBtn = button("Unirme", "ghost", () => void handleJoin());
    joinBtn.disabled = busy;
    joinRow.append(code, joinBtn);

    wrap.append(
      name,
      createBtn,
      paragraph("friends-or", "o unite con un código"),
      joinRow
    );
    return wrap;
  }

  function nameGateView(code: string): HTMLElement {
    const wrap = element("div", "friends-onboard");
    wrap.append(
      paragraph(
        "friends-hint",
        `Te invitaron al grupo ${code}. Elegí un nombre para entrar.`
      )
    );
    const name = textField("Tu nombre", {
      maxLength: NAME_MAX,
      value: draftName,
      onInput: (value) => {
        draftName = value;
      },
      onEnter: () => void handleJoinPending(code),
    });
    const joinBtn = button("Unirme al grupo", "primary", () =>
      void handleJoinPending(code)
    );
    joinBtn.disabled = busy;
    const actions = element("div", "friends-actions");
    actions.append(joinBtn, button("Usar otro código", "danger", handleLeave));
    wrap.append(name, actions);
    return wrap;
  }

  function nameEditorView(current: string): HTMLElement {
    const wrap = element("div", "friends-onboard");
    const name = textField("Tu nombre", {
      maxLength: NAME_MAX,
      value: draftName || current,
      onInput: (value) => {
        draftName = value;
      },
      onEnter: () => void handleRename(),
    });
    const actions = element("div", "friends-actions");
    const save = button("Guardar", "primary", () => void handleRename());
    save.disabled = busy;
    const cancel = button("Cancelar", "ghost", () => {
      editingName = false;
      notice = null;
      render();
    });
    cancel.disabled = busy;
    actions.append(save, cancel);
    wrap.append(name, actions);
    return wrap;
  }

  function loadingView(): HTMLElement {
    const wrap = element("div", "friends-loading");
    for (let index = 0; index < 4; index += 1) {
      wrap.append(element("span", "friends-skeleton"));
    }
    return wrap;
  }

  function errorView(message: string): HTMLElement {
    const wrap = element("div", "friends-error");
    wrap.append(
      paragraph(
        "friends-error-text",
        "No se pudo cargar el ranking. El resumen sigue funcionando."
      ),
      paragraph("friends-note", message)
    );
    const retry = button("Reintentar", "link", () => refresh());
    const actions = element("div", "friends-actions");
    actions.append(retry, button("Cambiar de grupo", "danger", handleLeave));
    wrap.append(actions);
    return wrap;
  }

  function boardView(data: Board): HTMLElement {
    const wrap = element("div", "friends-board");
    const table = element("div", "friends-table");
    table.setAttribute("role", "table");
    table.setAttribute("aria-label", "Ranking de amigos");
    table.title =
      "Cada fila muestra los datos de la run con el mejor puntaje. " +
      "El récord histórico de cada métrica aparece al pasar el mouse por el número.";

    const head = element("div", "friends-thead");
    head.setAttribute("role", "row");
    const rankHead = element("span", "friends-th friends-th--rank");
    rankHead.setAttribute("role", "columnheader");
    rankHead.textContent = "#";
    const nameHead = element("span", "friends-th friends-th--name");
    nameHead.setAttribute("role", "columnheader");
    nameHead.textContent = "Jugador";
    const compact = variant === "rail";
    head.append(
      rankHead,
      nameHead,
      headerButton(compact ? "Pts" : "Puntos", "score"),
      headerButton(trackingMode() ? "Tracking" : "Aciertos", "hits"),
      headerButton(compact ? "Prec." : "Precisión", "accuracy"),
      headerButton("Racha", "streak")
    );
    table.append(head);

    const rows = sortedRows(data).slice(0, limit);
    if (rows.length === 0) {
      wrap.append(
        table,
        paragraph(
          "friends-note",
          "Todavía no hay marcas en este modo y duración."
        )
      );
    } else {
      const body = element("div", "friends-tbody");
      rows.forEach((row, index) => body.append(rowView(row, index + 1)));
      table.append(body);
      wrap.append(table);
    }

    const summary = element("p", "friends-note");
    if (data.rows.some((row) => row.me)) {
      const place = data.me ? data.me.rank : null;
      summary.textContent =
        place === null
          ? `Estás en la tabla de ${data.total}.`
          : `Vas: ${place}º de ${data.total}º.`;
    } else {
      summary.textContent = "Jugá una ronda para entrar en la tabla.";
    }

    const actions = element("div", "friends-actions friends-footer");
    const copy = button("Copiar invitación", "link", () => void copyInvite());
    copy.dataset.role = "copy";
    actions.append(
      copy,
      button("Nombre", "link", () => {
        draftName = getPlayerName() ?? "";
        editingName = true;
        notice = null;
        render();
      }),
      button("Salir", "danger", handleLeave)
    );

    wrap.append(summary, actions);
    return wrap;
  }

  /* --------------------------------------------------------------- boot */

  // Only the persistent rail listens: the summary panel is re-mounted after
  // every round, so global listeners there would pile up.
  if (variant === "rail") {
    document.addEventListener("visibilitychange", () => {
      if (document.visibilityState === "visible") scheduleAutoRefresh();
    });
    window.addEventListener("focus", scheduleAutoRefresh);
    window.addEventListener("storage", handleStorage);
  }

  const handle: FriendsPanelHandle = {
    update(nextMode: string, nextDuration: number, submit?: HudSnapshot): void {
      mode = nextMode;
      duration = nextDuration;
      if (!getGroupCode() || !getPlayerName()) {
        board = null;
        error = null;
        loading = false;
        render();
        return;
      }
      refresh(submit);
    },
  };

  if (options.submit) refresh(options.submit);
  else if (getGroupCode() && getPlayerName()) refresh();
  else render();

  return handle;
}
