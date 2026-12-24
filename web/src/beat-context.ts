/**
 * Lightweight runtime context for the currently loaded rhythm song. Storage
 * helpers read it so rhythm records/history are keyed per song without
 * threading a song id through every progress/summary call.
 */
export interface BeatSongInfo {
  id: string;
  name: string;
  /** Round length in seconds (the song capped at the max round). */
  duration: number;
  bpm: number;
}

let current: BeatSongInfo | null = null;

export function getBeatSong(): BeatSongInfo | null {
  return current;
}

export function setBeatSong(song: BeatSongInfo | null): void {
  current = song;
}

/** Storage key for one rhythm song's records/history. */
export function beatStorageKeyFor(id: string): string {
  return `beat:${id}`;
}

/** Storage key for rhythm records/history. */
export function beatStorageKey(): string {
  return current ? beatStorageKeyFor(current.id) : "beat:none";
}
