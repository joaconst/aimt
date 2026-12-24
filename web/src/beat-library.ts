/**
 * Local rhythm-song library backed by IndexedDB. The original audio Blob and
 * its beat analysis stay in the browser; nothing is ever uploaded.
 */
export interface StoredBeatSong {
  id: string;
  /** Display name (file name without extension). */
  name: string;
  fileName: string;
  size: number;
  lastModified: number;
  savedAt: number;
  /** Round length in seconds (the song capped at MAX_BEAT_SECONDS). */
  duration: number;
  /** BPM returned by the analysis. */
  detectedBpm: number;
  /** BPM used for the generated grid (may be user-overridden). */
  bpm: number;
  times: Float32Array;
  strengths: Float32Array;
  /** Original audio file, kept so playback works after a reload. */
  file: Blob;
}

const DB_NAME = "aimt_beat_library";
const STORE_NAME = "songs";
const DB_VERSION = 1;
const LAST_SONG_KEY = "aimt_beat_last_song";

const OPEN_ERROR = "No se pudo abrir la biblioteca local de canciones.";
const READ_ERROR = "No se pudo leer la biblioteca de canciones.";
const WRITE_ERROR = "No se pudo guardar la canción en este navegador.";
const DELETE_ERROR = "No se pudo quitar la canción de la biblioteca.";

function openDb(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    if (typeof indexedDB === "undefined") {
      reject(new Error("Este navegador no permite guardar canciones localmente."));
      return;
    }
    let request: IDBOpenDBRequest;
    try {
      request = indexedDB.open(DB_NAME, DB_VERSION);
    } catch {
      reject(new Error(OPEN_ERROR));
      return;
    }
    request.onupgradeneeded = () => {
      const db = request.result;
      if (!db.objectStoreNames.contains(STORE_NAME)) {
        db.createObjectStore(STORE_NAME, { keyPath: "id" });
      }
    };
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(new Error(OPEN_ERROR));
    request.onblocked = () =>
      reject(new Error("La biblioteca local está bloqueada por otra pestaña."));
  });
}

/** Runs one request in its own transaction and resolves once it commits. */
async function withStore<T>(
  mode: IDBTransactionMode,
  run: (store: IDBObjectStore) => IDBRequest<T>,
  errorMessage: string
): Promise<T> {
  const db = await openDb();
  try {
    return await new Promise<T>((resolve, reject) => {
      let tx: IDBTransaction;
      try {
        tx = db.transaction(STORE_NAME, mode);
      } catch {
        reject(new Error(errorMessage));
        return;
      }
      let request: IDBRequest<T>;
      try {
        request = run(tx.objectStore(STORE_NAME));
      } catch {
        reject(new Error(errorMessage));
        return;
      }
      let result!: T;
      request.onsuccess = () => {
        result = request.result;
      };
      tx.oncomplete = () => resolve(result);
      tx.onerror = () => reject(new Error(errorMessage));
      tx.onabort = () => reject(new Error(errorMessage));
    });
  } finally {
    db.close();
  }
}

function isStoredBeatSong(value: unknown): value is StoredBeatSong {
  if (!value || typeof value !== "object") return false;
  const song = value as Record<string, unknown>;
  return (
    typeof song.id === "string" &&
    song.id.length > 0 &&
    typeof song.name === "string" &&
    typeof song.duration === "number" &&
    Number.isFinite(song.duration) &&
    song.duration > 0 &&
    typeof song.detectedBpm === "number" &&
    Number.isFinite(song.detectedBpm) &&
    typeof song.bpm === "number" &&
    Number.isFinite(song.bpm) &&
    song.times instanceof Float32Array &&
    song.strengths instanceof Float32Array &&
    song.file instanceof Blob
  );
}

/** Every saved song, oldest first. Invalid or incomplete rows are ignored. */
export async function loadBeatLibrary(): Promise<StoredBeatSong[]> {
  const rows = await withStore<unknown[]>("readonly", (store) => store.getAll(), READ_ERROR);
  return rows
    .filter(isStoredBeatSong)
    .map((song) => ({
      ...song,
      name: song.name || song.fileName || "Canción",
      fileName: song.fileName || song.name || "audio",
      size: Number.isFinite(song.size) ? song.size : song.file.size,
      lastModified: Number.isFinite(song.lastModified) ? song.lastModified : 0,
      savedAt: Number.isFinite(song.savedAt) ? song.savedAt : 0,
    }))
    .sort((a, b) => a.savedAt - b.savedAt || a.name.localeCompare(b.name));
}

export async function putBeatSong(song: StoredBeatSong): Promise<void> {
  await withStore<IDBValidKey>("readwrite", (store) => store.put(song), WRITE_ERROR);
}

export async function deleteBeatSong(id: string): Promise<void> {
  await withStore<undefined>("readwrite", (store) => store.delete(id), DELETE_ERROR);
}

/** Id of the song that was active the last time the page ran. */
export function getLastBeatSongId(): string | null {
  try {
    const id = localStorage.getItem(LAST_SONG_KEY);
    return id && id.length > 0 ? id : null;
  } catch {
    return null;
  }
}

export function setLastBeatSongId(id: string | null): void {
  try {
    if (id) localStorage.setItem(LAST_SONG_KEY, id);
    else localStorage.removeItem(LAST_SONG_KEY);
  } catch {
    // Private mode or quota: the library still works for this session.
  }
}

/** Asks the browser not to evict the library under storage pressure. */
export function requestPersistentBeatStorage(): void {
  try {
    if (navigator.storage && typeof navigator.storage.persist === "function") {
      void navigator.storage.persist().catch(() => undefined);
    }
  } catch {
    // Best effort only.
  }
}
