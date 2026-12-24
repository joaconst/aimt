export interface FrameInput {
  dx: number;
  dy: number;
  keysMask: number;
  mouseDown: boolean;
  mouseJustPressed: boolean;
}

const KEY_A = 1 << 0;
const KEY_D = 1 << 1;
const KEY_W = 1 << 2;
const KEY_S = 1 << 3;

/**
 * Chromium reports pointer-lock movementX/Y in physical pixels, unscaled by
 * DPI or page zoom (w3c/pointerlock#42). Firefox/Safari report CSS pixels
 * scaled by devicePixelRatio, so they need to be multiplied back up to keep
 * 1 count = 1 unit like Valorant.
 */
function browserScalesMovement(): boolean {
  const ua = navigator.userAgent;
  const firefox = /Firefox\//.test(ua);
  const safari =
    /Safari\//.test(ua) &&
    !/Chrome\//.test(ua) &&
    !/Chromium\//.test(ua) &&
    !/Edg\//.test(ua) &&
    !/OPR\//.test(ua);
  return firefox || safari;
}

export class RawInputController {
  private dx = 0;
  private dy = 0;
  private keysMask = 0;
  private mouseDown = false;
  private mouseJustPressed = false;
  private skipNextMove = false;
  private readonly scalesWithDpr = browserScalesMovement();
  /** Ignores clicks and R while the end-of-round guard is active. */
  private uiBlockedUntil = 0;

  public isLocked = false;

  constructor(
    private canvas: HTMLCanvasElement,
    private onLockChange: (locked: boolean) => void,
    private onRestartShortcut: () => void,
    /** Runs on arena clicks before locking; returning false cancels the lock. */
    private beforeLock?: () => boolean
  ) {
    this.canvas.addEventListener("click", () => {
      if (this.uiBlocked()) return;
      if (this.beforeLock && !this.beforeLock()) return;
      void this.requestLock();
    });

    document.addEventListener("pointerlockchange", () => {
      this.isLocked = document.pointerLockElement === this.canvas;
      this.dx = 0;
      this.dy = 0;
      this.mouseDown = false;
      this.mouseJustPressed = false;
      this.keysMask = 0;
      // Pointer lock can emit one large delta on acquisition; discard it so
      // the camera does not snap when locking.
      this.skipNextMove = this.isLocked;
      this.onLockChange(this.isLocked);
    });

    document.addEventListener("pointermove", (event: PointerEvent) => {
      if (!this.isLocked) return;
      if (this.skipNextMove) {
        // Skip the first real delta after locking (browsers can report the
        // cursor-to-center jump as one large movement).
        if (event.movementX !== 0 || event.movementY !== 0) {
          this.skipNextMove = false;
        }
        return;
      }

      const scale = this.effectiveScale();
      const coalesced =
        typeof event.getCoalescedEvents === "function"
          ? event.getCoalescedEvents()
          : null;

      if (coalesced && coalesced.length > 0) {
        for (const e of coalesced) {
          this.dx += e.movementX * scale;
          this.dy += e.movementY * scale;
        }
      } else {
        this.dx += event.movementX * scale;
        this.dy += event.movementY * scale;
      }
    });

    window.addEventListener("mousedown", (e: MouseEvent) => {
      if (!this.isLocked || e.button !== 0) return;
      this.mouseDown = true;
      this.mouseJustPressed = true;
    });

    window.addEventListener("mouseup", (e: MouseEvent) => {
      if (e.button === 0) {
        this.mouseDown = false;
      }
    });

    window.addEventListener("keydown", (e: KeyboardEvent) => {
      if (!this.isLocked) return;
      if (this.uiBlocked()) return;
      switch (e.code) {
        case "KeyA":
          this.keysMask |= KEY_A;
          break;
        case "KeyD":
          this.keysMask |= KEY_D;
          break;
        case "KeyW":
          this.keysMask |= KEY_W;
          break;
        case "KeyS":
          this.keysMask |= KEY_S;
          break;
        case "KeyR":
          if (!e.repeat) {
            this.onRestartShortcut();
          }
          break;
      }
    });

    window.addEventListener("keyup", (e: KeyboardEvent) => {
      switch (e.code) {
        case "KeyA":
          this.keysMask &= ~KEY_A;
          break;
        case "KeyD":
          this.keysMask &= ~KEY_D;
          break;
        case "KeyW":
          this.keysMask &= ~KEY_W;
          break;
        case "KeyS":
          this.keysMask &= ~KEY_S;
          break;
      }
    });
  }

  async requestLock(): Promise<void> {
    if (this.uiBlocked()) return;
    if (document.pointerLockElement === this.canvas) return;
    try {
      const maybePromise = (
        this.canvas as HTMLCanvasElement & {
          requestPointerLock: (opts?: { unadjustedMovement?: boolean }) => Promise<void> | void;
        }
      ).requestPointerLock({ unadjustedMovement: true });
      if (maybePromise && typeof maybePromise.then === "function") {
        await maybePromise;
      }
    } catch {
      try {
        const fallback = (
          this.canvas as HTMLCanvasElement & {
            requestPointerLock: () => Promise<void> | void;
          }
        ).requestPointerLock();
        if (fallback && typeof fallback.then === "function") {
          await fallback.catch(() => {
            // Pointer lock unavailable (e.g. headless or sandboxed context).
          });
        }
      } catch {
        // No pointer lock available; the menu stays usable.
      }
    }
  }

  exitLock(): void {
    if (document.pointerLockElement === this.canvas) {
      document.exitPointerLock();
    }
  }

  /** Blocks lock requests and R until the end-of-round guard expires. */
  blockUi(ms: number): void {
    this.uiBlockedUntil = Math.max(
      this.uiBlockedUntil,
      performance.now() + Math.max(0, ms)
    );
  }

  isUiBlocked(): boolean {
    return this.uiBlocked();
  }

  private uiBlocked(): boolean {
    return performance.now() < this.uiBlockedUntil;
  }

  consumeFrameInput(): FrameInput {
    const out: FrameInput = {
      dx: this.dx,
      dy: this.dy,
      keysMask: this.keysMask,
      mouseDown: this.mouseDown,
      mouseJustPressed: this.mouseJustPressed,
    };
    this.dx = 0;
    this.dy = 0;
    this.mouseJustPressed = false;
    return out;
  }

  private effectiveScale(): number {
    return this.scalesWithDpr ? Math.max(1, window.devicePixelRatio || 1) : 1;
  }
}
