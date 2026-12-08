import "./style.css";
import init, { AimEngine } from "./wasm/aim_engine";
import { RawInputController } from "./input";
import { SoundEngine } from "./audio";
import { setupAudioSettings } from "./audio-settings";
import { CrosshairOverlay } from "./crosshair";
import { refreshBestBadges } from "./badges";
import { setupCrosshairEditor } from "./crosshair-panel";
import { byId } from "./dom";
import { mountFriendsPanel } from "./friends-panel";
import { createHudController } from "./hud";
import { consumeInviteFromUrl } from "./leaderboard";
import { createMenuSync, setupMenuTabs } from "./menu";
import { createProgressPanel } from "./progress";
import {
  loadCrosshair,
  loadDuration,
  loadSensitivity,
  saveDuration,
  saveSensitivity,
  type SessionDuration,
} from "./storage";
import { renderSummary } from "./summary";
import { setupTargetColor } from "./target-color";
import type { HudSnapshot, TickResult } from "./types";

async function bootstrap(): Promise<void> {
  await init();

  const canvas = document.getElementById("arena-canvas") as HTMLCanvasElement;
  const engine = new AimEngine("arena-canvas");

  const sound = new SoundEngine();
  const initialCrosshair = loadCrosshair();
  const crosshair = new CrosshairOverlay(initialCrosshair);

  const menuOverlay = document.getElementById("menu-overlay")!;
  const summaryModal = document.getElementById("summary-modal")!;
  const hudEl = document.getElementById("hud")!;
  const strafeHudEl = document.getElementById("strafe-hud")!;
  const peekHudEl = document.getElementById("peek-hud")!;
  const lockHintEl = document.getElementById("lock-hint")!;

  let sessionDuration: SessionDuration = loadDuration();
  let currentMode = "aim_grid";

  const inviteCode = consumeInviteFromUrl();
  const friendsPanelEl = byId<HTMLElement>("tab-friends");

  function renderFriendsMenu(): void {
    mountFriendsPanel(friendsPanelEl, currentMode, sessionDuration, {
      limit: 10,
      showMode: true,
    });
  }

  /** Refetches only while the Amigos tab is the visible one. */
  function refreshFriendsMenu(): void {
    if (!friendsPanelEl.classList.contains("hidden")) renderFriendsMenu();
  }

  setupMenuTabs(inviteCode ? "friends" : "modes", (tab) => {
    if (tab === "friends") renderFriendsMenu();
  });
  const syncMenuState = createMenuSync(engine);

  const sensInput = byId<HTMLInputElement>("sens-input");
  const modeCards = Array.from(document.querySelectorAll<HTMLButtonElement>(".mode-card"));
  const playBtn = byId<HTMLButtonElement>("play-btn");
  const resetBtn = byId<HTMLButtonElement>("reset-btn");
  const durationButtons = Array.from(
    document.querySelectorAll<HTMLButtonElement>(".duration-option")
  );

  function updateDurationUI(): void {
    for (const btn of durationButtons) {
      const active = Number(btn.dataset.duration) === sessionDuration;
      btn.classList.toggle("active", active);
      btn.setAttribute("aria-pressed", String(active));
    }
  }

  function isRoundActive(): boolean {
    const hud = engine.get_hud_state() as HudSnapshot;
    return hud.active && !hud.finished;
  }

  /** Applies the chosen length without touching a round that is already live. */
  function syncDuration(): void {
    if (!isRoundActive()) engine.set_duration(sessionDuration);
  }

  const savedSens = loadSensitivity();
  if (savedSens !== null) {
    sensInput.value = savedSens.toFixed(2);
    engine.set_sensitivity(savedSens);
  } else {
    sensInput.value = "1.00";
    engine.set_sensitivity(1.0);
  }

  updateDurationUI();
  engine.set_duration(sessionDuration);
  refreshBestBadges(sessionDuration);

  function resizeCanvas(): void {
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const width = Math.max(1, Math.floor(window.innerWidth * dpr));
    const height = Math.max(1, Math.floor(window.innerHeight * dpr));
    if (canvas.width !== width || canvas.height !== height) {
      canvas.width = width;
      canvas.height = height;
      engine.resize(width, height);
    }
  }
  window.addEventListener("resize", resizeCanvas);
  resizeCanvas();

  const hud = createHudController(crosshair);

  let firingPulse = 0;

  const progressToggle = byId<HTMLButtonElement>("progress-toggle");
  const modeProgressEl = byId<HTMLElement>("mode-progress");
  const modeProgress = createProgressPanel(modeProgressEl, { height: 146 });
  let progressOpen = false;

  function refreshModeProgress(): void {
    if (progressOpen) modeProgress.render(currentMode, sessionDuration);
  }

  function setProgressOpen(open: boolean): void {
    progressOpen = open;
    modeProgressEl.classList.toggle("hidden", !open);
    progressToggle.textContent = open ? "Ocultar progreso" : "Ver progreso";
    progressToggle.setAttribute("aria-expanded", String(open));
    if (open) modeProgress.render(currentMode, sessionDuration);
  }

  progressToggle.addEventListener("click", () => setProgressOpen(!progressOpen));

  const input = new RawInputController(
    canvas,
    (locked) => {
      if (locked) {
        menuOverlay.classList.add("hidden");
        summaryModal.classList.add("hidden");
        hudEl.classList.remove("hidden");
        lockHintEl.classList.remove("hidden");
        const hud = engine.get_hud_state() as HudSnapshot;
        if (!hud.active || hud.finished) engine.set_duration(sessionDuration);
        engine.start_session();
      } else {
        hudEl.classList.add("hidden");
        strafeHudEl.classList.add("hidden");
        peekHudEl.classList.add("hidden");
        lockHintEl.classList.add("hidden");
        if (summaryModal.classList.contains("hidden")) {
          menuOverlay.classList.remove("hidden");
          syncMenuState();
        }
      }
    },
    () => {
      engine.reset_session();
      engine.set_duration(sessionDuration);
      engine.start_session();
    }
  );

  // Sensitivity direct 1:1 binding
  sensInput.addEventListener("input", () => {
    const val = parseFloat(sensInput.value);
    if (Number.isFinite(val) && val >= 0.01) {
      engine.set_sensitivity(val);
      saveSensitivity(val);
    }
  });

  for (const btn of durationButtons) {
    btn.addEventListener("click", () => {
      const next = Number(btn.dataset.duration);
      if (next !== 30 && next !== 60) return;
      sessionDuration = next;
      saveDuration(next);
      updateDurationUI();
      syncDuration();
      refreshBestBadges(next);
      refreshModeProgress();
      refreshFriendsMenu();
    });
  }

  for (const card of modeCards) {
    card.addEventListener("click", () => {
      modeCards.forEach((c) => {
        c.classList.remove("active");
        c.setAttribute("aria-pressed", "false");
      });
      card.classList.add("active");
      card.setAttribute("aria-pressed", "true");
      currentMode = card.dataset.mode || "aim_grid";
      engine.set_mode(currentMode, true);
      engine.set_duration(sessionDuration);
      engine.render_idle();
      syncMenuState();
      refreshModeProgress();
      refreshFriendsMenu();
    });
  }

  setupCrosshairEditor(crosshair, initialCrosshair);
  setupAudioSettings(sound);
  setupTargetColor(engine);

  playBtn.addEventListener("click", () => {
    void input.requestLock();
  });

  resetBtn.addEventListener("click", () => {
    engine.reset_session();
    engine.set_duration(sessionDuration);
    engine.render_idle();
    syncMenuState();
  });

  document.getElementById("sum-retry")!.addEventListener("click", () => {
    summaryModal.classList.add("hidden");
    engine.reset_session();
    engine.set_duration(sessionDuration);
    void input.requestLock();
  });

  document.getElementById("sum-menu")!.addEventListener("click", () => {
    summaryModal.classList.add("hidden");
    menuOverlay.classList.remove("hidden");
    engine.reset_session();
    engine.set_duration(sessionDuration);
    engine.render_idle();
    syncMenuState();
    refreshModeProgress();
    refreshFriendsMenu();
  });

  engine.set_mode(currentMode, true);
  engine.render_idle();
  syncMenuState();

  let lastTime = performance.now();
  function frame(now: number): void {
    const dt = Math.min((now - lastTime) / 1000, 0.05);
    lastTime = now;

    if (input.isLocked) {
      const f = input.consumeFrameInput();
      const res = engine.tick(
        dt,
        f.dx,
        f.dy,
        f.keysMask,
        f.mouseDown,
        f.mouseJustPressed
      ) as TickResult;

      if (res.events.shot_fired) {
        sound.playShot();
        firingPulse = 1;
      }
      if (res.events.hit) sound.playHit(res.hud.streak);
      if (res.events.miss) sound.playMiss();
      if (res.events.move_penalty) sound.playMovePenalty();
      if (res.events.tracking_tick) sound.playTrackingTick();

      firingPulse = Math.max(0, firingPulse - dt * 3.5);
      hud.update(res.hud, firingPulse, input.isLocked);

      if (res.events.session_finished) {
        input.exitLock();
        renderSummary(res.hud, sessionDuration);
      }
    } else {
      engine.render_idle();
    }

    requestAnimationFrame(frame);
  }
  requestAnimationFrame(frame);
}

void bootstrap();
