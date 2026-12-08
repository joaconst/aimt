import {
  createGroup,
  fetchBoard,
  getGroupCode,
  getPlayerName,
  inviteLink,
  isValidName,
  joinGroup,
  leaveGroup,
  normalizeCode,
  renamePlayer,
  submitResult,
  type Board,
  type BoardRow,
} from "./leaderboard";
import { MODE_LABELS } from "./labels";
import type { HudSnapshot } from "./types";

export interface FriendsPanelOptions {
  /** Finished round to upload before reading the board (summary only). */
  submit?: HudSnapshot;
  /** Rows shown; the menu has room for more than the summary. */
  limit?: number;
  /** Menu only: show which mode + duration the board belongs to. */
  showMode?: boolean;
}

const NAME_MAX = 16;
const format = new Intl.NumberFormat("es-AR");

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
  variant: "primary" | "ghost" | "danger",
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

function rowView(row: BoardRow, rank: number): HTMLLIElement {
  const item = element("li", row.me ? "friends-row is-me" : "friends-row");
  const place = element("span", "friends-rank");
  place.textContent = String(rank);
  const name = element("span", "friends-name");
  name.textContent = row.name;
  name.title = row.name;
  const score = element("span", "friends-score");
  score.textContent = format.format(row.score);
  item.append(place, name, score);
  return item;
}

/**
 * Renders the friends leaderboard into `host` and wires its small state
 * machine: onboarding → name gate → loading → board / error. All names go
 * through `textContent`, never `innerHTML`.
 */
export function mountFriendsPanel(
  host: HTMLElement,
  mode: string,
  duration: number,
  options: FriendsPanelOptions = {}
): void {
  const limit = options.limit ?? 5;
  const panel = element("div", "friends-panel");
  host.replaceChildren(panel);

  let board: Board | null = null;
  let error: string | null = null;
  let notice: string | null = null;
  let loading = false;
  let busy = false;
  let editingName = false;
  /** Discards the result of a request that a newer one replaced. */
  let requestId = 0;

  let draftName = getPlayerName() ?? "";
  let draftCode = "";
  /** Round waiting for a group: created/joined from the summary still counts. */
  let pendingSubmit = options.submit;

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

    const current = (requestId += 1);
    if (submit) pendingSubmit = undefined;
    loading = true;
    error = null;
    notice = null;
    render();

    void (async () => {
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
        const next = await fetchBoard(mode, duration);
        if (current !== requestId) return;
        board = next;
        loading = false;
        render();
      } catch (failure) {
        if (current !== requestId) return;
        loading = false;
        error = messageOf(failure);
        render();
      }
    })();
  }

  /* ------------------------------------------------------------- actions */

  /** After create/join, upload the round that was waiting for a group. */
  function refreshAfterGroup(): void {
    const queued = pendingSubmit;
    pendingSubmit = undefined;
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
    const copyBtn = panel.querySelector<HTMLButtonElement>('[data-role="copy"]');
    try {
      await navigator.clipboard.writeText(link);
      if (copyBtn) {
        copyBtn.textContent = "¡Copiado!";
        window.setTimeout(() => {
          if (copyBtn.isConnected) copyBtn.textContent = "Copiar invitación";
        }, 1600);
      }
    } catch {
      window.prompt("Copiá el link de invitación:", link);
    }
  }

  /* -------------------------------------------------------------- views */

  function render(): void {
    panel.replaceChildren();
    const code = getGroupCode();
    const name = getPlayerName();

    const head = element("div", "friends-head");
    const title = element("h3", "friends-title");
    title.textContent = "Amigos";
    head.append(title);

    if (options.showMode) {
      const modeChip = element("span", "friends-mode");
      modeChip.textContent = `${MODE_LABELS[mode] || mode} · ${Math.round(duration)}s`;
      head.append(modeChip);
    }

    if (code) {
      const chip = element("button", "friends-chip");
      chip.type = "button";
      chip.textContent = code;
      chip.title = "Copiar invitación";
      chip.addEventListener("click", () => void copyInvite());
      head.append(chip);
    }

    if (code && name && board && !loading && !error) {
      const count = element("span", "friends-count");
      count.textContent = `${board.total} en la tabla`;
      head.append(count);
      const refreshBtn = button("Actualizar", "ghost", () => refresh());
      refreshBtn.classList.add("friends-refresh");
      head.append(refreshBtn);
    }

    panel.append(head);

    if (!code) {
      panel.append(onboardingView());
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
  }

  function onboardingView(): HTMLElement {
    const wrap = element("div", "friends-onboard");
    wrap.append(
      paragraph(
        "friends-hint",
        "Elegí un nombre y compartí el código del grupo. Sin cuenta: tu identidad queda en este dispositivo."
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
    actions.append(
      joinBtn,
      button("Usar otro código", "danger", handleLeave)
    );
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
    name.querySelector("input")?.focus();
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
    for (let index = 0; index < 3; index += 1) {
      wrap.append(element("span", "friends-skeleton"));
    }
    wrap.append(paragraph("friends-note", "Cargando ranking…"));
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
    const retry = button("Reintentar", "ghost", () => refresh());
    const actions = element("div", "friends-actions");
    actions.append(
      retry,
      button("Cambiar de grupo", "danger", handleLeave)
    );
    wrap.append(actions);
    return wrap;
  }

  function boardView(data: Board): HTMLElement {
    const wrap = element("div", "friends-board");
    const visible = data.rows.slice(0, limit);

    if (visible.length === 0) {
      wrap.append(
        paragraph(
          "friends-note",
          "Todavía no hay marcas en este modo y duración."
        )
      );
    } else {
      const list = element("ol", "friends-list");
      visible.forEach((row, index) => {
        list.append(rowView(row, index + 1));
      });
      wrap.append(list);
    }

    const summary = element("p", "friends-note");
    if (data.me) {
      if (data.me.rank === 1) {
        summary.textContent = `Sos el 1.º de ${data.total}.`;
      } else {
        const leader = data.rows[0];
        const gap = leader ? leader.score - data.me.score : 0;
        summary.textContent =
          gap > 0
            ? `Estás ${data.me.rank}.º de ${data.total} · ${format.format(gap)} pts del 1.º`
            : `Estás ${data.me.rank}.º de ${data.total}.`;
      }
    } else {
      summary.textContent = "Jugá una ronda para entrar en la tabla.";
    }

    const actions = element("div", "friends-actions");
    const copy = button("Copiar invitación", "primary", () => void copyInvite());
    copy.dataset.role = "copy";
    actions.append(
      copy,
      button("Cambiar nombre", "ghost", () => {
        draftName = getPlayerName() ?? "";
        editingName = true;
        notice = null;
        render();
      }),
      button("Salir del grupo", "danger", handleLeave)
    );

    wrap.append(summary, actions);
    return wrap;
  }

  /* --------------------------------------------------------------- boot */

  if (options.submit) refresh(options.submit);
  else if (getGroupCode() && getPlayerName()) refresh();
  else render();
}
