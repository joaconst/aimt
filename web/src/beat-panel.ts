import type { AimEngine } from "./wasm/aim_engine";
import { analyzeAudioBuffer, MAX_BEAT_SECONDS, type BeatPoint } from "./beat-analysis";
import { beatStorageKeyFor, setBeatSong } from "./beat-context";
import {
  deleteBeatSong,
  getLastBeatSongId,
  loadBeatLibrary,
  putBeatSong,
  requestPersistentBeatStorage,
  setLastBeatSongId,
  type StoredBeatSong,
} from "./beat-library";
import { byId } from "./dom";
import type { MusicPlayer } from "./music";
import { loadBeatOffsetMs, loadBests, saveBeatOffsetMs } from "./storage";

const MAX_FILE_BYTES = 40 * 1024 * 1024;
const MIN_SONG_SECONDS = 8;
const MIN_BPM = 60;
const MAX_BPM = 200;
const MAX_OFFSET_MS = 200;

export interface BeatPanelController {
  hasSong(): boolean;
  isLoading(): boolean;
  getSong(): { id: string; name: string; duration: number; bpm: number } | null;
  /** Nudges the player to pick a file when trying to start without a song. */
  prompt(): void;
}

export interface BeatPanelOptions {
  engine: AimEngine;
  music: MusicPlayer;
  /** Fired whenever the active song, its BPM/offset or the round state changes. */
  onChange: () => void;
}

function formatSeconds(seconds: number): string {
  const total = Math.round(seconds);
  const mins = Math.floor(total / 60);
  const secs = total % 60;
  return `${mins}:${String(secs).padStart(2, "0")}`;
}

function hashSongId(input: string): string {
  let hash = 0x811c9dc5;
  for (let i = 0; i < input.length; i += 1) {
    hash ^= input.charCodeAt(i);
    hash = Math.imul(hash, 0x01000193);
  }
  return (hash >>> 0).toString(36).padStart(7, "0");
}

function clampBpm(value: number): number {
  return Math.round(Math.min(MAX_BPM, Math.max(MIN_BPM, value)) * 10) / 10;
}

function clampOffset(value: number): number {
  return Math.min(MAX_OFFSET_MS, Math.max(-MAX_OFFSET_MS, Math.round(value / 5) * 5));
}

function errorMessage(error: unknown, fallback: string): string {
  return error instanceof Error && error.message ? error.message : fallback;
}

function yieldToUi(): Promise<void> {
  return new Promise((resolve) => window.setTimeout(resolve, 20));
}

export function setupBeatPanel(options: BeatPanelOptions): BeatPanelController {
  const { engine, music, onChange } = options;

  const fileInput = byId<HTMLInputElement>("beat-file");
  const pickBtn = byId<HTMLButtonElement>("beat-pick");
  const libraryCount = byId<HTMLElement>("beat-library-count");
  const libraryList = byId<HTMLUListElement>("beat-library-list");
  const emptyEl = byId<HTMLElement>("beat-empty");
  const loadedEl = byId<HTMLElement>("beat-loaded");
  const songNameEl = byId<HTMLElement>("beat-song-name");
  const songMetaEl = byId<HTMLElement>("beat-song-meta");
  const bpmInput = byId<HTMLInputElement>("beat-bpm-input");
  const bpmDetectedEl = byId<HTMLElement>("beat-bpm-detected");
  const offsetInput = byId<HTMLInputElement>("beat-offset");
  const offsetOut = byId<HTMLOutputElement>("beat-offset-out");
  const offsetResetBtn = byId<HTMLButtonElement>("beat-offset-reset");
  const statusEl = byId<HTMLElement>("beat-status");

  const numberFmt = new Intl.NumberFormat("es-AR");
  const emptyMessage =
    "Todavía no cargaste ninguna canción. Agregá un audio (MP3, WAV, OGG, M4A o FLAC) de hasta 40 MB.";

  let songs: StoredBeatSong[] = [];
  let activeId: string | null = null;
  let offsetMs = loadBeatOffsetMs();
  let busy = false;

  function setStatus(text: string, kind: "info" | "error" = "info"): void {
    statusEl.textContent = text;
    statusEl.classList.toggle("is-error", kind === "error");
  }

  function activeSong(): StoredBeatSong | null {
    if (!activeId) return null;
    return songs.find((song) => song.id === activeId) ?? null;
  }

  function syncOffsetOut(): void {
    offsetOut.textContent = `${offsetMs > 0 ? "+" : ""}${offsetMs} ms`;
  }

  function offsetTone(ms: number): string {
    return ms > 0
      ? " (beats más tarde)"
      : ms < 0
        ? " (beats más temprano)"
        : " (sin ajuste)";
  }

  async function decodeSong(blob: Blob): Promise<AudioBuffer> {
    try {
      return await music.decode(blob);
    } catch (decodeError) {
      if (
        decodeError instanceof Error &&
        decodeError.message === "Audio no disponible en este navegador."
      ) {
        throw decodeError;
      }
      throw new Error("No se pudo decodificar el audio. Probá con MP3, WAV u OGG.");
    }
  }

  /**
   * Applies the user's BPM override and sync offset to the analyzed beats,
   * then hands the result to the engine, which builds the deterministic level.
   * While a Beat round is paused this resets/cancels it (callers stop music).
   */
  function applyBeatmap(song: StoredBeatSong, stopMusic: boolean): void {
    const duration = song.duration;
    const period = 60 / song.bpm;
    const bpmChanged = Math.abs(song.bpm - song.detectedBpm) > 0.05;
    const times: number[] = [];
    const strengths: number[] = [];

    if (!bpmChanged) {
      for (let i = 0; i < song.times.length; i += 1) {
        times.push(song.times[i]);
        strengths.push(song.strengths[i]);
      }
    } else {
      const first = song.times.length > 0 ? song.times[0] : 0.25;
      const baseCount = song.times.length;
      let k = 0;
      while (true) {
        const t = first + k * period;
        if (t > duration - 0.1) break;
        times.push(t);
        let strength = 0.6;
        if (baseCount > 0) {
          let bestDist = Infinity;
          for (let i = 0; i < baseCount; i += 1) {
            const dist = Math.abs(song.times[i] - t);
            if (dist < bestDist) {
              bestDist = dist;
              strength = song.strengths[i];
            }
          }
        }
        strengths.push(strength);
        k += 1;
      }
    }

    const shift = offsetMs / 1000;
    const shiftedTimes: number[] = [];
    const shiftedStrengths: number[] = [];
    for (let i = 0; i < times.length; i += 1) {
      const t = times[i] + shift;
      if (t >= 0 && t <= duration - 0.1) {
        shiftedTimes.push(t);
        shiftedStrengths.push(strengths[i]);
      }
    }

    if (stopMusic) music.stop();
    engine.set_beatmap(
      song.bpm,
      Float32Array.from(shiftedTimes),
      Float32Array.from(shiftedStrengths),
      duration
    );
    setBeatSong({
      id: song.id,
      name: song.name,
      duration,
      bpm: song.bpm,
    });
  }

  function renderLibrary(): void {
    libraryCount.textContent = String(songs.length);
    emptyEl.textContent = emptyMessage;
    emptyEl.classList.toggle("hidden", songs.length > 0 || busy);
    libraryList.classList.toggle("hidden", songs.length === 0);

    const bests = loadBests();
    const fragment = document.createDocumentFragment();
    for (const song of songs) {
      const active = song.id === activeId;
      const row = document.createElement("li");
      row.className = `beat-song-row${active ? " active" : ""}`;

      const pick = document.createElement("button");
      pick.type = "button";
      pick.className = "beat-song-pick";
      pick.dataset.songId = song.id;
      pick.disabled = busy;
      pick.setAttribute("aria-pressed", String(active));

      const nameEl = document.createElement("span");
      nameEl.className = "beat-song-row-name";
      nameEl.textContent = song.name;

      const metaParts = [formatSeconds(song.duration), `${song.bpm.toFixed(1)} BPM`];
      const best = bests[beatStorageKeyFor(song.id)];
      if (best !== undefined) metaParts.push(`Récord ${numberFmt.format(best)}`);
      const metaEl = document.createElement("span");
      metaEl.className = "beat-song-row-meta";
      metaEl.textContent = metaParts.join(" · ");
      pick.append(nameEl, metaEl);

      const remove = document.createElement("button");
      remove.type = "button";
      remove.className = "btn-mini btn-mini--danger beat-song-remove";
      remove.dataset.removeSongId = song.id;
      remove.textContent = "Quitar";
      remove.disabled = busy;
      remove.setAttribute("aria-label", `Quitar ${song.name} de la biblioteca`);

      row.append(pick, remove);
      fragment.append(row);
    }
    libraryList.replaceChildren(fragment);
  }

  function renderActive(): void {
    const song = activeSong();
    const has = song !== null;
    loadedEl.classList.toggle("hidden", !has);
    bpmInput.disabled = busy || !has;
    offsetInput.disabled = busy || !has;
    offsetResetBtn.disabled = busy || !has || offsetMs === 0;
    fileInput.disabled = busy;
    pickBtn.disabled = busy;
    pickBtn.textContent = busy ? "Procesando…" : "Agregar canción";
    syncOffsetOut();
    if (!song) return;

    songNameEl.textContent = song.name;
    const minutesNote = song.duration >= MAX_BEAT_SECONDS - 0.5 ? " · primeros 5 min" : "";
    songMetaEl.textContent = `${formatSeconds(song.duration)} · ${song.times.length} beats${minutesNote}`;
    bpmDetectedEl.textContent = `Detectado: ${song.detectedBpm.toFixed(1)}`;
    if (document.activeElement !== bpmInput) {
      bpmInput.value = song.bpm.toFixed(1);
    }
    offsetInput.value = String(offsetMs);
  }

  function render(): void {
    renderLibrary();
    renderActive();
  }

  /** Decodes and commits a stored song. Failures keep the old active song/round. */
  async function activateSong(
    target: StoredBeatSong,
    providedBuffer?: AudioBuffer,
    notify = true
  ): Promise<boolean> {
    busy = true;
    setStatus(`Cargando “${target.name}”…`);
    render();
    try {
      const buffer = providedBuffer ?? (await decodeSong(target.file));
      // Commit only after decoding succeeded so a failed load changes nothing.
      activeId = target.id;
      setLastBeatSongId(target.id);
      music.stop();
      music.setBuffer(buffer);
      applyBeatmap(target, false);
      setStatus(
        `Listo: “${target.name}” · ${target.bpm.toFixed(1)} BPM · ${target.times.length} beats.`
      );
      return true;
    } catch (error) {
      setStatus(
        `No se pudo cargar “${target.name}”: ${errorMessage(error, "audio inválido")}.`,
        "error"
      );
      return false;
    } finally {
      busy = false;
      render();
      if (notify) onChange();
    }
  }

  async function selectSong(id: string): Promise<void> {
    if (busy || id === activeId) return;
    const target = songs.find((song) => song.id === id);
    if (!target) return;
    await activateSong(target);
  }

  async function removeSong(id: string): Promise<void> {
    if (busy) return;
    const index = songs.findIndex((song) => song.id === id);
    if (index < 0) return;

    busy = true;
    render();
    try {
      await deleteBeatSong(id);
    } catch (error) {
      busy = false;
      render();
      setStatus(errorMessage(error, "No se pudo quitar la canción."), "error");
      return;
    }

    const wasActive = id === activeId;
    songs.splice(index, 1);
    if (!wasActive) {
      busy = false;
      render();
      setStatus("Canción quitada de la biblioteca.");
      return;
    }

    // Removing the active song cancels the loaded level/round and, if another
    // song remains, activates the first one automatically.
    activeId = null;
    setLastBeatSongId(null);
    music.stop();
    music.setBuffer(null);
    engine.clear_beatmap();
    setBeatSong(null);

    const next = songs[0] ?? null;
    if (!next) {
      busy = false;
      render();
      onChange();
      setStatus("Canción quitada. La biblioteca quedó vacía.");
      return;
    }

    setStatus(`Canción quitada. Cargando “${next.name}”…`);
    render();
    try {
      const buffer = await decodeSong(next.file);
      activeId = next.id;
      setLastBeatSongId(next.id);
      music.stop();
      music.setBuffer(buffer);
      applyBeatmap(next, false);
      setStatus(`Canción quitada. Ahora está activa “${next.name}”.`);
    } catch (error) {
      setStatus(
        `Canción quitada, pero no se pudo cargar “${next.name}”: ${errorMessage(error, "audio inválido")}.`,
        "error"
      );
    }
    busy = false;
    render();
    onChange();
  }

  async function addFiles(files: File[]): Promise<void> {
    if (busy || files.length === 0) return;
    busy = true;
    render();

    const added: Array<{ song: StoredBeatSong; buffer: AudioBuffer }> = [];
    const failures: string[] = [];

    for (let i = 0; i < files.length; i += 1) {
      const file = files[i];
      const step = files.length > 1 ? ` (${i + 1}/${files.length})` : "";
      if (file.size > MAX_FILE_BYTES) {
        failures.push(`“${file.name}”: supera los 40 MB`);
        continue;
      }
      setStatus(`Analizando “${file.name}”${step}…`);
      await yieldToUi();
      try {
        const buffer = await decodeSong(file);
        if (buffer.duration < MIN_SONG_SECONDS) {
          throw new Error(`La canción es demasiado corta (mínimo ${MIN_SONG_SECONDS} s).`);
        }
        setStatus(`Detectando el tempo y los beats de “${file.name}”${step}…`);
        await yieldToUi();

        const analysis = analyzeAudioBuffer(buffer);
        if (!(analysis.bpm > 0) || analysis.beats.length < 2) {
          throw new Error("No se detectaron beats en este audio. Probá con otra canción.");
        }
        const duration = Math.min(buffer.duration, MAX_BEAT_SECONDS);
        const points: BeatPoint[] = analysis.beats.filter(
          (beat) => beat.time <= duration - 0.1
        );
        if (points.length < 2) {
          throw new Error("No hay suficientes beats dentro de la duración de la ronda.");
        }

        // Same id recipe as before the library existed so per-song records
        // (`beat:<id>`) stay valid.
        const id = hashSongId(
          `${file.name}|${file.size}|${file.lastModified}|${buffer.duration.toFixed(2)}`
        );
        const detectedBpm = clampBpm(analysis.bpm);
        const existing = songs.find((song) => song.id === id);
        const record: StoredBeatSong = {
          id,
          name: file.name.replace(/\.[a-z0-9]{1,5}$/i, ""),
          fileName: file.name,
          size: file.size,
          lastModified: file.lastModified,
          savedAt: existing?.savedAt ?? Date.now() + added.length,
          duration,
          detectedBpm,
          // Re-adding the same file keeps the player's BPM override.
          bpm: existing ? existing.bpm : detectedBpm,
          times: Float32Array.from(points, (beat) => beat.time),
          strengths: Float32Array.from(points, (beat) => beat.strength),
          file,
        };

        await putBeatSong(record);
        if (existing) {
          const at = songs.findIndex((song) => song.id === id);
          if (at >= 0) songs[at] = record;
          else songs.push(record);
        } else {
          songs.push(record);
        }
        added.push({ song: record, buffer });
        requestPersistentBeatStorage();
      } catch (error) {
        failures.push(`“${file.name}”: ${errorMessage(error, "no se pudo analizar")}`);
      }
    }

    let activated: StoredBeatSong | null = null;
    if (added.length > 0) {
      // One added song always becomes active; a batch only switches when there
      // was no active song yet.
      const pickFirst =
        added.length === 1 || !activeId || !songs.some((song) => song.id === activeId);
      if (pickFirst) {
        const chosen = added[0];
        activeId = chosen.song.id;
        setLastBeatSongId(activeId);
        music.stop();
        music.setBuffer(chosen.buffer);
        applyBeatmap(chosen.song, false);
        activated = chosen.song;
      }
    }

    if (failures.length === 0) {
      if (added.length === 1) {
        const song = added[0].song;
        const manual = Math.abs(song.bpm - song.detectedBpm) > 0.05;
        setStatus(
          `Listo: “${song.name}” · ${song.times.length} beats a ${song.bpm.toFixed(1)} BPM` +
            `${manual ? ` (BPM manual; detectado ${song.detectedBpm.toFixed(1)})` : ""}. ` +
            "Ajustá el offset si lo sentís desfasado."
        );
      } else {
        setStatus(
          `Se agregaron ${added.length} canciones` +
            `${activated ? `; activa: “${activated.name}”` : ""}.`
        );
      }
    } else if (added.length > 0) {
      setStatus(
        `Se agregaron ${added.length} de ${files.length} canciones. ${failures.join(" · ")}`,
        "error"
      );
    } else if (failures.length === 1) {
      setStatus(failures[0], "error");
    } else {
      setStatus(`No se pudo agregar ninguna canción. ${failures.join(" · ")}`, "error");
    }

    busy = false;
    render();
    if (added.length > 0) onChange();
  }

  /** Applies BPM/offset edits, cancelling a paused round (music stops first). */
  function applyActiveEdit(song: StoredBeatSong): void {
    applyBeatmap(song, true);
  }

  async function persistBpm(song: StoredBeatSong): Promise<void> {
    busy = true;
    render();
    let saved = true;
    try {
      await putBeatSong(song);
    } catch {
      saved = false;
    }
    // Even if IndexedDB refuses the write, the edited pattern applies now.
    applyActiveEdit(song);
    setStatus(
      saved
        ? `Patrón regenerado a ${song.bpm.toFixed(1)} BPM (detectado ${song.detectedBpm.toFixed(1)}).`
        : `Patrón regenerado a ${song.bpm.toFixed(1)} BPM, pero no se pudo guardar en este navegador.`,
      saved ? "info" : "error"
    );
    busy = false;
    render();
    onChange();
  }

  /* --------------------------------------------------------------- events */

  fileInput.addEventListener("change", () => {
    const files = Array.from(fileInput.files ?? []);
    fileInput.value = "";
    if (files.length > 0) void addFiles(files);
  });

  pickBtn.addEventListener("click", () => {
    if (busy) return;
    fileInput.click();
  });

  libraryList.addEventListener("click", (event) => {
    const target = event.target as Element | null;
    if (!target) return;
    const removeBtn = target.closest<HTMLButtonElement>("[data-remove-song-id]");
    if (removeBtn) {
      void removeSong(removeBtn.dataset.removeSongId || "");
      return;
    }
    const pick = target.closest<HTMLButtonElement>("[data-song-id]");
    if (pick) void selectSong(pick.dataset.songId || "");
  });

  bpmInput.addEventListener("change", () => {
    const song = activeSong();
    if (!song) return;
    if (busy) {
      bpmInput.value = song.bpm.toFixed(1);
      return;
    }
    const raw = Number(bpmInput.value);
    if (!Number.isFinite(raw)) {
      bpmInput.value = song.bpm.toFixed(1);
      return;
    }
    const next = clampBpm(raw);
    bpmInput.value = next.toFixed(1);
    if (next === song.bpm) return;
    song.bpm = next;
    void persistBpm(song);
  });

  offsetInput.addEventListener("input", () => {
    const song = activeSong();
    if (!song || busy) {
      offsetInput.value = String(offsetMs);
      syncOffsetOut();
      return;
    }
    const next = clampOffset(Number(offsetInput.value) || 0);
    if (next === offsetMs) return;
    offsetMs = next;
    offsetInput.value = String(offsetMs);
    saveBeatOffsetMs(offsetMs);
    applyActiveEdit(song);
    renderActive();
    setStatus(`Offset de sincronía: ${offsetMs > 0 ? "+" : ""}${offsetMs} ms${offsetTone(offsetMs)}.`);
    onChange();
  });

  offsetResetBtn.addEventListener("click", () => {
    const song = activeSong();
    if (!song || busy) return;
    if (offsetMs === 0) {
      syncOffsetOut();
      setStatus("El offset ya está en 0 ms (sin ajuste).");
      return;
    }
    offsetMs = 0;
    saveBeatOffsetMs(0);
    applyActiveEdit(song);
    renderActive();
    setStatus("Offset restablecido a 0 ms (sin ajuste).");
    onChange();
  });

  /* ------------------------------------------------------------- startup */

  async function initLibrary(): Promise<void> {
    busy = true;
    setStatus("Cargando canciones guardadas…");
    render();
    try {
      songs = await loadBeatLibrary();
    } catch (error) {
      busy = false;
      render();
      setStatus(errorMessage(error, "No se pudo leer la biblioteca de canciones."), "error");
      return;
    }

    // Auto-select the song that was active last time (or the first saved one).
    const lastId = getLastBeatSongId();
    const target =
      (lastId ? songs.find((song) => song.id === lastId) : undefined) ?? songs[0] ?? null;
    if (!target) {
      busy = false;
      setStatus("");
      render();
      return;
    }

    let ok = false;
    try {
      const buffer = await decodeSong(target.file);
      activeId = target.id;
      setLastBeatSongId(target.id);
      music.stop();
      music.setBuffer(buffer);
      applyBeatmap(target, false);
      ok = true;
      setStatus(
        `Listo: “${target.name}” · ${target.bpm.toFixed(1)} BPM · ${target.times.length} beats.`
      );
    } catch (error) {
      activeId = null;
      setStatus(
        `No se pudo cargar “${target.name}”: ${errorMessage(error, "audio inválido")}.`,
        "error"
      );
    }
    busy = false;
    render();
    if (ok) onChange();
  }

  render();
  void initLibrary();

  return {
    hasSong: () => activeId !== null && engine.has_beatmap() && !busy,
    isLoading: () => busy,
    getSong: () => {
      const song = activeSong();
      return song
        ? { id: song.id, name: song.name, duration: song.duration, bpm: song.bpm }
        : null;
    },
    prompt(): void {
      if (busy) {
        setStatus("Esperá a que termine de procesar la canción.", "error");
        return;
      }
      if (activeSong()) {
        setStatus("La canción ya está lista. Hacé click en la arena para empezar.", "error");
        return;
      }
      if (songs.length > 0) {
        setStatus("Elegí una canción de la lista para empezar.", "error");
        return;
      }
      setStatus("Agregá una canción para empezar.", "error");
      emptyEl.textContent =
        "Agregá una canción para empezar: se analiza en tu navegador y no se sube a ningún lado.";
      emptyEl.classList.remove("hidden");
      fileInput.click();
    },
  };
}
