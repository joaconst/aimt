import type { SoundEngine } from "./audio";

type PlaybackState = "stopped" | "playing" | "paused";

/**
 * Plays the user's song through the shared AudioContext and exposes the song
 * position as the rhythm clock. The browser's reported output latency is
 * subtracted so the clock matches what the player actually hears.
 */
export class MusicPlayer {
  private buffer: AudioBuffer | null = null;
  private source: AudioBufferSourceNode | null = null;
  private gain: GainNode | null = null;
  private startCtxTime = 0;
  private startOffset = 0;
  private pausedAt = 0;
  private state: PlaybackState = "stopped";
  private readonly volume = 0.8;

  constructor(private readonly sound: SoundEngine) {}

  setBuffer(buffer: AudioBuffer | null): void {
    this.stop();
    this.buffer = buffer;
    this.pausedAt = 0;
  }

  hasBuffer(): boolean {
    return this.buffer !== null;
  }

  /** Resumes the AudioContext from a user gesture before playback starts. */
  unlock(): void {
    const ctx = this.sound.context();
    if (ctx && ctx.state === "suspended") {
      void ctx.resume().catch(() => undefined);
    }
  }

  /** Decodes an audio file (or a Blob restored from the library). */
  async decode(file: Blob): Promise<AudioBuffer> {
    const ctx = this.sound.context();
    if (!ctx) throw new Error("Audio no disponible en este navegador.");
    const data = await file.arrayBuffer();
    return await ctx.decodeAudioData(data);
  }

  /** Starts playback from `fromSeconds` (0 = from the beginning). */
  async play(fromSeconds = 0): Promise<void> {
    const ctx = this.sound.context();
    const buffer = this.buffer;
    if (!ctx || !buffer) return;
    this.stopSource();
    if (ctx.state === "suspended") {
      try {
        await ctx.resume();
      } catch {
        // Playback may still work on some browsers once the gesture settles.
      }
    }
    const gain = this.ensureGain(ctx);
    const src = ctx.createBufferSource();
    src.buffer = buffer;
    src.connect(gain);
    const from = Math.min(Math.max(fromSeconds, 0), Math.max(0, buffer.duration - 0.01));
    const when = ctx.currentTime + 0.08;
    src.start(when, from);
    this.source = src;
    this.startCtxTime = when;
    this.startOffset = from;
    this.pausedAt = from;
    this.state = "playing";
    src.onended = () => {
      if (this.source !== src) return;
      this.source = null;
      this.pausedAt = this.buffer?.duration ?? buffer.duration;
      this.state = "stopped";
    };
  }

  /** Freezes the song at its current position (pointer lock lost). */
  pause(): void {
    if (this.state !== "playing") return;
    this.pausedAt = this.songTime();
    this.stopSource();
    this.state = "paused";
  }

  /** Continues a paused song from where it stopped. */
  resume(): void {
    if (this.state !== "paused" || !this.buffer) return;
    void this.play(this.pausedAt);
  }

  restart(): void {
    void this.play(0);
  }

  stop(): void {
    this.stopSource();
    this.state = "stopped";
    this.pausedAt = 0;
  }

  /** Song position in seconds, compensated for output latency. */
  songTime(): number {
    const buffer = this.buffer;
    if (!buffer) return 0;
    if (this.state !== "playing") return this.pausedAt;
    const ctx = this.sound.context();
    if (!ctx) return this.pausedAt;
    const ext = ctx as AudioContext & {
      outputLatency?: number;
      baseLatency?: number;
    };
    // `outputLatency` can read 0 before the device reports it; fall back to the
    // context's base latency instead of pretending there is none.
    const latency =
      ext.outputLatency && ext.outputLatency > 0
        ? ext.outputLatency
        : ext.baseLatency ?? 0;
    const elapsed = ctx.currentTime - this.startCtxTime - latency;
    return Math.max(
      0,
      Math.min(buffer.duration, this.startOffset + Math.max(0, elapsed))
    );
  }

  private ensureGain(ctx: AudioContext): GainNode {
    if (!this.gain) {
      this.gain = ctx.createGain();
      this.gain.gain.value = this.volume;
      this.gain.connect(ctx.destination);
    }
    return this.gain;
  }

  private stopSource(): void {
    const src = this.source;
    this.source = null;
    if (!src) return;
    src.onended = null;
    try {
      src.stop();
    } catch {
      // Already ended or never started.
    }
    src.disconnect();
  }
}
