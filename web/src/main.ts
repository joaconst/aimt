import "./style.css";
import init, { AimEngine } from "./wasm/aim_engine";
import { RawInputController } from "./input";
import { SoundEngine } from "./audio";
import { setupAudioSettings } from "./audio-settings";
import { setupBeatPanel } from "./beat-panel";
import { CrosshairOverlay } from "./crosshair";
import { refreshBestBadges } from "./badges";
import { setupCrosshairEditor } from "./crosshair-panel";
import { byId } from "./dom";
import { mountFriendsPanel } from "./friends-panel";
import { clearHistory } from "./history";
import { createHudController } from "./hud";
import { consumeInviteFromUrl } from "./leaderboard";
import { CATEGORY_LABELS, MODE_META } from "./labels";
import { createMenuSync, setupMenuTabs } from "./menu";
import { MusicPlayer } from "./music";
import { createProgressPanel } from "./progress";
import {
  clearProgress,
  loadBests,
  loadCrosshair,
  loadDuration,
  loadLastExerciseMode,
  loadLastMode,
  loadSensitivity,
  saveDuration,
  saveLastExerciseMode,
  saveLastMode,
  saveSensitivity,
  sessionKey,
  type SessionDuration,
} from "./storage";
import { renderSummary } from "./summary";
import { setupTargetColor } from "./target-color";
import type { HudSnapshot, TickResult } from "./types";

const LOCK_HOLD_MS = 320;
const UI_GUARD_MS = 500;

async function bootstrap(): Promise<void> {
  await init();

  const canvas = document.getElementById("arena-canvas") as HTMLCanvasElement;
  const engine = new AimEngine("arena-canvas");

  const sound = new SoundEngine();
  const music = new MusicPlayer(sound);
  const initialCrosshair = loadCrosshair();
  const crosshair = new CrosshairOverlay(initialCrosshair);

  const menuOverlay = document.getElementById("menu-overlay")!;
  const summaryModal = document.getElementById("summary-modal")!;
  const hudEl = document.getElementById("hud")!;
  const beatHudEl = document.getElementById("beat-hud")!;
  const strafeHudEl = document.getElementById("strafe-hud")!;
  const peekHudEl = document.getElementById("peek-hud")!;
  const lockHintEl = document.getElementById("lock-hint")!;
  const beatStartHintEl = byId<HTMLElement>("beat-start-hint");
  const clickShield = byId<HTMLElement>("click-shield");

  let sessionDuration: SessionDuration = loadDuration();
  let currentMode = loadLastMode();
  let lastExerciseMode = loadLastExerciseMode();

  consumeInviteFromUrl();

  // Boot straight into Ritmo when that was the last mode; otherwise Ejercicios.
  // The initial callback fires before `selectMode`/panel variables exist, so
  // tab navigation stays inert until the boot sequence marks it ready.
  let modeNavReady = false;
  setupMenuTabs(currentMode === "beat" ? "beat" : "modes", (target) => {
    if (!modeNavReady) return;
    if (target === "beat") {
      // Ritmo tab selects the rhythm mode.
      selectMode("beat");
    } else if (target === "modes" && currentMode === "beat") {
      // Leaving Ritmo through Ejercicios restores the last non-beat exercise.
      selectMode(lastExerciseMode);
    }
    // Mira / Ajustes keep the current mode, so a paused Ritmo round survives.
  });
  const syncMenuState = createMenuSync(engine);

  /* --------------------------------------------------------------- menu */

  const modeRows = Array.from(document.querySelectorAll<HTMLButtonElement>(".mode-row"));
  // New modes are flagged once in `MODE_META.isNew`: the row gets a "+"
  // superscript so they are easy to spot while testing and easy to remove.
  for (const row of modeRows) {
    const meta = MODE_META[row.dataset.mode ?? ""];
    const name = row.querySelector<HTMLElement>(".mode-row-name");
    if (!meta?.isNew || !name || name.querySelector(".mode-row-tag")) continue;
    const tag = document.createElement("span");
    tag.className = "mode-row-tag";
    tag.textContent = "+";
    tag.setAttribute("aria-label", "Modo nuevo");
    name.append(tag);
  }
  for (const row of modeRows) {
    const active = row.dataset.mode === currentMode;
    row.classList.toggle("active", active);
    row.setAttribute("aria-pressed", String(active));
  }
  const playBtn = byId<HTMLButtonElement>("play-btn");
  const durationControl = document.querySelector<HTMLElement>(".duration-control");
  const durationButtons = Array.from(
    document.querySelectorAll<HTMLButtonElement>(".duration-option")
  );
  const sensInput = byId<HTMLInputElement>("sens-input");

  const heroCategory = byId<HTMLElement>("hero-category");
  const heroName = byId<HTMLElement>("hero-name");
  const heroNew = byId<HTMLElement>("hero-new");
  const heroDesc = byId<HTMLElement>("hero-desc");
  const heroDuration = byId<HTMLElement>("hero-duration");
  const heroDurationSuffix = byId<HTMLElement>("hero-duration-suffix");
  const heroBest = byId<HTMLElement>("hero-best");

  const numberFmt = new Intl.NumberFormat("es-AR");

  const modeProgressEl = byId<HTMLElement>("mode-progress");
  const modeProgress = createProgressPanel(modeProgressEl, { height: 64 });

  const friendsRailEl = byId<HTMLElement>("friends-rail");
  // Rhythm stays out of the friends ranking; mount the rail on a ranked mode
  // so booting straight into Ritmo never fetches a beat board.
  const friendsRail = mountFriendsPanel(
    friendsRailEl,
    currentMode === "beat" ? "aim_grid" : currentMode,
    sessionDuration,
    {
      variant: "rail",
      limit: 12,
    }
  );

  const beatPanel = setupBeatPanel({
    engine,
    music,
    onChange: () => {
      updateHero();
      refreshBestBadges(sessionDuration);
      modeProgress.render(currentMode, sessionDuration);
      syncMenuState();
    },
  });

  /** Rhythm rounds last the whole song and have no friends rail or duration. */
  function syncModeChrome(): void {
    const beat = currentMode === "beat";
    durationControl?.classList.toggle("hidden", beat);
    friendsRailEl.classList.toggle("hidden", beat);
  }

  function updateHero(): void {
    const meta = MODE_META[currentMode];
    const isBeat = currentMode === "beat";
    heroCategory.textContent = meta ? CATEGORY_LABELS[meta.category] : "Entrenamiento";
    heroName.textContent = meta ? meta.label : currentMode;
    heroNew.classList.toggle("hidden", !meta?.isNew);
    heroDesc.textContent = meta ? meta.description : "";
    if (isBeat) {
      // Records are per loaded song, so there is no round length to show.
      heroDuration.textContent = "de la canción";
      heroDurationSuffix.classList.add("hidden");
    } else {
      heroDuration.textContent = String(sessionDuration);
      heroDurationSuffix.classList.remove("hidden");
    }
    const best = loadBests()[sessionKey(currentMode, sessionDuration)];
    heroBest.textContent = best !== undefined ? numberFmt.format(best) : "—";
    heroBest.classList.toggle("is-empty", best === undefined);
  }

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
    if (currentMode === "beat") return;
    if (!isRoundActive()) engine.set_duration(sessionDuration);
  }

  function selectMode(mode: string): void {
    if (!mode || mode === currentMode) return;
    currentMode = mode;
    saveLastMode(mode);
    if (mode !== "beat") {
      lastExerciseMode = mode;
      saveLastExerciseMode(mode);
    }
    music.stop();
    for (const row of modeRows) {
      const active = row.dataset.mode === mode;
      row.classList.toggle("active", active);
      row.setAttribute("aria-pressed", String(active));
    }
    engine.set_mode(currentMode, true);
    if (currentMode !== "beat") engine.set_duration(sessionDuration);
    engine.render_idle();
    syncModeChrome();
    syncMenuState();
    updateHero();
    refreshBestBadges(sessionDuration);
    modeProgress.render(currentMode, sessionDuration);
    if (currentMode !== "beat") friendsRail.update(currentMode, sessionDuration);
  }

  const savedSens = loadSensitivity();
  if (savedSens !== null) {
    sensInput.value = savedSens.toFixed(2);
    engine.set_sensitivity(savedSens);
  } else {
    sensInput.value = "1.00";
    engine.set_sensitivity(1.0);
  }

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
  let roundFinishing = false;
  let endGuardUntil = 0;

  /* ----------------------------------------------------- end-of-round fix */

  function isGuarded(): boolean {
    return performance.now() < endGuardUntil;
  }

  function beginEndOfRoundGuard(): void {
    const total = LOCK_HOLD_MS + UI_GUARD_MS;
    endGuardUntil = performance.now() + total;
    clickShield.classList.remove("hidden");
    input.blockUi(total);
    // Keep the pointer locked while the summary appears, so residual clicks
    // still land on the inert canvas instead of the browser or the buttons.
    window.setTimeout(() => input.exitLock(), LOCK_HOLD_MS);
    window.setTimeout(() => {
      if (!isGuarded()) clickShield.classList.add("hidden");
    }, total + 16);
  }

  const input = new RawInputController(
    canvas,
    (locked) => {
      if (locked) {
        if (currentMode === "beat") {
          if (!beatPanel.hasSong()) {
            // Without a song there is no rhythm clock: release the lock and
            // ask for a file (also covers clicks on the arena).
            document.exitPointerLock();
            beatPanel.prompt();
            return;
          }
          roundFinishing = false;
          clickShield.classList.add("hidden");
          menuOverlay.classList.add("hidden");
          summaryModal.classList.add("hidden");
          hudEl.classList.remove("hidden");
          lockHintEl.classList.remove("hidden");
          music.unlock();
          const snapshot = engine.get_hud_state() as HudSnapshot;
          if (!snapshot.active || snapshot.finished) {
            // Fresh round: silent at 0 until the centered start target is hit.
            engine.reset_session();
            engine.start_session();
            music.stop();
          } else if (snapshot.beat_waiting) {
            // Paused before hitting the start target: keep waiting in silence.
            engine.start_session();
            music.stop();
          } else {
            // Paused mid-song: continue from the paused point, no start target.
            engine.start_session();
            music.resume();
          }
          return;
        }
        roundFinishing = false;
        clickShield.classList.add("hidden");
        menuOverlay.classList.add("hidden");
        summaryModal.classList.add("hidden");
        hudEl.classList.remove("hidden");
        lockHintEl.classList.remove("hidden");
        const snapshot = engine.get_hud_state() as HudSnapshot;
        if (!snapshot.active || snapshot.finished) engine.set_duration(sessionDuration);
        engine.start_session();
      } else {
        hudEl.classList.add("hidden");
        beatHudEl.classList.add("hidden");
        beatStartHintEl.classList.add("hidden");
        strafeHudEl.classList.add("hidden");
        peekHudEl.classList.add("hidden");
        lockHintEl.classList.add("hidden");
        if (currentMode === "beat") music.pause();
        if (summaryModal.classList.contains("hidden")) {
          menuOverlay.classList.remove("hidden");
          syncMenuState();
          // Back from a paused round: refresh the rail now that it is visible.
          // Rhythm rounds are not ranked.
          if (currentMode !== "beat") friendsRail.update(currentMode, sessionDuration);
        }
      }
    },
    () => {
      if (isGuarded()) return;
      engine.reset_session();
      if (currentMode === "beat") {
        // Restart re-arms the start target: silent at 0 until it is hit.
        engine.start_session();
        music.stop();
      } else {
        engine.set_duration(sessionDuration);
        engine.start_session();
      }
    },
    () => {
      if (currentMode === "beat") {
        if (!beatPanel.hasSong()) {
          beatPanel.prompt();
          return false;
        }
        // Arena click doubles as the gesture that unlocks the shared AudioContext.
        music.unlock();
      }
      return true;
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
      updateHero();
      modeProgress.render(currentMode, sessionDuration);
      if (currentMode !== "beat") friendsRail.update(currentMode, sessionDuration);
    });
  }

  for (const row of modeRows) {
    row.addEventListener("click", () => selectMode(row.dataset.mode || "aim_grid"));
  }

  setupCrosshairEditor(crosshair, initialCrosshair);
  setupAudioSettings(sound);
  setupTargetColor(engine);

  /* -------------------------------------------------------- progress reset */

  const progressResetBtn = byId<HTMLButtonElement>("progress-reset");
  const progressResetStatus = byId<HTMLElement>("progress-reset-status");
  let progressResetTimer: number | null = null;

  progressResetBtn.addEventListener("click", () => {
    const confirmed = window.confirm(
      "¿Borrar todos los récords, el historial y el progreso local? No se puede deshacer."
    );
    if (!confirmed) return;
    clearProgress();
    clearHistory();
    refreshBestBadges(sessionDuration);
    updateHero();
    modeProgress.render(currentMode, sessionDuration);
    progressResetStatus.textContent = "Progreso borrado.";
    progressResetStatus.classList.add("is-visible");
    if (progressResetTimer !== null) window.clearTimeout(progressResetTimer);
    progressResetTimer = window.setTimeout(() => {
      progressResetTimer = null;
      progressResetStatus.textContent = "";
      progressResetStatus.classList.remove("is-visible");
    }, 3200);
  });

  playBtn.addEventListener("click", () => {
    if (isGuarded()) return;
    if (currentMode === "beat") {
      if (beatPanel.isLoading()) return;
      if (!beatPanel.hasSong()) {
        beatPanel.prompt();
        return;
      }
      // The click is the user gesture that lets the song AudioContext run.
      music.unlock();
    }
    void input.requestLock();
  });

  document.getElementById("sum-retry")!.addEventListener("click", () => {
    if (isGuarded()) return;
    summaryModal.classList.add("hidden");
    roundFinishing = false;
    engine.reset_session();
    if (currentMode === "beat") {
      // Retry waits on the start target again, with the song silent at 0.
      music.stop();
      music.unlock();
    } else {
      engine.set_duration(sessionDuration);
    }
    void input.requestLock();
  });

  document.getElementById("sum-menu")!.addEventListener("click", () => {
    if (isGuarded()) return;
    summaryModal.classList.add("hidden");
    roundFinishing = false;
    menuOverlay.classList.remove("hidden");
    engine.reset_session();
    music.stop();
    if (currentMode !== "beat") engine.set_duration(sessionDuration);
    engine.render_idle();
    syncMenuState();
    modeProgress.render(currentMode, sessionDuration);
    if (currentMode !== "beat") friendsRail.update(currentMode, sessionDuration);
    updateHero();
  });

  updateDurationUI();
  if (currentMode !== "beat") engine.set_duration(sessionDuration);
  refreshBestBadges(sessionDuration);
  updateHero();
  modeProgress.render(currentMode, sessionDuration);
  engine.set_mode(currentMode, true);
  engine.render_idle();
  syncModeChrome();
  syncMenuState();
  modeNavReady = true;

  let lastTime = performance.now();
  function frame(now: number): void {
    const dt = Math.min((now - lastTime) / 1000, 0.05);
    lastTime = now;

    if (input.isLocked && !roundFinishing) {
      const f = input.consumeFrameInput();
      if (currentMode === "beat") engine.set_song_time(music.songTime());
      const res = engine.tick(
        dt,
        f.dx,
        f.dy,
        f.keysMask,
        f.mouseDown,
        f.mouseJustPressed
      ) as TickResult;

      if (res.events.beat_start) {
        // The centered start target was hit: the song begins from 0.
        void music.play(0);
      }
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
        roundFinishing = true;
        // The song may still be playing (round capped at 5 min) or the player
        // may already have ended; stop it either way.
        music.stop();
        beginEndOfRoundGuard();
        renderSummary(res.hud, sessionDuration);
        updateHero();
      }
    } else if (!input.isLocked) {
      engine.render_idle();
    }

    requestAnimationFrame(frame);
  }
  requestAnimationFrame(frame);
}

void bootstrap();
